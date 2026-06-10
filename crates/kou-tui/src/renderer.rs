//! `TuiRenderer` implementation and the `launch` entry point.

use std::io::{self, Stdout, Write};
use std::time::Duration;

use crossterm::{
    cursor, event as cev, execute, queue,
    style::{
        self as cstyle, Attribute, Color as XColor, Print, SetAttribute, SetBackgroundColor,
        SetForegroundColor,
    },
    terminal,
};
use rustc_hash::{FxHashMap, FxHashSet};
use taffy::{AvailableSpace, Size as TaffySize, TaffyTree};

use kou_core::{Element, Reconciler, component, kou_renderer};
use kou_events::{
    ClickEvent, DomEvent, EventKind, FocusEvent, FocusKind, InputEvent, Key, KeyKind,
    KeyboardEvent, Modifiers, MouseButton, PointerEvent, PointerKind,
};
use kou_renderer::{
    AttrName, AttrValue, ElementTag, EventSink, HostId, Mutation, Platform, ROOT_ID, Rect,
    Renderer, ScrollBehavior,
};
use kou_style::{
    BorderEdges, BorderRadius, BorderRadiusValue, BorderStyle, Color, Dimension, OverflowAxis,
    Style, TextAlign,
};

/// Errors that may abort `launch`.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("io: {0}")]
    Io(#[from] io::Error),
    #[error("taffy: {0}")]
    Taffy(#[from] taffy::TaffyError),
}

/// Tunables for the TUI loop.
#[derive(Clone, Debug)]
pub struct LaunchOptions {
    /// Poll timeout for terminal events.
    pub poll_timeout: Duration,
    /// Capture mouse events.
    pub enable_mouse: bool,
    /// Use the alternate screen buffer.
    pub alternate_screen: bool,
    /// Maximum wall-clock time spent draining concurrent
    /// ([`kou_core::Lane::TRANSITION`] / [`kou_core::Lane::IDLE`]) lanes
    /// per loop iteration before yielding control back to the event poll.
    ///
    /// Lower values keep input latency smaller at the cost of more loop
    /// turns; higher values let transitions finish sooner but may briefly
    /// stall on heavy renders. Default: 5 ms.
    pub concurrent_budget: Duration,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            poll_timeout: Duration::from_millis(16),
            enable_mouse: true,
            alternate_screen: true,
            concurrent_budget: Duration::from_millis(5),
        }
    }
}

#[derive(Debug)]
struct TuiNode {
    tag: ElementTag,
    style: Style,
    text: Option<String>,
    children: Vec<HostId>,
    parent: Option<HostId>,
    taffy: Option<taffy::NodeId>,
    listeners: FxHashSet<EventKind>,
    attrs: FxHashMap<AttrName, AttrValue>,
    /// Phase-1.5 `SetProperty` payload — kept separately from `attrs`
    /// so a controlled `<input>`'s live `value` does not stomp the
    /// declarative attribute.
    props: FxHashMap<AttrName, AttrValue>,
}

impl TuiNode {
    fn new_element(tag: ElementTag) -> Self {
        Self {
            tag,
            style: Style::default(),
            text: None,
            children: Vec::new(),
            parent: None,
            taffy: None,
            listeners: FxHashSet::default(),
            attrs: FxHashMap::default(),
            props: FxHashMap::default(),
        }
    }

    fn new_text(text: String) -> Self {
        Self {
            tag: ElementTag::Text,
            style: Style::default(),
            text: Some(text),
            children: Vec::new(),
            parent: None,
            taffy: None,
            listeners: FxHashSet::default(),
            attrs: FxHashMap::default(),
            props: FxHashMap::default(),
        }
    }

    fn is_hidden(&self) -> bool {
        matches!(
            self.attrs.get(&AttrName::Hidden),
            Some(AttrValue::Bool(true))
        ) || self.style.visibility == kou_style::Visibility::Hidden
    }

    fn is_disabled(&self) -> bool {
        matches!(
            self.attrs.get(&AttrName::Disabled),
            Some(AttrValue::Bool(true))
        )
    }

    fn tab_index(&self) -> Option<i32> {
        match self.attrs.get(&AttrName::TabIndex) {
            Some(AttrValue::Int(i)) => Some(*i as i32),
            _ => None,
        }
    }

    /// Live `value` for a controlled input — `SetProperty` payload wins
    /// over the declarative `value` attribute.
    fn input_value(&self) -> Option<&str> {
        match self
            .props
            .get(&AttrName::Value)
            .or_else(|| self.attrs.get(&AttrName::Value))
        {
            Some(AttrValue::Str(s)) => Some(s.as_ref()),
            _ => None,
        }
    }

    fn input_placeholder(&self) -> Option<&str> {
        match self.attrs.get(&AttrName::Placeholder) {
            Some(AttrValue::Str(s)) => Some(s.as_ref()),
            _ => None,
        }
    }

    fn input_type(&self) -> Option<&str> {
        match self.attrs.get(&AttrName::Type) {
            Some(AttrValue::Str(s)) => Some(s.as_ref()),
            _ => None,
        }
    }

    fn input_checked(&self) -> bool {
        matches!(
            self.props
                .get(&AttrName::Checked)
                .or_else(|| self.attrs.get(&AttrName::Checked)),
            Some(AttrValue::Bool(true))
        )
    }
}

/// True when the input is one of the editable text-like types (i.e.
/// the user can type characters into it). Checkbox / radio / file /
/// range etc. are interactive but they don't accept keystrokes for
/// editing — only mouse / arrows.
fn is_text_like_input(node: &TuiNode) -> bool {
    match node.tag {
        ElementTag::TextArea => true,
        ElementTag::Input => {
            let kind = node.input_type().unwrap_or("text");
            matches!(
                kind,
                "text" | "email" | "url" | "tel" | "search" | "password" | "number"
            )
        }
        _ => false,
    }
}

/// HTML elements the TUI treats as keyboard-focusable by default.
fn is_interactive_tag(tag: ElementTag) -> bool {
    matches!(
        tag,
        ElementTag::Button
            | ElementTag::Input
            | ElementTag::A
            | ElementTag::Select
            | ElementTag::TextArea
            | ElementTag::Details
            | ElementTag::Summary
    )
}

/// Tags that should show a "pressed" visual while the user is holding
/// the mouse button down. Text inputs / textareas are deliberately
/// excluded — the caret already telegraphs interaction and a darken
/// flash would just look like a typo.
fn is_pressable_tag(tag: ElementTag, input_type: Option<&str>) -> bool {
    matches!(tag, ElementTag::Button)
        || (matches!(tag, ElementTag::Input)
            && matches!(
                input_type,
                Some("checkbox" | "radio" | "submit" | "reset" | "button")
            ))
}

pub struct TuiRenderer {
    nodes: FxHashMap<HostId, TuiNode>,
    taffy: TaffyTree<()>,
    root: HostId,
    root_taffy: Option<taffy::NodeId>,

    pending_events: Vec<DomEvent<HostId>>,
    last_press: Option<(HostId, MouseButton)>,
    hovered: Option<HostId>,
    focused: Option<HostId>,
    should_quit: bool,
    pub dirty: bool,
    initialized: bool,
    /// Last painted frame. We diff against it on every paint and only
    /// emit `MoveTo+SetColor+Print` for the cells that actually changed —
    /// no full `terminal::Clear` between frames, no flicker.
    last_frame: Option<TermBuffer>,
    /// Force a full repaint on the next `paint()` (e.g. after a resize).
    needs_full_repaint: bool,
    /// Per-node scroll offsets managed by the renderer for nodes with
    /// `overflow: Scroll`. The application doesn't have to wire its own
    /// `on_scroll` handler — wheel / trackpad events bubble up the
    /// node tree, the first scroll container wins, and we clamp the
    /// offset against taffy's `content_size`.
    auto_scroll: FxHashMap<HostId, (f32, f32)>,

    /// Cached tab-order chain. Rebuilt lazily from the host tree
    /// whenever `focus_chain_dirty` flips on after a mutation.
    focusable: Vec<HostId>,
    focus_chain_dirty: bool,

    /// Wall-clock at the end of the most recent `paint()`. Drives frame
    /// pacing: the next `poll_events` only blocks long enough to bring
    /// the total frame duration up to `options.poll_timeout`. Without
    /// this, animation frames cost `poll_timeout + work_time` ≈ 19 ms,
    /// capping the visible rate at ~52 fps even though the host loop
    /// is fast enough for the full 60.
    last_paint: Option<std::time::Instant>,

    /// Frame-pacing gate: set to `true` by the host loop when an
    /// animation callback is in flight. Off ⇒ the next poll uses the
    /// full `poll_timeout` so idle frames don't spin the CPU.
    paced_frame_pending: bool,

    /// Earliest parked timer deadline reported by the host scheduler.
    /// `next_poll_timeout` clamps the poll so the loop wakes right when
    /// the timer is due instead of sleeping through it (or, worse,
    /// frame-pacing at 60 Hz just to watch a 1 s timeout).
    next_timer_deadline: Option<std::time::Instant>,

    options: LaunchOptions,
    stdout: Stdout,
}

impl std::fmt::Debug for TuiRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TuiRenderer")
            .field("nodes", &self.nodes.len())
            .field("root", &self.root)
            .field("should_quit", &self.should_quit)
            .finish_non_exhaustive()
    }
}

impl TuiRenderer {
    pub fn new(options: LaunchOptions) -> Result<Self, LaunchError> {
        let mut stdout = io::stdout();
        terminal::enable_raw_mode()?;
        // Every step past raw mode must unwind on failure — a bare `?`
        // here would hand the user back a shell stuck in raw mode (and
        // possibly trapped in the alternate screen).
        if let Err(err) = Self::claim_terminal(&mut stdout, &options) {
            Self::restore_terminal(&mut stdout, &options);
            return Err(err.into());
        }
        Ok(Self::new_headless(options))
    }

    /// Terminal setup past raw mode: alternate screen, cursor, mouse
    /// capture, kitty keyboard protocol. Split out of [`new`](Self::new)
    /// so a failure mid-way can be unwound by [`restore_terminal`].
    fn claim_terminal(stdout: &mut Stdout, options: &LaunchOptions) -> io::Result<()> {
        if options.alternate_screen {
            execute!(stdout, terminal::EnterAlternateScreen)?;
        }
        execute!(stdout, cursor::Hide)?;
        if options.enable_mouse {
            execute!(stdout, cev::EnableMouseCapture)?;
        }
        // Opt in to kitty's keyboard protocol on terminals that
        // support it so we can see *key-up* events too. Older
        // terminals (xterm < 374) just ignore the sequence — the
        // `let _ =` makes that explicit.
        let _ = execute!(
            stdout,
            cev::PushKeyboardEnhancementFlags(cev::KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        );
        Ok(())
    }

    /// Best-effort teardown mirroring [`claim_terminal`](Self::claim_terminal)
    /// plus raw mode. Every step is `let _ =`, so it's safe to call no
    /// matter how far the setup got — and idempotent, so `shutdown`
    /// running after an already-unwound error path is harmless.
    fn restore_terminal(stdout: &mut Stdout, options: &LaunchOptions) {
        let _ = execute!(stdout, cev::PopKeyboardEnhancementFlags);
        if options.enable_mouse {
            let _ = execute!(stdout, cev::DisableMouseCapture);
        }
        if options.alternate_screen {
            let _ = execute!(stdout, terminal::LeaveAlternateScreen);
        }
        let _ = execute!(stdout, cursor::Show);
        let _ = terminal::disable_raw_mode();
    }

    /// Renderer state without any terminal mutation — [`new`](Self::new)
    /// layers the raw-mode/alternate-screen setup on top, and tests use
    /// this directly to drive the node tree headlessly.
    fn new_headless(options: LaunchOptions) -> Self {
        Self {
            nodes: FxHashMap::default(),
            taffy: TaffyTree::new(),
            root: ROOT_ID,
            root_taffy: None,
            pending_events: Vec::new(),
            last_press: None,
            hovered: None,
            focused: None,
            should_quit: false,
            dirty: true,
            initialized: false,
            last_frame: None,
            needs_full_repaint: true,
            auto_scroll: FxHashMap::default(),
            focusable: Vec::new(),
            focus_chain_dirty: true,
            last_paint: None,
            paced_frame_pending: false,
            next_timer_deadline: None,
            options,
            stdout: io::stdout(),
        }
    }

    /// Tell the renderer "I expect a frame within `poll_timeout` — keep
    /// the poll short". The host loop calls this right before
    /// `Reconciler::tick` whenever there's an animation callback in
    /// flight; the next `poll_events` then deducts the time already
    /// spent in this loop iteration from the poll timeout, so the
    /// total iteration sticks to the configured frame interval.
    ///
    /// The flag clears itself in `paint()` — once a frame is drawn,
    /// the host loop is free to decide whether the *next* iteration
    /// still needs pacing.
    pub fn set_paced_frame_pending(&mut self, pending: bool) {
        self.paced_frame_pending = pending;
    }

    /// Tell the renderer when the host's earliest parked timer is due,
    /// so the next `poll_events` wakes no later than that instant.
    /// `None` clears the clamp.
    pub fn set_next_timer_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.next_timer_deadline = deadline;
    }

    /// How long the next `poll_events` should block.
    ///
    /// During an animation we deduct the time already spent in the
    /// current loop iteration so the *total* frame duration stays
    /// close to `options.poll_timeout`. Without that, animation work
    /// piles on top of the poll wait and a 16 ms target degrades to
    /// ~19 ms (~52 fps) even though the host loop is plenty fast.
    ///
    /// Outside an animation (`paced_frame_pending == false`) we
    /// return the full poll timeout — otherwise idle frames would
    /// busy-spin once `last_paint` slipped into the distant past.
    pub fn next_poll_timeout(&self) -> Duration {
        let base = if !self.paced_frame_pending {
            self.options.poll_timeout
        } else {
            match self.last_paint {
                Some(last) => self.options.poll_timeout.saturating_sub(last.elapsed()),
                None => self.options.poll_timeout,
            }
        };
        // Wake no later than the earliest parked timer — a due timer
        // shouldn't have to wait out the rest of a full idle poll.
        match self.next_timer_deadline {
            Some(deadline) => {
                base.min(deadline.saturating_duration_since(std::time::Instant::now()))
            }
            None => base,
        }
    }

    pub fn shutdown(&mut self) -> Result<(), LaunchError> {
        Self::restore_terminal(&mut self.stdout, &self.options);
        Ok(())
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    fn ensure_root(&mut self) -> Result<(), LaunchError> {
        if self.initialized {
            return Ok(());
        }
        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        let root_style = Style::flex_col().width(cols as f32).height(rows as f32);

        let tnode = self
            .taffy
            .new_leaf(taffy_style_for(&root_style, ElementTag::Div))?;
        let mut node = TuiNode::new_element(ElementTag::Div);
        node.style = root_style;
        node.taffy = Some(tnode);
        self.nodes.insert(self.root, node);
        self.root_taffy = Some(tnode);
        self.initialized = true;
        Ok(())
    }

    fn compute_layout(&mut self) -> Result<(), LaunchError> {
        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        let Some(root) = self.root_taffy else {
            return Ok(());
        };
        self.taffy.compute_layout(
            root,
            TaffySize {
                width: AvailableSpace::Definite(cols as f32),
                height: AvailableSpace::Definite(rows as f32),
            },
        )?;
        Ok(())
    }

    /// Recompute layout, then redraw the screen.
    ///
    /// Diffs against the previous frame and only writes the cells that
    /// changed — no full clear, no flicker.
    pub fn paint(&mut self) -> Result<(), LaunchError> {
        self.ensure_root()?;
        self.update_text_sizes();
        self.compute_layout()?;

        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        let mut frame = TermBuffer::new(cols as usize, rows as usize);
        self.draw_node(self.root, 0.0, 0.0, &mut frame, 1.0);

        let needs_clear = self.needs_full_repaint
            || self
                .last_frame
                .as_ref()
                .is_none_or(|prev| prev.cols != frame.cols || prev.rows != frame.rows);
        if needs_clear {
            queue!(self.stdout, terminal::Clear(terminal::ClearType::All))?;
            frame.flush(&mut self.stdout)?;
        } else {
            let previous = self
                .last_frame
                .as_ref()
                .expect("needs_clear is false ⇒ last_frame is Some");
            frame.flush_diff(previous, &mut self.stdout)?;
        }

        self.stdout.flush()?;
        self.last_frame = Some(frame);
        self.dirty = false;
        self.needs_full_repaint = false;
        // Stamp the frame-pacing anchor so the next `poll_events` knows
        // how much budget is left before the 16-ms target elapses.
        self.last_paint = Some(std::time::Instant::now());
        Ok(())
    }

    fn update_text_sizes(&mut self) {
        // Walk all text nodes and make sure their taffy style reflects the
        // current text length and (cascaded) font_size / weight.
        let ids: Vec<HostId> = self.nodes.keys().copied().collect();
        for id in ids {
            let (taffy_id, text_chars, text_width) = {
                let Some(node) = self.nodes.get(&id) else {
                    continue;
                };
                let Some(text) = &node.text else { continue };
                let Some(tid) = node.taffy else { continue };
                (tid, text.chars().count(), text_cells(text))
            };
            let font_size = self.inherited_font_size(id).unwrap_or(1.0);
            let bold = self.inherited_bold(id);
            // Plain text occupies its *display* width (wide CJK/emoji
            // glyphs take two cells); the bitmap font renders one
            // fixed-size glyph per char, so it measures in chars.
            let measure = if glyph_scale(Some(font_size)).is_some() {
                text_chars
            } else {
                text_width
            };
            let (w, h) = text_extent(measure, font_size, bold);
            let tag = self.nodes[&id].tag;
            let style = self.nodes[&id].style.clone();
            let mut taffy_style = taffy_style_for(&style, tag);
            taffy_style.size.width = taffy::Dimension::length(w);
            taffy_style.size.height = taffy::Dimension::length(h);
            // Text glyphs are atomic — they must not be flex-shrunk down
            // to "no characters fit" just because the parent ran out of
            // room. Pin shrink to 0 so long text overflows the parent
            // instead, letting an enclosing `overflow: Scroll` container
            // expose the rest.
            taffy_style.flex_shrink = 0.0;
            let _ = self.taffy.set_style(taffy_id, taffy_style);
        }
    }

    /// Walk up the parent chain looking for the nearest `font_size`.
    ///
    /// The cascaded `Dimension` is flattened to logical pixels — only
    /// `Length(_) / Px(_)` carry through, everything else (percent,
    /// calc, viewport units) needs a resolver context the TUI doesn't
    /// have yet and is treated as "not set".
    fn inherited_font_size(&self, id: HostId) -> Option<f32> {
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let node = self.nodes.get(&nid)?;
            if let Some(fs) = &node.style.font_size {
                if let Some(px) = dimension_to_px(fs) {
                    return Some(px);
                }
            }
            cur = node.parent;
        }
        None
    }

    /// Walk up the parent chain looking for the nearest text color.
    fn inherited_color(&self, id: HostId) -> Option<Color> {
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let node = self.nodes.get(&nid)?;
            if let Some(c) = node.style.color {
                return Some(c);
            }
            cur = node.parent;
        }
        None
    }

    /// Walk up the parent chain looking for the nearest opaque
    /// background. Used by Textual-style borders whose glyphs are
    /// supposed to feel "outside" the widget — their cells inherit
    /// the colour of whatever drew underneath them. The walk skips
    /// the node itself; only ancestors qualify.
    fn inherited_background(&self, id: HostId) -> Option<Color> {
        let mut cur = self.nodes.get(&id).and_then(|n| n.parent);
        while let Some(nid) = cur {
            let node = self.nodes.get(&nid)?;
            if let Some(c) = node.style.background.or(node.style.background_color) {
                return Some(c);
            }
            cur = node.parent;
        }
        None
    }

    /// Whether the nearest non-default `font_weight` up the parent
    /// chain asks for a heavy / bold glyph. The bitmap renderer fakes
    /// boldness by drawing each lit pixel twice with a one-pixel
    /// horizontal smear.
    fn inherited_bold(&self, id: HostId) -> bool {
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let Some(node) = self.nodes.get(&nid) else {
                return false;
            };
            match node.style.font_weight {
                kou_style::FontWeight::Normal => (),
                kou_style::FontWeight::Thin
                | kou_style::FontWeight::ExtraLight
                | kou_style::FontWeight::Light
                | kou_style::FontWeight::Lighter => return false,
                kou_style::FontWeight::Medium
                | kou_style::FontWeight::SemiBold
                | kou_style::FontWeight::Bold
                | kou_style::FontWeight::ExtraBold
                | kou_style::FontWeight::Black
                | kou_style::FontWeight::ExtraBlack
                | kou_style::FontWeight::Bolder => return true,
                kou_style::FontWeight::Weight(w) => return w >= 600,
                _ => return false,
            }
            cur = node.parent;
        }
        false
    }

    fn draw_node(&self, id: HostId, ox: f32, oy: f32, buf: &mut TermBuffer, opacity: f32) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        // `hidden` attribute / `visibility: hidden` — skip self *and*
        // descendants. Comments and placeholders take the same path.
        if node.is_hidden() || matches!(node.tag, ElementTag::Comment) {
            return;
        }
        let Some(taffy_id) = node.taffy else { return };
        let layout = match self.taffy.layout(taffy_id) {
            Ok(l) => l,
            Err(_) => return,
        };
        let x = ox + layout.location.x;
        let y = oy + layout.location.y;
        let w = layout.size.width;
        let h = layout.size.height;

        let effective_opacity = (opacity
            * node.style.opacity.unwrap_or(1.0)
            * if node.is_disabled() { 0.5 } else { 1.0 })
        .clamp(0.0, 1.0);

        // ── pressed/active state ────────────────────────────────
        //
        // While the user holds the mouse button down on a clickable
        // control (button / checkbox / radio), darken the fill and
        // flip the bevel so the rim reads as "pushed in". This is the
        // TUI's stand-in for CSS `:active` and works regardless of
        // whether the caller used the user-agent default style or
        // brought their own — the visual is applied per paint, not
        // baked into `node.style`. `set_pressed` (mouse-down/up
        // dispatch) marks the frame dirty so the change actually
        // reaches the screen.
        let pressed_self = is_pressable_tag(node.tag, node.input_type())
            && matches!(self.last_press, Some((press_id, _)) if press_id == id);

        // ── background fill ──────────────────────────────────────
        //
        // Fills the entire outer rect, *including* the border cells —
        // the border glyph (drawn next) overlays it. This is the same
        // visual model browsers use: `background-clip: border-box` is
        // the CSS default, so the colour fills out to the rim, and the
        // border draws on top of that fill.
        //
        // Opaque colours overwrite the cells entirely (so a positioned
        // overlay actually masks the layer underneath). Semi-
        // transparent colours blend through `tint_rect`, leaving the
        // page glyphs intact — that's what makes a modal backdrop
        // dim the page without erasing its text.
        let bg_color = node
            .style
            .background
            .or(node.style.background_color)
            .map(|c| {
                let c = if pressed_self { c.darken(0.25) } else { c };
                scale_alpha(c, effective_opacity)
            });
        if let Some(bg) = bg_color {
            if bg.alpha() == 255 {
                buf.fill_rect(x as i32, y as i32, w as i32, h as i32, bg);
            } else {
                buf.tint_rect(x as i32, y as i32, w as i32, h as i32, bg);
            }
        }

        // ── focus tint ───────────────────────────────────────────
        //
        // Textual layers a `background-tint: $foreground 5%` over the
        // surface when an input is focused. We mirror that for the
        // widgets where the tint is *helpful feedback* — text-like
        // inputs (where the active row is what the user types into) —
        // and skip it for stateful controls (checkbox / radio /
        // submit-buttons): there the bg shift on focus reads as "the
        // colour just changed for no reason", since the user already
        // sees an unambiguous press / `[x]` / glow on the actual
        // affordance.
        let focused_self = self.focused == Some(id);
        if focused_self {
            let is_text_like = matches!(node.tag, ElementTag::TextArea)
                || (matches!(node.tag, ElementTag::Input)
                    && matches!(
                        node.input_type().unwrap_or("text"),
                        "text" | "email" | "url" | "tel" | "search" | "password" | "number"
                    ));
            let tint = if bg_color.is_some() && is_text_like {
                Some(Color::rgba(255, 255, 255, 18))
            } else if bg_color.is_none() && matches!(node.tag, ElementTag::Button | ElementTag::A) {
                Some(Color::rgba(60, 80, 120, 180))
            } else {
                None
            };
            if let Some(t) = tint {
                buf.tint_rect(
                    x as i32,
                    y as i32,
                    w as i32,
                    h as i32,
                    scale_alpha(t, effective_opacity),
                );
            }
        }

        // ── border ──────────────────────────────────────────────
        //
        // Textual gives every `Input` / `TextArea` a `border: tall
        // $border-blurred` by default and swaps the colour to `$border`
        // when the widget is focused. We mirror that here: the input
        // always gets a border, focused or not.
        let has_border = border_has_visible_edge(&node.style.border)
            || matches!(node.tag, ElementTag::Input | ElementTag::TextArea);
        if has_border {
            // Resolve the closest ancestor's background so border
            // styles like `Inner` / `Block` / `Panel` can blend their
            // glyphs into the parent.
            let parent_bg = self.inherited_background(id);
            // Bevelled controls show their pressed state by flipping
            // the top/bottom edge colours — the highlight moves to the
            // shadow side so the rim reads as recessed. Only allocate
            // the swapped copy on the rare pressed frame.
            let press_swapped;
            let border_ref = if pressed_self {
                let mut b = node.style.border.clone();
                std::mem::swap(&mut b.top.color, &mut b.bottom.color);
                press_swapped = b;
                &press_swapped
            } else {
                &node.style.border
            };
            self.draw_border(
                buf,
                x,
                y,
                w,
                h,
                border_ref,
                &node.style.border_radius,
                focused_self,
                node.tag,
                parent_bg,
                effective_opacity,
            );
            // Gradient post-pass: a `BorderGradient` attachment rewrites
            // the freshly drawn rim's foreground per cell, so a multi-stop
            // gradient travels *along* the frame instead of colouring four
            // solid edges.
            if let Some(AttrValue::Any(any)) = node.attrs.get(&AttrName::Custom(
                crate::border_gradient::BORDER_GRADIENT_ATTR_NAME,
            )) && let Some(gradient) = any
                .as_any()
                .downcast_ref::<crate::border_gradient::BorderGradient>()
            {
                paint_border_gradient(buf, x as i32, y as i32, w as i32, h as i32, gradient);
            }
        }

        // ── pixmap attachment ────────────────────────────────────
        //
        // A node carrying a `crate::pixmap::Pixmap` via the
        // `PIXMAP_ATTR_NAME` attribute opts into direct-to-buffer
        // raster output. We paint the whole node rect with cell-level
        // writes — bypassing taffy text measurement, font caches, and
        // child reconciliation — and then short-circuit: text /
        // tag-specific decor / children would only overdraw the
        // bitmap and (for a kou-video player) defeat the entire
        // point of using a pixmap.
        if let Some(AttrValue::Any(rc)) = node
            .attrs
            .get(&AttrName::Custom(crate::pixmap::PIXMAP_ATTR_NAME))
            && let Some(pix) = rc.as_any().downcast_ref::<crate::pixmap::Pixmap>()
        {
            paint_pixmap(pix, x as i32, y as i32, w as i32, h as i32, buf);
            return;
        }

        // ── text (only for actual text nodes) ────────────────────
        if let Some(text) = &node.text {
            let fg = scale_alpha(
                self.inherited_color(id).unwrap_or(Color::WHITE),
                effective_opacity,
            );
            let bg = bg_color;
            let font_size = self.inherited_font_size(id);
            // text-align comes from the parent's style; fall back to
            // the cascaded value if the parent went missing.
            let align = node
                .parent
                .and_then(|p| self.nodes.get(&p))
                .map(|p| p.style.text_align)
                .unwrap_or(TextAlign::Start);
            match glyph_scale(font_size) {
                None => {
                    let text_width = text_cells(text) as f32;
                    let dx = text_align_offset(align, w, text_width);
                    buf.draw_text((x + dx) as i32, y as i32, text, fg, bg);
                }
                Some(scale) => {
                    let bold = self.inherited_bold(id);
                    let chars = text.chars().count();
                    let (tw, _th) = text_extent(chars, font_size.unwrap_or(1.0), bold);
                    let dx = text_align_offset(align, w, tw);
                    buf.draw_text_bitmap(
                        (x + dx) as i32,
                        y as i32,
                        text,
                        BitmapTextRun {
                            scale,
                            bold,
                            fg,
                            bg,
                        },
                    );
                }
            }
        }

        // ── tag-specific decor that paints *over* the background ──
        match node.tag {
            ElementTag::Hr => {
                let color = scale_alpha(
                    node.style
                        .border_color
                        .or(self.inherited_color(id))
                        .unwrap_or(Color::WHITE),
                    effective_opacity,
                );
                let row = (y + h / 2.0) as i32;
                for dx in 0..(w as i32) {
                    if let Some(cell) = buf.cell_mut(x as i32 + dx, row) {
                        cell.ch = '─';
                        cell.fg = color;
                    }
                }
            }
            ElementTag::Input => self.draw_input_decor(node, x, y, w, h, buf, effective_opacity),
            ElementTag::A => {
                // Underline links by smearing a `─` along the bottom
                // row of the text. Crossterm's `Attribute::Underlined`
                // is per-cell and we're already past the text run, so
                // we approximate with a bottom border-style line.
                let color = scale_alpha(
                    self.inherited_color(id)
                        .unwrap_or(Color::rgb(120, 170, 255)),
                    effective_opacity,
                );
                let row = (y + h.max(1.0) - 1.0) as i32;
                for dx in 0..(w as i32) {
                    if let Some(cell) = buf.cell_mut(x as i32 + dx, row) {
                        cell.fg = color;
                        // `\u{0332}` would be combining underline but
                        // most terminals can't combine glyphs; the
                        // box-drawing `─` is the most reliable.
                        if cell.ch == ' ' {
                            cell.ch = '─';
                        }
                    }
                }
            }
            _ => {}
        }

        // ── clip subtree if `overflow != Visible` on either axis ──
        let clips_children = node.style.overflow != kou_style::Overflow::Visible
            || node.style.overflow_x != OverflowAxis::Visible
            || node.style.overflow_y != OverflowAxis::Visible;
        if clips_children {
            // CSS clips overflow to the *padding box*: children must not
            // paint over the node's own border rim. TUI borders are one
            // cell thick per visible side, so inset the clip accordingly
            // — otherwise a scrolled row draws right across the frame.
            let (inset_top, inset_right, inset_bottom, inset_left) = border_clip_insets(node);
            buf.push_clip(ClipRect {
                x: x as i32 + inset_left,
                y: y as i32 + inset_top,
                w: (w as i32 - inset_left - inset_right).max(0),
                h: (h as i32 - inset_top - inset_bottom).max(0),
            });
        }
        // Scroll is a paint-time translation: children are positioned by
        // taffy as if the box was unbounded, then drawn through a window
        // shifted by `scroll_{x,y}`.
        let (sx, sy) = self.effective_scroll(id, node);
        let child_ox = x - sx;
        let child_oy = y - sy;

        // Sort children by z-index ascending so higher layers paint
        // on top. Stable sort keeps DOM order for ties.
        let mut sorted: Vec<HostId> = node.children.clone();
        sorted.sort_by_key(|c| {
            self.nodes
                .get(c)
                .map(|n| n.style.z_index.unwrap_or(0))
                .unwrap_or(0)
        });
        for c in sorted {
            self.draw_node(c, child_ox, child_oy, buf, effective_opacity);
        }
        if clips_children {
            buf.pop_clip();
        }
    }

    /// Paint an `<input>`'s placeholder / value / checkbox decor.
    ///
    /// Text inputs follow real-input UX: content is **left-aligned**
    /// and **vertically centred** inside the padding box. The caret
    /// rides along with the value when the input is focused.
    #[allow(clippy::too_many_arguments)]
    fn draw_input_decor(
        &self,
        node: &TuiNode,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        buf: &mut TermBuffer,
        opacity: f32,
    ) {
        // Resolve the padding box. Edges that aren't a plain
        // `Length/Px` collapse to 0 (the TUI can't resolve em/vw without
        // a cascade pass) — same fallback as `dim_to_lp` in kou-layout.
        let pl = dimension_to_px(&node.style.padding.left).unwrap_or(0.0);
        let pr = dimension_to_px(&node.style.padding.right).unwrap_or(0.0);
        let pt = dimension_to_px(&node.style.padding.top).unwrap_or(0.0);
        let pb = dimension_to_px(&node.style.padding.bottom).unwrap_or(0.0);

        let inner_x = x + pl;
        let inner_y = y + pt;
        let inner_w = (w - pl - pr).max(0.0);
        let inner_h = (h - pt - pb).max(0.0);

        // Vertical centre of the content box. `round()` lands on the
        // lower of two centre rows when the inner height is even — for
        // a 3-row text input that's "the middle row", which is what
        // users perceive as middle in a monospace grid.
        let text_y = (inner_y + (inner_h.max(1.0) - 1.0) / 2.0).round();

        let kind = node.input_type().unwrap_or("text");
        match kind {
            "checkbox" | "radio" => {
                let checked = node.input_checked();
                let glyph = match (kind, checked) {
                    ("checkbox", true) => "[x]",
                    ("checkbox", false) => "[ ]",
                    ("radio", true) => "(•)",
                    _ => "( )",
                };
                // Centre the 3-cell glyph inside the inner box so the
                // border-1 left/right edges stay visible even when the
                // caller's `padding` is 0 (which is what the user-agent
                // default style leaves it at).
                let glyph_w = glyph.chars().count() as f32;
                let glyph_x = (inner_x + (inner_w - glyph_w).max(0.0) / 2.0).round();
                let fg = scale_alpha(node.style.color.unwrap_or(Color::WHITE), opacity);
                buf.draw_text(glyph_x as i32, text_y as i32, glyph, fg, None);
            }
            _ => {
                // Password inputs mask every character with `•`, but the
                // *cursor* still rides past the actual length of `value`
                // so the user can edit normally.
                let raw_value = node.input_value().unwrap_or("");
                let is_password = matches!(kind, "password");
                let display_value = if is_password {
                    "•".repeat(raw_value.chars().count())
                } else {
                    raw_value.to_string()
                };
                let (text, dimmed) = if display_value.is_empty() {
                    (node.input_placeholder().unwrap_or("").to_string(), true)
                } else {
                    (display_value, false)
                };
                let widget_bg = node
                    .style
                    .background
                    .or(node.style.background_color)
                    .unwrap_or(Color::TRANSPARENT);

                // Bail out early when the content box has zero columns:
                // we cannot show a single character, let alone a caret.
                // Without this guard a `push_clip` with `w = 0` would be
                // a no-op but a stray `draw_text` further down would
                // still spill into siblings.
                let inner_w_cells = inner_w.floor().max(0.0) as i32;
                if inner_w_cells == 0 {
                    return;
                }

                // Confine every glyph and the caret to the input's
                // content box. Without this clip a value or placeholder
                // wider than `inner_w` bleeds past the border and paints
                // over the next sibling — the input stops behaving like
                // an input. `text_y` is integer-rounded above; the field
                // is single-line so a one-row clip is enough.
                buf.push_clip(ClipRect {
                    x: inner_x as i32,
                    y: text_y as i32,
                    w: inner_w_cells,
                    h: 1,
                });

                // Horizontal scroll for the *value* — same UX as a
                // browser `<input>` or Textual's `Input`. Once typing
                // pushes the caret past the right edge, slide the
                // visible window left so the caret stays in the
                // rightmost cell. Placeholder text doesn't scroll (no
                // caret to track), it just gets clipped.
                let focused_here = self.focused == Some(self.id_of(node));
                // Width-aware scroll: drop leading characters until what
                // remains fits the content box. Wide glyphs (CJK, emoji)
                // count double, so both the skip and the caret column are
                // computed in display cells, not chars.
                let (scroll, visible_cells) = if focused_here && !dimmed {
                    // One cell is reserved for the caret itself; without
                    // this subtraction the caret would sit on the clip
                    // boundary and get culled by `cell_mut`.
                    let max_value_visible = (inner_w_cells as usize).saturating_sub(1);
                    let mut scroll = 0usize;
                    let mut remaining = text_cells(&text);
                    let mut chars = text.chars();
                    while remaining > max_value_visible {
                        let Some(ch) = chars.next() else { break };
                        remaining = remaining.saturating_sub(char_cells(ch));
                        scroll += 1;
                    }
                    (scroll, remaining)
                } else {
                    (0, 0)
                };

                if !text.is_empty() {
                    let mut fg = node.style.color.unwrap_or(Color::WHITE);
                    if dimmed {
                        // Textual's `$text-disabled` works out to a ~50%
                        // mix of the foreground over the surface; using
                        // an alpha pass gives the same perceived dim
                        // without picking colours by hand.
                        fg = scale_alpha(fg, 0.5);
                    }
                    let fg = scale_alpha(fg, opacity);
                    // `chars().skip(scroll)` drops whole code points, so
                    // multi-byte characters never get sliced mid-byte.
                    // The common `scroll == 0` path stays alloc-free.
                    if scroll == 0 {
                        buf.draw_text(inner_x as i32, text_y as i32, &text, fg, None);
                    } else {
                        let visible: String = text.chars().skip(scroll).collect();
                        buf.draw_text(inner_x as i32, text_y as i32, &visible, fg, None);
                    }
                }
                // Block cursor at the insertion point. We borrow
                // Textual's model: paint a single cell with the cursor's
                // own background and foreground (which is the value's
                // foreground inverted against the widget's surface).
                // Drawing a block instead of `│` matches every modern
                // terminal text input and survives bold/underline
                // styling on the row.
                if focused_here && !is_password {
                    // `visible_cells` is in `[0, inner_w_cells - 1]` by
                    // construction — see the `scroll` computation — so
                    // the caret never collides with the clip's right
                    // edge. The clip still catches the degenerate
                    // `inner_w_cells == 1` corner case.
                    let caret_col = inner_x as i32 + visible_cells as i32;
                    if let Some(cell) = buf.cell_mut(caret_col, text_y as i32) {
                        // The cursor cell shows the character currently
                        // under it (a space when we're sitting past the
                        // last char) with inverted style.
                        let under_char = if dimmed || cell.ch == WIDE_CONT {
                            ' '
                        } else {
                            cell.ch
                        };
                        let cursor_bg = scale_alpha(
                            node.style.caret_color.unwrap_or(Color::rgb(220, 220, 220)),
                            opacity,
                        );
                        // Foreground of the cursor cell is whatever the
                        // background of the widget is — that's what
                        // gives a block-cursor its "hole" look.
                        let cursor_fg = if widget_bg == Color::TRANSPARENT {
                            scale_alpha(Color::BLACK, opacity)
                        } else {
                            scale_alpha(widget_bg, opacity)
                        };
                        cell.ch = if under_char == ' ' || dimmed {
                            ' '
                        } else {
                            under_char
                        };
                        cell.fg = cursor_fg;
                        cell.bg = cursor_bg;
                    }
                }

                buf.pop_clip();
            }
        }
    }

    /// Helper: look up a node's id by reference. The `TuiNode` doesn't
    /// store its own id (kept slim for cache locality), so we scan —
    /// this is only used for the caret on a focused input.
    fn id_of(&self, node: &TuiNode) -> HostId {
        // O(n) scan is fine here: the worst case is a couple thousand
        // nodes and this only fires for the single focused input.
        self.nodes
            .iter()
            .find(|(_, n)| std::ptr::eq(*n, node))
            .map(|(id, _)| *id)
            .unwrap_or(self.root)
    }

    /// Paint a rectangular border around `(x, y, w, h)`.
    ///
    /// Every side carries its own [`BorderStyle`] and [`Color`] — the
    /// top edge picks its glyphs from `border.top.style` and paints in
    /// `border.top.color`, the bottom from `border.bottom`, the left /
    /// right columns from their own sides. Corners belong to the
    /// top/bottom row (matches Textual: a corner glyph is always drawn
    /// in the *horizontal* side's style and colour).
    ///
    /// `border_radius` is a binary toggle here — any non-zero radius
    /// swaps the `Solid` corners for rounded `╭╮╰╯`.
    ///
    /// `parent_bg` is consulted by border styles whose glyphs feel
    /// part of the *parent* (Textual's `inner` / `block` / `tall` /
    /// `panel` families). Pass `None` if the parent is transparent —
    /// the renderer falls back to the widget background.
    ///
    /// Keep the side-visibility rules in sync with
    /// [`border_clip_insets`] — the overflow clip must hug exactly the
    /// rim this function paints.
    #[allow(clippy::too_many_arguments)]
    fn draw_border(
        &self,
        buf: &mut TermBuffer,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        border: &BorderEdges,
        radius: &BorderRadius,
        focused: bool,
        tag: ElementTag,
        parent_bg: Option<Color>,
        opacity: f32,
    ) {
        let visible = |s: BorderStyle| -> bool {
            !matches!(
                s,
                BorderStyle::None | BorderStyle::Hidden | BorderStyle::Blank
            )
        };

        let top_v = visible(border.top.style);
        let right_v = visible(border.right.style);
        let bottom_v = visible(border.bottom.style);
        let left_v = visible(border.left.style);
        let has_styled_border = top_v || right_v || bottom_v || left_v;

        // Textual's user-agent stylesheet gives every `Input` /
        // `TextArea` a default `border: tall $border-blurred`, retinted
        // to `$border` on focus. We mirror that policy here: when the
        // user hasn't declared a border, the widget is *always* framed
        // with the half-block `tall` glyphs and only the colour swaps
        // on focus.
        let is_input_like = matches!(tag, ElementTag::Input | ElementTag::TextArea);
        let synth_tall = !has_styled_border && is_input_like;
        if !has_styled_border && !synth_tall {
            return;
        }

        let rounded = border_radius_is_set(radius);

        // Resolve per-side style/colour. The synthetic `tall` frame
        // (`Input`/`TextArea` without user styling) clones one style
        // and one colour across all four sides.
        let (top_style, right_style, bottom_style, left_style);
        let (top_color, right_color, bottom_color, left_color);
        let (top_visible, right_visible, bottom_visible, left_visible);
        if synth_tall {
            let color = if focused {
                INPUT_BORDER_FOCUSED
            } else {
                INPUT_BORDER_BLURRED
            };
            top_style = BorderStyle::Tall;
            right_style = BorderStyle::Tall;
            bottom_style = BorderStyle::Tall;
            left_style = BorderStyle::Tall;
            top_color = color;
            right_color = color;
            bottom_color = color;
            left_color = color;
            top_visible = true;
            right_visible = true;
            bottom_visible = true;
            left_visible = true;
        } else {
            top_style = border.top.style;
            right_style = border.right.style;
            bottom_style = border.bottom.style;
            left_style = border.left.style;
            top_color = border.top.color;
            right_color = border.right.color;
            bottom_color = border.bottom.color;
            left_color = border.left.color;
            top_visible = top_v;
            right_visible = right_v;
            bottom_visible = bottom_v;
            left_visible = left_v;
        }

        // Focus recolour is only applied to the *synthetic* `tall`
        // frame that the renderer fabricates for un-styled inputs /
        // textareas — there the colour is already swapped to
        // `INPUT_BORDER_FOCUSED` up in the `synth_tall` branch, so we
        // just need to preserve it through `scale_alpha`.
        //
        // When the caller declared their own border (e.g. the bevelled
        // `Hkey` rim used by the user-agent button/checkbox defaults),
        // each side keeps its own colour. Flattening every edge to a
        // single accent on focus would wipe out the highlight/shadow
        // story — including the pressed-state swap — and the rim would
        // read as a uniform glow instead of a beveled key.
        let resolve_fg = |side_color: Color| -> Color { scale_alpha(side_color, opacity) };
        let top_fg = resolve_fg(top_color);
        let right_fg = resolve_fg(right_color);
        let bottom_fg = resolve_fg(bottom_color);
        let left_fg = resolve_fg(left_color);

        let (top_glyphs, top_locs) = border_table(top_style, rounded);
        let (right_glyphs, right_locs) = border_table(right_style, rounded);
        let (bottom_glyphs, bottom_locs) = border_table(bottom_style, rounded);
        let (left_glyphs, left_locs) = border_table(left_style, rounded);

        let xi = x as i32;
        let yi = y as i32;
        let wi = w as i32;
        let hi = h as i32;
        if wi < 1 || hi < 1 {
            return;
        }

        // Mirror Textual's four BORDER_LOCATIONS styles (0–3).
        //
        // 0 (Inner)      — fg=border, bg=widget   (no reverse)
        // 1 (Outer)      — fg=border, bg=parent   (no reverse)
        // 2 (CrossOuter) — fg=parent, bg=border, reverse=true
        // 3 (CrossInner) — fg=widget, bg=border, reverse=true
        //
        // Styles 2/3 emit the *reverse* SGR attribute so the terminal
        // byte-stream is faithful to Textual's output.
        let paint =
            |buf: &mut TermBuffer, cx: i32, cy: i32, glyph: char, loc: BorderBg, fg: Color| {
                if let Some(cell) = buf.cell_mut(cx, cy) {
                    match loc {
                        BorderBg::Inner => {
                            cell.ch = glyph;
                            cell.fg = fg;
                            cell.reverse = false;
                        }
                        BorderBg::Outer => {
                            cell.ch = glyph;
                            cell.fg = fg;
                            if let Some(bg) = parent_bg {
                                cell.bg = scale_alpha(bg, opacity);
                            }
                            cell.reverse = false;
                        }
                        BorderBg::CrossOuter => {
                            // Textual: Style(color=outer.bg, bgcolor=inner.fg, reverse=True)
                            // Rich pre-swaps fg/bg before emitting escape codes, so the
                            // terminal receives fg=border_color, bg=parent_bg, reverse=ON.
                            // Terminal then swaps again → block part=parent_bg (dark),
                            // gap=border_color (bright). For ▊ this puts the bright
                            // stripe on the RIGHT 1/4, making it visually thin.
                            cell.ch = glyph;
                            cell.fg = fg;
                            if let Some(bg) = parent_bg {
                                cell.bg = scale_alpha(bg, opacity);
                            }
                            cell.reverse = true;
                        }
                        BorderBg::CrossInner => {
                            // Textual: Style(color=inner.bg, bgcolor=outer.fg, reverse=True)
                            // Same Rich pre-swap: terminal gets fg=border_color,
                            // bg=widget_bg, reverse=ON → block=widget_bg, gap=border_color.
                            cell.ch = glyph;
                            cell.fg = fg;
                            // cell.bg stays as widget_bg (from fill_rect)
                            cell.reverse = true;
                        }
                    }
                }
            };

        // Single-row strip (`hi == 1`) — fall back to the most relevant
        // horizontal side (top first, then bottom, then any vertical).
        if hi <= 1 {
            let (gl, lo, fg) = if top_visible {
                (top_glyphs, top_locs, top_fg)
            } else if bottom_visible {
                (bottom_glyphs, bottom_locs, bottom_fg)
            } else if left_visible {
                (left_glyphs, left_locs, left_fg)
            } else {
                (right_glyphs, right_locs, right_fg)
            };
            for x_off in 0..wi {
                let col = if x_off == 0 {
                    0
                } else if x_off == wi - 1 {
                    2
                } else {
                    1
                };
                paint(buf, xi + x_off, yi, gl[1][col], lo[1][col], fg);
            }
            return;
        }

        // Top row — glyphs and colour come from `border.top`. Corners
        // are part of this row (Textual model).
        if top_visible {
            for x_off in 0..wi {
                let col = if x_off == 0 {
                    0
                } else if x_off == wi - 1 {
                    2
                } else {
                    1
                };
                paint(
                    buf,
                    xi + x_off,
                    yi,
                    top_glyphs[0][col],
                    top_locs[0][col],
                    top_fg,
                );
            }
        }

        // Bottom row — glyphs and colour from `border.bottom`.
        if bottom_visible {
            let bot_y = yi + hi - 1;
            for x_off in 0..wi {
                let col = if x_off == 0 {
                    0
                } else if x_off == wi - 1 {
                    2
                } else {
                    1
                };
                paint(
                    buf,
                    xi + x_off,
                    bot_y,
                    bottom_glyphs[2][col],
                    bottom_locs[2][col],
                    bottom_fg,
                );
            }
        }

        // Side edges (interior rows). Skip middle column — that's the
        // widget content area, not a border cell.
        for y_off in 1..hi - 1 {
            let cy = yi + y_off;
            if left_visible {
                paint(buf, xi, cy, left_glyphs[1][0], left_locs[1][0], left_fg);
            }
            if wi > 1 && right_visible {
                paint(
                    buf,
                    xi + wi - 1,
                    cy,
                    right_glyphs[1][2],
                    right_locs[1][2],
                    right_fg,
                );
            }
        }
    }

    /// Resolve the scroll offset to apply to `node`'s children. For
    /// `overflow: Scroll` containers we prefer the renderer-managed
    /// offset (wheel-driven) and fall back to whatever the application
    /// set on the style.
    fn effective_scroll(&self, id: HostId, node: &TuiNode) -> (f32, f32) {
        if node.style.overflow == kou_style::Overflow::Scroll
            && let Some(&offset) = self.auto_scroll.get(&id)
        {
            return offset;
        }
        (node.style.scroll_x, node.style.scroll_y)
    }

    fn hit_test(&self, col: u16, row: u16) -> Option<HostId> {
        self.hit_test_rec(self.root, 0.0, 0.0, col as f32, row as f32, None)
    }

    fn hit_test_rec(
        &self,
        id: HostId,
        ox: f32,
        oy: f32,
        x: f32,
        y: f32,
        clip: Option<ClipRectF>,
    ) -> Option<HostId> {
        let node = self.nodes.get(&id)?;
        // Hidden / disabled nodes never claim a hit.
        if node.is_hidden() {
            return None;
        }
        let taffy_id = node.taffy?;
        let layout = self.taffy.layout(taffy_id).ok()?;
        let nx = ox + layout.location.x;
        let ny = oy + layout.location.y;
        let nw = layout.size.width;
        let nh = layout.size.height;
        let bounds = ClipRectF {
            x: nx,
            y: ny,
            w: nw,
            h: nh,
        };
        let effective = match clip {
            Some(c) => c.intersect(bounds),
            None => bounds,
        };
        if !effective.contains(x, y) {
            return None;
        }
        // Mirror the paint-time translation so the row a user clicks on
        // is the row they see, not the one they would have hit before
        // scrolling.
        let (sx, sy) = self.effective_scroll(id, node);
        let child_ox = nx - sx;
        let child_oy = ny - sy;

        // A node that clips its overflow (`hidden` / `scroll` / `clip`
        // on either axis) constrains descendants to its inner box; we
        // intersect that with the inherited clip so deeply nested
        // scroll views compose correctly.
        let clips_children = node.style.overflow != kou_style::Overflow::Visible
            || node.style.overflow_x != OverflowAxis::Visible
            || node.style.overflow_y != OverflowAxis::Visible;
        let child_clip = if clips_children {
            Some(effective)
        } else {
            clip
        };

        // Highest z-index wins under the pointer — sort children
        // descending so the foreground card eats the click before any
        // background siblings get a chance.
        let mut sorted: Vec<HostId> = node.children.clone();
        sorted.sort_by_key(|c| {
            std::cmp::Reverse(
                self.nodes
                    .get(c)
                    .map(|n| n.style.z_index.unwrap_or(0))
                    .unwrap_or(0),
            )
        });
        for &child in sorted.iter() {
            if let Some(hit) = self.hit_test_rec(child, child_ox, child_oy, x, y, child_clip) {
                return Some(hit);
            }
        }
        if node.is_disabled() {
            // Disabled nodes still consume the bounds for clipping but
            // don't surface themselves as a hit target.
            return None;
        }
        Some(id)
    }

    fn translate_mouse(&mut self, me: cev::MouseEvent) {
        let target = self.hit_test(me.column, me.row).unwrap_or(self.root);
        let pos = (me.column as f32, me.row as f32);
        let mods = translate_modifiers(me.modifiers);

        match me.kind {
            cev::MouseEventKind::Down(btn) => {
                let button = translate_mouse_button(btn);
                // Resolve the press to the closest pressable ancestor
                // so a click landing on a `<text>` glyph inside a
                // `<button>` still flips the button's bevel. When the
                // hit doesn't sit under any pressable element we fall
                // back to the raw target — `last_press` is then used
                // only for the synthesised Click pairing, the
                // pressed-state visual just won't fire (correct: it's
                // not a button).
                let press_id = self.nearest_pressable_ancestor(target).unwrap_or(target);
                self.last_press = Some((press_id, button));
                // The pressed-state visual lives only in the renderer
                // (it's not a virtual-DOM transition), so we have to
                // ask for the next paint by hand — without this the
                // bevel flip wouldn't reach the screen until some other
                // event happened to invalidate the frame.
                self.dirty = true;
                // Web semantics: primary mouse-down moves focus to the
                // nearest focusable ancestor of the hit target *before*
                // the pointer/click events fire. This lets a text input
                // start accepting keystrokes the instant the user
                // presses the button, not on release. A miss into a
                // non-focusable region leaves the existing focus alone —
                // standard desktop behaviour, and it avoids stealing
                // focus from a field the user is still typing into.
                if button == MouseButton::Left
                    && let Some(focus_target) = self.nearest_focusable_ancestor(target)
                {
                    self.set_focused(Some(focus_target));
                }
                self.pending_events
                    .push(DomEvent::Pointer(PointerEvent::new_minimal(
                        PointerKind::Down,
                        target,
                        pos,
                        button,
                        mods,
                    )));
            }
            cev::MouseEventKind::Up(btn) => {
                let button = translate_mouse_button(btn);
                self.pending_events
                    .push(DomEvent::Pointer(PointerEvent::new_minimal(
                        PointerKind::Up,
                        target,
                        pos,
                        button,
                        mods,
                    )));
                // Click cancellation uses the *same* ancestor
                // resolution as the press side, so the press / release
                // pair is compared at the pressable ancestor level.
                // Press on the text inside a button, release on the
                // button background → both resolve to the button → the
                // click still fires.
                let release_id = self.nearest_pressable_ancestor(target).unwrap_or(target);
                if let Some((press_target, press_btn)) = self.last_press.take()
                    && press_btn == button
                    && press_target == release_id
                {
                    let mut click = ClickEvent::new(target, button, mods);
                    // `new` zeroes the coordinates; fill in the release
                    // position so `client_x` / `client_y` are usable.
                    (click.client_x, click.client_y) = pos;
                    self.pending_events.push(DomEvent::Click(click));
                }
                // Mirror of the mouse-down branch — clear the pressed
                // tint by repainting now that `last_press` is gone.
                self.dirty = true;
            }
            cev::MouseEventKind::Drag(_) | cev::MouseEventKind::Moved => {
                let button = match me.kind {
                    cev::MouseEventKind::Drag(b) => translate_mouse_button(b),
                    _ => MouseButton::Left,
                };
                self.pending_events
                    .push(DomEvent::Pointer(PointerEvent::new_minimal(
                        PointerKind::Move,
                        target,
                        pos,
                        button,
                        mods,
                    )));
                if self.hovered != Some(target) {
                    if let Some(prev) = self.hovered {
                        self.pending_events
                            .push(DomEvent::Pointer(PointerEvent::new_minimal(
                                PointerKind::Leave,
                                prev,
                                pos,
                                button,
                                mods,
                            )));
                    }
                    self.pending_events
                        .push(DomEvent::Pointer(PointerEvent::new_minimal(
                            PointerKind::Enter,
                            target,
                            pos,
                            button,
                            mods,
                        )));
                    self.hovered = Some(target);
                }
            }
            cev::MouseEventKind::ScrollUp => self.dispatch_wheel(target, 0.0, -1.0),
            cev::MouseEventKind::ScrollDown => self.dispatch_wheel(target, 0.0, 1.0),
            cev::MouseEventKind::ScrollLeft => self.dispatch_wheel(target, -1.0, 0.0),
            cev::MouseEventKind::ScrollRight => self.dispatch_wheel(target, 1.0, 0.0),
        }
    }

    /// Route a wheel tick: walk up `target`'s ancestor chain to find the
    /// nearest node with `overflow: Scroll`. If one exists, the renderer
    /// handles the tick itself (no `DomEvent::Scroll` emitted). Otherwise
    /// the event is passed through so user-installed `on_scroll`
    /// handlers can still consume it.
    fn dispatch_wheel(&mut self, target: HostId, dx: f32, dy: f32) {
        // `STRIDE` turns the unit wheel tick into something close to a
        // native trackpad/wheel motion.
        const STRIDE: f32 = 3.0;
        let mut current = Some(target);
        while let Some(id) = current {
            let scrolls = self
                .nodes
                .get(&id)
                .is_some_and(|n| n.style.overflow == kou_style::Overflow::Scroll);
            if scrolls {
                self.scroll_node(id, dx * STRIDE, dy * STRIDE);
                return;
            }
            current = self.nodes.get(&id).and_then(|n| n.parent);
        }
        self.pending_events
            .push(DomEvent::Scroll(kou_events::ScrollEvent::new_minimal(
                target,
                (dx, dy),
            )));
    }

    /// Move `id`'s scroll offset by `(dx, dy)`, clamped against the
    /// box's content extent minus the inner viewport.
    fn scroll_node(&mut self, id: HostId, dx: f32, dy: f32) {
        let Some(taffy_id) = self.nodes.get(&id).and_then(|n| n.taffy) else {
            return;
        };
        let Ok(layout) = self.taffy.layout(taffy_id).cloned() else {
            return;
        };

        // Walk direct children and compute the furthest right / bottom
        // edge they reach in parent-local coords. taffy's
        // `content_size` is unreliable when flex children get shrunk to
        // fit (flex_shrink defaults to 1.0); the manual measurement
        // gives the size we'd see if nothing was clipped.
        let (child_max_x, child_max_y) = self
            .nodes
            .get(&id)
            .map(|node| {
                node.children
                    .iter()
                    .filter_map(|child| self.nodes.get(child).and_then(|c| c.taffy))
                    .filter_map(|tid| self.taffy.layout(tid).ok())
                    .fold((0.0_f32, 0.0_f32), |(mx, my), child_layout| {
                        (
                            mx.max(child_layout.location.x + child_layout.size.width),
                            my.max(child_layout.location.y + child_layout.size.height),
                        )
                    })
            })
            .unwrap_or((0.0, 0.0));

        // The viewport's far edge in parent-local coords is the box
        // size minus the right/bottom padding. Anything past that is
        // overflow we can scroll into.
        let inner_right = (layout.size.width - layout.padding.right).max(0.0);
        let inner_bottom = (layout.size.height - layout.padding.bottom).max(0.0);
        let max_x = (child_max_x - inner_right).max(0.0);
        let max_y = (child_max_y - inner_bottom).max(0.0);

        let entry = self.auto_scroll.entry(id).or_insert((0.0, 0.0));
        let next_x = (entry.0 + dx).clamp(0.0, max_x);
        let next_y = (entry.1 + dy).clamp(0.0, max_y);
        if next_x != entry.0 || next_y != entry.1 {
            *entry = (next_x, next_y);
            self.dirty = true;
        }
    }

    fn translate_key(&mut self, ke: cev::KeyEvent) {
        // Ctrl-C / Ctrl-Q stay hard-wired global escape hatches — they
        // bypass the event pipeline entirely so a misbehaving component
        // can never trap the user.
        if matches!(ke.code, cev::KeyCode::Char('c' | 'q') if ke.modifiers.contains(cev::KeyModifiers::CONTROL))
        {
            self.should_quit = true;
            return;
        }
        // Bare `Esc` used to quit unconditionally. Now we push it through
        // the regular event pipeline so app-level listeners (e.g. a
        // modal's "close on Esc" handler) can intercept it and call
        // `event.prevent_default()`. If nobody handles it, the
        // `on_unhandled_event` impl below flips `should_quit` and we
        // exit on the next loop iteration — same observable behaviour
        // as before, just delegatable.

        let kou_kind = match ke.kind {
            cev::KeyEventKind::Press | cev::KeyEventKind::Repeat => KeyKind::Down,
            cev::KeyEventKind::Release => KeyKind::Up,
        };

        // Tab / Shift+Tab swap focus *only when* the host tree exposes
        // at least one focusable node. Otherwise pass the key through so
        // apps that bind Tab as a regular keystroke (e.g. todo's "+ add")
        // keep working.
        if kou_kind == KeyKind::Down && matches!(ke.code, cev::KeyCode::Tab | cev::KeyCode::BackTab)
        {
            let shift_held = ke.modifiers.contains(cev::KeyModifiers::SHIFT)
                || matches!(ke.code, cev::KeyCode::BackTab);
            self.ensure_focus_chain();
            if !self.focusable.is_empty() {
                if shift_held {
                    self.focus_prev();
                } else {
                    self.focus_next();
                }
                return;
            }
        }

        let key = translate_key(ke.code);
        let target = self.focused.unwrap_or(self.root);

        // Text editing on the focused text-like input. We synthesise
        // an `InputEvent` with the *new* value so controlled-input
        // patterns work the same as on the web (`on_input` reads the
        // value, `value` flows back as a property). We also write the
        // attribute locally so the caret moves the same frame — the
        // declarative `SetProperty` arriving on the next render then
        // confirms or overrides it.
        if kou_kind == KeyKind::Down
            && let Some(focused_id) = self.focused
            && let Some(node) = self.nodes.get(&focused_id)
            && matches!(node.tag, ElementTag::Input | ElementTag::TextArea)
            && is_text_like_input(node)
        {
            let ctrl = ke.modifiers.contains(cev::KeyModifiers::CONTROL);
            let alt = ke.modifiers.contains(cev::KeyModifiers::ALT);
            let supr = ke.modifiers.contains(cev::KeyModifiers::SUPER);
            let current = node.input_value().unwrap_or("").to_string();
            let new_value = match (&key, ke.code) {
                // Word delete — Ctrl+Backspace (Linux/Windows) and
                // Alt/Option+Backspace (macOS) both kill the word before
                // the caret plus nothing else: "foo bar|" → "foo ".
                (_, cev::KeyCode::Backspace) if ctrl || alt => Some(delete_last_word(&current)),
                // Line delete — Cmd+Backspace on macOS. The caret always
                // sits at the end of the buffer, so "to start of line"
                // means clearing the whole value.
                (_, cev::KeyCode::Backspace) if supr => Some(String::new()),
                (_, cev::KeyCode::Backspace) => {
                    let mut s = current.clone();
                    s.pop();
                    Some(s)
                }
                // Chorded keys (Ctrl+C, Cmd+V, …) are commands, not
                // text — fall through to the generic keyboard dispatch
                // below instead of inserting the letter.
                _ if ctrl || alt || supr => None,
                (Key::Char(c), _) if !c.is_control() => Some({
                    let mut s = current.clone();
                    s.push(*c);
                    s
                }),
                // `translate_key` maps the space bar to `Key::Space`,
                // not `Key::Char(' ')` — without this arm a focused
                // text field silently swallows every space.
                (Key::Space, _) => Some({
                    let mut s = current.clone();
                    s.push(' ');
                    s
                }),
                _ => None,
            };
            if let Some(value) = new_value {
                // Optimistic local write so the caret advances *this*
                // frame. The next render's `SetProperty` settles the
                // canonical state.
                if let Some(node_mut) = self.nodes.get_mut(&focused_id) {
                    node_mut
                        .attrs
                        .insert(AttrName::Value, AttrValue::Str(value.clone().into()));
                    node_mut.props.remove(&AttrName::Value);
                }
                self.dirty = true;
                self.pending_events
                    .push(DomEvent::Input(InputEvent::new_minimal(focused_id, value)));
                return;
            }
        }

        let mut modifiers = translate_modifiers(ke.modifiers);
        if matches!(ke.code, cev::KeyCode::BackTab) {
            // BackTab is the terminal's encoding of Shift+Tab, but the
            // SHIFT modifier isn't always reported alongside it — add
            // it so the event reads as `Key::Tab` + shift everywhere.
            modifiers |= Modifiers::SHIFT;
        }
        let mut event = KeyboardEvent::new_minimal(kou_kind, target, key, modifiers);
        // crossterm distinguishes auto-repeat key-downs (kitty
        // protocol); surface that on the event instead of folding it
        // into a plain Down.
        event.repeat = ke.kind == cev::KeyEventKind::Repeat;
        self.pending_events.push(DomEvent::Keyboard(event));
    }

    // ── focus management ──────────────────────────────────────────────

    fn rebuild_focus_chain(&mut self) {
        let mut positive: Vec<(HostId, i32)> = Vec::new();
        let mut natural: Vec<HostId> = Vec::new();
        self.walk_for_focus(self.root, &mut positive, &mut natural);
        positive.sort_by_key(|(_, idx)| *idx);
        self.focusable = positive
            .into_iter()
            .map(|(id, _)| id)
            .chain(natural)
            .collect();
        self.focus_chain_dirty = false;
    }

    fn walk_for_focus(
        &self,
        id: HostId,
        positive: &mut Vec<(HostId, i32)>,
        natural: &mut Vec<HostId>,
    ) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        if node.is_hidden() {
            return;
        }
        if !node.is_disabled() {
            let tab_index = node.tab_index();
            let interactive = is_interactive_tag(node.tag);
            match tab_index {
                Some(idx) if idx > 0 => positive.push((id, idx)),
                Some(0) => natural.push(id),
                Some(_) => {} // negative tabindex is focusable by script only
                None if interactive => natural.push(id),
                _ => {}
            }
        }
        let children = node.children.clone();
        for child in children {
            self.walk_for_focus(child, positive, natural);
        }
    }

    fn ensure_focus_chain(&mut self) {
        if self.focus_chain_dirty {
            self.rebuild_focus_chain();
        }
    }

    /// Climb `id`'s parent chain looking for the closest host that is
    /// part of the current focus chain. Used by click-to-focus so a
    /// click landing on a non-focusable leaf — e.g. the text node
    /// inside a `<button>` or the padding inside an `<input>` — still
    /// focuses the enclosing widget. Returns `None` when no ancestor
    /// (including `id` itself) is focusable.
    ///
    /// Linear `Vec::contains` is fine here: focusable chains in TUI
    /// apps stay short (forms, menus, dialogs), and this only fires
    /// once per primary mouse-down.
    fn nearest_focusable_ancestor(&mut self, id: HostId) -> Option<HostId> {
        self.ensure_focus_chain();
        if self.focusable.is_empty() {
            return None;
        }
        let mut cur = Some(id);
        while let Some(host_id) = cur {
            if self.focusable.contains(&host_id) {
                return Some(host_id);
            }
            cur = self.nodes.get(&host_id).and_then(|n| n.parent);
        }
        None
    }

    /// Walk the parent chain to find the closest node that should show
    /// a pressed-state visual (button / checkbox / radio / submit). A
    /// click on a `<text>` glyph inside a `<button>` hit-tests to the
    /// text node — without this resolution the bevel-flip and bg-darken
    /// in `draw_node` wouldn't fire because `last_press.id` wouldn't
    /// match the button's own id.
    fn nearest_pressable_ancestor(&self, id: HostId) -> Option<HostId> {
        let mut cur = Some(id);
        while let Some(host_id) = cur {
            let node = self.nodes.get(&host_id)?;
            if is_pressable_tag(node.tag, node.input_type()) {
                return Some(host_id);
            }
            cur = node.parent;
        }
        None
    }

    fn focus_next(&mut self) -> bool {
        self.ensure_focus_chain();
        if self.focusable.is_empty() {
            return false;
        }
        let current = self
            .focused
            .and_then(|f| self.focusable.iter().position(|&x| x == f));
        let next = match current {
            Some(i) if i + 1 < self.focusable.len() => i + 1,
            _ => 0,
        };
        self.set_focused(Some(self.focusable[next]));
        true
    }

    fn focus_prev(&mut self) -> bool {
        self.ensure_focus_chain();
        if self.focusable.is_empty() {
            return false;
        }
        let current = self
            .focused
            .and_then(|f| self.focusable.iter().position(|&x| x == f));
        let prev = match current {
            Some(0) | None => self.focusable.len() - 1,
            Some(i) => i - 1,
        };
        self.set_focused(Some(self.focusable[prev]));
        true
    }

    fn set_focused(&mut self, id: Option<HostId>) {
        if self.focused == id {
            return;
        }
        let old = self.focused;
        self.focused = id;
        if let Some(old_id) = old {
            self.pending_events
                .push(DomEvent::Focus(FocusEvent::new_minimal(
                    FocusKind::Blur,
                    old_id,
                )));
        }
        if let Some(new_id) = id {
            self.pending_events
                .push(DomEvent::Focus(FocusEvent::new_minimal(
                    FocusKind::Focus,
                    new_id,
                )));
        }
        self.dirty = true;
    }

    fn translate_resize(&mut self) {
        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        if let Some(node) = self.nodes.get_mut(&self.root) {
            node.style.width = Some(Dimension::Length(cols as f32));
            node.style.height = Some(Dimension::Length(rows as f32));
            if let Some(taffy_id) = node.taffy {
                let _ = self
                    .taffy
                    .set_style(taffy_id, taffy_style_for(&node.style, node.tag));
            }
        }
        self.dirty = true;
        self.needs_full_repaint = true;
    }
}

impl Renderer for TuiRenderer {
    fn set_root(&mut self, root: HostId) {
        self.root = root;
        let _ = self.ensure_root();
    }

    fn apply_mutations(&mut self, mutations: &[Mutation]) {
        for m in mutations {
            self.apply_one(m);
        }
        self.dirty = true;
    }

    fn poll_events(&mut self, sink: &mut dyn EventSink) {
        // Frame pacing: only block long enough to keep the loop on a
        // 60 Hz cadence (or whatever `poll_timeout` says). See
        // `next_poll_timeout` for the rationale.
        let timeout = self.next_poll_timeout();
        if cev::poll(timeout).unwrap_or(false) {
            while let Ok(true) = cev::poll(Duration::from_millis(0)) {
                match cev::read() {
                    Ok(cev::Event::Mouse(me)) => self.translate_mouse(me),
                    Ok(cev::Event::Key(ke)) => self.translate_key(ke),
                    Ok(cev::Event::Resize(_, _)) => self.translate_resize(),
                    Ok(cev::Event::FocusGained) => {
                        if let Some(t) = self.focused {
                            self.pending_events
                                .push(DomEvent::Focus(FocusEvent::new_minimal(
                                    FocusKind::Focus,
                                    t,
                                )));
                        }
                    }
                    Ok(cev::Event::FocusLost) => {
                        if let Some(t) = self.focused {
                            self.pending_events
                                .push(DomEvent::Focus(FocusEvent::new_minimal(FocusKind::Blur, t)));
                        }
                    }
                    _ => break,
                }
            }
        }
        for ev in self.pending_events.drain(..) {
            sink.push(ev);
        }
    }

    fn focus(&mut self, id: HostId) {
        if self.nodes.contains_key(&id) {
            self.set_focused(Some(id));
        }
    }

    fn bounding_rect(&self, id: HostId) -> Option<Rect> {
        let node = self.nodes.get(&id)?;
        let taffy_id = node.taffy?;
        let layout = self.taffy.layout(taffy_id).ok()?;
        // taffy's `location` is parent-relative; the trait contract is
        // *viewport* coordinates. Accumulate ancestor offsets the same
        // way `draw_node` / `hit_test_rec` do: each ancestor contributes
        // its own parent-relative location minus its scroll translation.
        let mut x = layout.location.x;
        let mut y = layout.location.y;
        let mut current = node.parent;
        while let Some(ancestor_id) = current {
            let Some(ancestor) = self.nodes.get(&ancestor_id) else {
                break;
            };
            if let Some(ancestor_taffy) = ancestor.taffy
                && let Ok(ancestor_layout) = self.taffy.layout(ancestor_taffy)
            {
                let (sx, sy) = self.effective_scroll(ancestor_id, ancestor);
                x += ancestor_layout.location.x - sx;
                y += ancestor_layout.location.y - sy;
            }
            current = ancestor.parent;
        }
        Some(Rect {
            x: x as f64,
            y: y as f64,
            width: layout.size.width as f64,
            height: layout.size.height as f64,
        })
    }

    fn scroll_to(&mut self, id: HostId, x: f64, y: f64, _behavior: ScrollBehavior) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.style.scroll_x = x as f32;
            node.style.scroll_y = y as f32;
            // Mirror into the renderer-managed auto-scroll slot when
            // the node opts into scroll containers, so the next paint
            // reflects the requested offset.
            if node.style.overflow == kou_style::Overflow::Scroll {
                self.auto_scroll.insert(id, (x as f32, y as f32));
            }
        }
        self.dirty = true;
    }

    fn request_redraw(&mut self) {
        self.dirty = true;
        self.needs_full_repaint = true;
    }

    fn platform(&self) -> Platform {
        Platform::Tui
    }

    fn supports_delegation(&self) -> bool {
        false
    }

    /// Default action for an event nobody else handled.
    ///
    /// Today we only act on a bare `Escape` keydown — that's the TUI's
    /// "soft quit": any component that wants to keep the app alive on
    /// Esc (e.g. an open modal) can intercept the keyboard event,
    /// inspect `ev.key == Key::Escape`, do its own thing and call
    /// `event.prevent_default()`. If nobody calls `prevent_default`,
    /// the app exits.
    fn on_unhandled_event(&mut self, event: &DomEvent<HostId>) {
        if let DomEvent::Keyboard(ke) = event
            && ke.kind == KeyKind::Down
            && matches!(ke.key, Key::Escape)
        {
            self.should_quit = true;
        }
    }
}

impl TuiRenderer {
    fn apply_one(&mut self, m: &Mutation) {
        match m {
            Mutation::CreateElement { id, tag, .. } => {
                let node = TuiNode::new_element(*tag);
                let tnode = self.taffy.new_leaf(taffy::Style::default()).expect("taffy");
                let mut node = node;
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
                self.focus_chain_dirty = true;
            }
            Mutation::CreateText { id, text } => {
                // Real size (with cascaded font_size) is set by
                // `update_text_sizes` on the next `paint`.
                let mut node = TuiNode::new_text(text.clone());
                let mut style = taffy::Style::default();
                style.size.width = taffy::Dimension::length(text_cells(text) as f32);
                style.size.height = taffy::Dimension::length(1.0);
                let tnode = self.taffy.new_leaf(style).expect("taffy");
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
            }
            Mutation::CreateComment { id, .. } => {
                // Comments take no space and never paint, but we still
                // need a node entry so the reconciler can `AppendChild`
                // / `RemoveNode` them.
                let mut node = TuiNode::new_element(ElementTag::Comment);
                let tnode = self
                    .taffy
                    .new_leaf(taffy::Style {
                        display: taffy::Display::None,
                        ..Default::default()
                    })
                    .expect("taffy");
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
            }
            Mutation::CreatePlaceholder { id } => {
                let mut node = TuiNode::new_element(ElementTag::Comment);
                let tnode = self
                    .taffy
                    .new_leaf(taffy::Style {
                        display: taffy::Display::None,
                        ..Default::default()
                    })
                    .expect("taffy");
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
            }
            Mutation::RemoveNode { id } => {
                self.remove_subtree(*id);
                self.focus_chain_dirty = true;
            }
            Mutation::SetAttribute { id, name, value } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.attrs.insert(*name, value.clone());
                }
                if matches!(
                    name,
                    AttrName::TabIndex | AttrName::Disabled | AttrName::Hidden
                ) {
                    self.focus_chain_dirty = true;
                }
            }
            Mutation::RemoveAttribute { id, name } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.attrs.remove(name);
                }
                if matches!(
                    name,
                    AttrName::TabIndex | AttrName::Disabled | AttrName::Hidden
                ) {
                    self.focus_chain_dirty = true;
                }
            }
            Mutation::BatchSetAttributes { id, pairs } => {
                let mut focus_touched = false;
                if let Some(n) = self.nodes.get_mut(id) {
                    for (name, value) in pairs {
                        n.attrs.insert(*name, value.clone());
                        if matches!(
                            name,
                            AttrName::TabIndex | AttrName::Disabled | AttrName::Hidden
                        ) {
                            focus_touched = true;
                        }
                    }
                }
                if focus_touched {
                    self.focus_chain_dirty = true;
                }
            }
            Mutation::SetProperty { id, name, value } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.props.insert(*name, value.clone());
                }
            }
            Mutation::RemoveProperty { id, name } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.props.remove(name);
                }
            }
            Mutation::SetText { id, text } => {
                // Size with cascaded font_size is recomputed in
                // `update_text_sizes`; here we just stash the new string.
                if let Some(n) = self.nodes.get_mut(id) {
                    n.text = Some(text.clone());
                }
            }
            Mutation::SetInnerHtml { id, html } => {
                // The TUI has no HTML parser. Fall back to treating the
                // payload as plain text so at least *something* is
                // visible — better than silently dropping it.
                if let Some(n) = self.nodes.get_mut(id) {
                    n.text = Some(html.clone());
                }
            }
            Mutation::SetStyle { id, style } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.style = (**style).clone();
                    if let Some(t) = n.taffy {
                        let _ = self.taffy.set_style(t, taffy_style_for(style, n.tag));
                    }
                }
            }
            Mutation::SetStyleProperty { .. } | Mutation::RemoveStyleProperty { .. } => {
                // Granular per-property style overrides are a Phase-3
                // feature; the TUI honours the full `SetStyle` reset
                // only.
            }
            Mutation::AddClass { id, name }
            | Mutation::RemoveClass { id, name }
            | Mutation::ToggleClass { id, name } => {
                // Persist the class set so `attrs[Class]` still reflects
                // the live value, but classes don't drive any TUI
                // behaviour today.
                if let Some(n) = self.nodes.get_mut(id) {
                    let existing = match n.attrs.get(&AttrName::Class) {
                        Some(AttrValue::Str(s)) => s.to_string(),
                        _ => String::new(),
                    };
                    let mut classes: Vec<&str> = existing.split_whitespace().collect();
                    match m {
                        Mutation::AddClass { .. } => {
                            if !classes.iter().any(|c| *c == name.as_ref()) {
                                classes.push(name.as_ref());
                            }
                        }
                        Mutation::RemoveClass { .. } => {
                            classes.retain(|c| *c != name.as_ref());
                        }
                        Mutation::ToggleClass { .. } => {
                            if let Some(pos) = classes.iter().position(|c| *c == name.as_ref()) {
                                classes.remove(pos);
                            } else {
                                classes.push(name.as_ref());
                            }
                        }
                        _ => unreachable!(),
                    }
                    let joined = classes.join(" ");
                    n.attrs
                        .insert(AttrName::Class, AttrValue::Str(joined.into()));
                }
            }
            Mutation::SetClassList { id, classes } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    let joined = classes
                        .iter()
                        .map(|c| c.as_ref())
                        .collect::<Vec<_>>()
                        .join(" ");
                    n.attrs
                        .insert(AttrName::Class, AttrValue::Str(joined.into()));
                }
            }
            Mutation::AppendChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    // Move semantics: a re-appended child must end up
                    // listed *once*, in its new (last) position. Without
                    // the dedup, a keyed diff that "re-attaches" already
                    // present rows blew up the taffy tree with duplicate
                    // children and layout-doubled every flex item.
                    p.children.retain(|existing| existing != child);
                    p.children.push(*child);
                }
                if let Some(c) = self.nodes.get_mut(child) {
                    c.parent = Some(*parent);
                }
                self.sync_taffy_children(*parent);
                self.focus_chain_dirty = true;
            }
            Mutation::InsertBefore {
                parent,
                new_child,
                anchor,
            } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    // Same DOM-style move semantics — drop any prior
                    // entry before re-inserting at the requested slot.
                    p.children.retain(|existing| existing != new_child);
                    let pos = p.children.iter().position(|c| c == anchor);
                    match pos {
                        Some(i) => p.children.insert(i, *new_child),
                        None => p.children.push(*new_child),
                    }
                }
                if let Some(c) = self.nodes.get_mut(new_child) {
                    c.parent = Some(*parent);
                }
                self.sync_taffy_children(*parent);
                self.focus_chain_dirty = true;
            }
            Mutation::InsertAfter {
                parent,
                new_child,
                anchor,
            } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.retain(|existing| existing != new_child);
                    let pos = p.children.iter().position(|c| c == anchor);
                    match pos {
                        Some(i) => p.children.insert(i + 1, *new_child),
                        None => p.children.push(*new_child),
                    }
                }
                if let Some(c) = self.nodes.get_mut(new_child) {
                    c.parent = Some(*parent);
                }
                self.sync_taffy_children(*parent);
                self.focus_chain_dirty = true;
            }
            Mutation::MoveChild {
                parent,
                child,
                to_index,
            } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.retain(|c| c != child);
                    let idx = (*to_index as usize).min(p.children.len());
                    p.children.insert(idx, *child);
                }
                self.sync_taffy_children(*parent);
                self.focus_chain_dirty = true;
            }
            Mutation::ReplaceWith { id, replacement } => {
                // Swap `replacement` into `id`'s slot under the same
                // parent, then drop the displaced subtree.
                if let Some(parent_id) = self.nodes.get(id).and_then(|n| n.parent) {
                    if let Some(p) = self.nodes.get_mut(&parent_id) {
                        // The slot index must be computed against the
                        // *post-retain* list: the retain may drop two
                        // entries (`id` plus a pre-existing `replacement`
                        // before it), so an index captured beforehand can
                        // overshoot `insert` and panic. Counting only the
                        // kept entries in front of `id` gives the right
                        // slot no matter where `replacement` sat.
                        let mut idx = None;
                        let mut kept = 0usize;
                        p.children.retain(|c| {
                            if c == id {
                                idx.get_or_insert(kept);
                                return false;
                            }
                            if c == replacement {
                                return false;
                            }
                            kept += 1;
                            true
                        });
                        let idx = idx.unwrap_or(p.children.len());
                        p.children.insert(idx, *replacement);
                    }
                    if let Some(c) = self.nodes.get_mut(replacement) {
                        c.parent = Some(parent_id);
                    }
                    self.sync_taffy_children(parent_id);
                }
                self.remove_subtree(*id);
                self.focus_chain_dirty = true;
            }
            Mutation::RemoveChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.retain(|c| c != child);
                }
                self.sync_taffy_children(*parent);
                self.focus_chain_dirty = true;
            }
            Mutation::AttachListener { id, kind, .. } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.listeners.insert(*kind);
                }
            }
            Mutation::DetachListener { id, kind } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.listeners.remove(kind);
                }
            }
            // PublishRef / Hydrate / Claim are handled higher up the
            // stack — the TUI doesn't do SSR and refs are wired through
            // `kou-core` directly.
            _ => {}
        }
    }

    fn sync_taffy_children(&mut self, parent: HostId) {
        let pt = match self.nodes.get(&parent).and_then(|n| n.taffy) {
            Some(t) => t,
            None => return,
        };
        let kids: Vec<taffy::NodeId> = self
            .nodes
            .get(&parent)
            .map(|n| {
                n.children
                    .iter()
                    .filter_map(|c| self.nodes.get(c).and_then(|cn| cn.taffy))
                    .collect()
            })
            .unwrap_or_default();
        let _ = self.taffy.set_children(pt, &kids);
    }

    fn remove_subtree(&mut self, id: HostId) {
        let kids = self
            .nodes
            .get(&id)
            .map(|n| n.children.clone())
            .unwrap_or_default();
        for k in kids {
            self.remove_subtree(k);
        }
        if let Some(parent_id) = self.nodes.get(&id).and_then(|n| n.parent) {
            if let Some(p) = self.nodes.get_mut(&parent_id) {
                p.children.retain(|c| *c != id);
            }
            self.sync_taffy_children(parent_id);
        }
        if let Some(node) = self.nodes.remove(&id) {
            if let Some(t) = node.taffy {
                let _ = self.taffy.remove(t);
            }
        }
        // Drop any renderer-managed scroll state attached to the gone node.
        self.auto_scroll.remove(&id);
    }
}

// ── helpers ────────────────────────────────────────────────────────────────

fn translate_modifiers(m: cev::KeyModifiers) -> Modifiers {
    let mut out = Modifiers::empty();
    if m.contains(cev::KeyModifiers::SHIFT) {
        out |= Modifiers::SHIFT;
    }
    if m.contains(cev::KeyModifiers::CONTROL) {
        out |= Modifiers::CTRL;
    }
    if m.contains(cev::KeyModifiers::ALT) {
        out |= Modifiers::ALT;
    }
    // crossterm's SUPER is the Cmd/Win key, which the W3C model calls
    // "Meta"; its META flag (kitty's actual Meta key) folds into the
    // same bit since no app distinguishes them in practice.
    if m.intersects(cev::KeyModifiers::SUPER | cev::KeyModifiers::META) {
        out |= Modifiers::META;
    }
    if m.contains(cev::KeyModifiers::HYPER) {
        out |= Modifiers::HYPER;
    }
    out
}

fn translate_mouse_button(b: cev::MouseButton) -> MouseButton {
    match b {
        cev::MouseButton::Left => MouseButton::Left,
        cev::MouseButton::Right => MouseButton::Right,
        cev::MouseButton::Middle => MouseButton::Middle,
    }
}

fn translate_key(c: cev::KeyCode) -> Key {
    match c {
        cev::KeyCode::Char(' ') => Key::Space,
        cev::KeyCode::Char(c) => Key::Char(c),
        cev::KeyCode::Enter => Key::Enter,
        cev::KeyCode::Tab => Key::Tab,
        // BackTab *is* Shift+Tab — `TuiRenderer::translate_key` adds
        // `Modifiers::SHIFT` so apps can match `Key::Tab` + shift the
        // same way they would on the web.
        cev::KeyCode::BackTab => Key::Tab,
        cev::KeyCode::Backspace => Key::Backspace,
        cev::KeyCode::Delete => Key::Delete,
        cev::KeyCode::Insert => Key::Insert,
        cev::KeyCode::CapsLock => Key::CapsLock,
        cev::KeyCode::Esc => Key::Escape,
        cev::KeyCode::Up => Key::ArrowUp,
        cev::KeyCode::Down => Key::ArrowDown,
        cev::KeyCode::Left => Key::ArrowLeft,
        cev::KeyCode::Right => Key::ArrowRight,
        cev::KeyCode::Home => Key::Home,
        cev::KeyCode::End => Key::End,
        cev::KeyCode::PageUp => Key::PageUp,
        cev::KeyCode::PageDown => Key::PageDown,
        cev::KeyCode::F(n) => Key::Function(n),
        other => Key::Unknown(format!("{other:?}")),
    }
}

// ── tiny per-frame buffer (so we draw a stable picture in one pass) ─────────

/// Bundle of per-run options for [`TermBuffer::draw_text_bitmap`] — kept
/// in one struct so the function fits clippy's 7-argument limit.
#[derive(Copy, Clone, Debug)]
struct BitmapTextRun {
    scale: usize,
    bold: bool,
    fg: Color,
    bg: Option<Color>,
}

/// A rectangular region of cells. Used as a draw clip when a parent node
/// has `Overflow::Hidden`.
#[derive(Copy, Clone, Debug)]
struct ClipRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Same shape as `ClipRect` but in pre-rounded layout coordinates —
/// hit-testing needs the unsnapped numbers so a click on a half-cell
/// boundary doesn't fall through.
#[derive(Copy, Clone, Debug)]
struct ClipRectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl ClipRectF {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn intersect(self, other: ClipRectF) -> ClipRectF {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.w).min(other.x + other.w);
        let bottom = (self.y + self.h).min(other.y + other.h);
        ClipRectF {
            x,
            y,
            w: (right - x).max(0.0),
            h: (bottom - y).max(0.0),
        }
    }
}

impl ClipRect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn intersect(self, other: ClipRect) -> ClipRect {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.w).min(other.x + other.w);
        let bottom = (self.y + self.h).min(other.y + other.h);
        ClipRect {
            x,
            y,
            w: (right - x).max(0),
            h: (bottom - y).max(0),
        }
    }
}

struct TermBuffer {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    /// Stack of nested clipping regions — `cell_mut` returns `None` when
    /// the target coordinate lies outside the top clip. Empty stack = no
    /// clip beyond the natural buffer bounds.
    clip_stack: Vec<ClipRect>,
}

/// Marker stored in the cell *after* a double-width glyph. The leading
/// cell holds the wide `char`; this one tells the flush paths the column
/// is covered by its left neighbour so nothing extra must be printed.
/// `'\0'` can never come from `draw_text` (zero-width chars are skipped),
/// so the marker is unambiguous.
const WIDE_CONT: char = '\0';

/// Terminal cells occupied by `ch`: 2 for wide glyphs (CJK, emoji),
/// 0 for combining marks / control chars, 1 for everything else.
#[inline]
pub(crate) fn char_cells(ch: char) -> usize {
    use unicode_width::UnicodeWidthChar;
    ch.width().unwrap_or(0)
}

/// Display width of `s` in terminal cells (sum of [`char_cells`]).
#[inline]
pub(crate) fn text_cells(s: &str) -> usize {
    s.chars().map(char_cells).sum()
}

#[derive(Copy, Clone, PartialEq)]
struct Cell {
    ch: char,
    fg: Color,
    bg: Color,
    /// Terminal `reverse` (SGR 7) attribute. When `true` the terminal
    /// swaps fg/bg at display time. Used by border styles 2/3 from
    /// Textual's `BORDER_LOCATIONS` table (the cross-combinations).
    reverse: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::WHITE,
            bg: Color::TRANSPARENT,
            reverse: false,
        }
    }
}

impl TermBuffer {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
            clip_stack: Vec::new(),
        }
    }

    fn push_clip(&mut self, rect: ClipRect) {
        let effective = match self.clip_stack.last() {
            Some(parent) => parent.intersect(rect),
            None => rect,
        };
        self.clip_stack.push(effective);
    }

    fn pop_clip(&mut self) {
        self.clip_stack.pop();
    }

    fn cell_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        if x < 0 || y < 0 {
            return None;
        }
        if let Some(clip) = self.clip_stack.last()
            && !clip.contains(x, y)
        {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.cols || y >= self.rows {
            return None;
        }
        self.cells.get_mut(y * self.cols + x)
    }

    /// Opaque fill — replaces *everything* in each cell of the rect:
    /// background, glyph (cleared to space) and foreground (cleared to
    /// the new bg colour so a later text pass starts from a clean
    /// canvas).
    ///
    /// Without the glyph / fg reset, a positioned overlay would let
    /// the underlying text bleed through every cell its bg lands on
    /// — the bg paints, but the old `cell.ch` from a sibling's
    /// `draw_text` is still there, so the screen reads like the layer
    /// stack didn't work.
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        for dy in 0..h {
            for dx in 0..w {
                if let Some(cell) = self.cell_mut(x + dx, y + dy) {
                    cell.ch = ' ';
                    cell.fg = color;
                    cell.bg = color;
                    cell.reverse = false;
                }
            }
        }
    }

    /// Composite `overlay` over every cell in the rect — both bg
    /// *and* fg blend through alpha so glyphs (text, half-block
    /// border edges) dim along with their background. Without
    /// tinting fg too, a translucent backdrop only darkens the
    /// page's empty cells while glyph foregrounds keep their full
    /// brightness — a bevel highlight stays neon-bright on a
    /// blackened backdrop and "doesn't look perekryty".
    ///
    /// Used for translucent layers (modal backdrops, focus glows).
    /// For opaque overwrites prefer [`TermBuffer::fill_rect`].
    fn tint_rect(&mut self, x: i32, y: i32, w: i32, h: i32, overlay: Color) {
        for dy in 0..h {
            for dx in 0..w {
                if let Some(cell) = self.cell_mut(x + dx, y + dy) {
                    cell.bg = blend_over(overlay, cell.bg);
                    cell.fg = blend_over(overlay, cell.fg);
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, fg: Color, bg: Option<Color>) {
        let mut cx = x;
        for ch in text.chars() {
            match char_cells(ch) {
                // Combining marks / control chars: no cell of their own.
                // (No grapheme clustering — the mark is dropped rather
                // than corrupting column accounting.)
                0 => {}
                2 => {
                    // A wide glyph needs both cells writable (in-buffer
                    // *and* in-clip); half a CJK glyph rendered at a clip
                    // edge is worse than a blank, so degrade to spaces
                    // when the pair doesn't fit.
                    let fits = self.cell_mut(cx, y).is_some() && self.cell_mut(cx + 1, y).is_some();
                    for dx in 0..2 {
                        if let Some(cell) = self.cell_mut(cx + dx, y) {
                            cell.ch = match (fits, dx) {
                                (true, 0) => ch,
                                (true, _) => WIDE_CONT,
                                (false, _) => ' ',
                            };
                            cell.fg = fg;
                            if let Some(b) = bg {
                                cell.bg = b;
                            }
                        }
                    }
                    cx += 2;
                    continue;
                }
                _ => {
                    if let Some(cell) = self.cell_mut(cx, y) {
                        cell.ch = ch;
                        cell.fg = fg;
                        if let Some(b) = bg {
                            cell.bg = b;
                        }
                    }
                    cx += 1;
                    continue;
                }
            }
        }
    }

    /// Draw `text` using the bundled 5×7 bitmap font, packing two vertical
    /// pixels per terminal row via half-block glyphs (`▀`, `▄`, `█`).
    ///
    /// `scale` is the integer multiplier per pixel. `scale = 1` already
    /// renders crisp glyphs — most terminals show one cell as ~1×2 physical
    /// pixels, and half-block makes those two pixels independently coloured,
    /// so a logical pixel is roughly square.
    ///
    /// `bold = true` smears every lit *source* pixel one cell to the
    /// right **and** one cell down (and into the down-right diagonal so
    /// corners stay filled). Working in source-pixel space — not in
    /// logical pixels — keeps the stroke weight identical along both
    /// axes regardless of `scale`, so a `+` keeps its arms equal.
    ///
    /// Glyphs are placed at the run's left edge with one logical pixel of
    /// gap *between* them — never trailing — so the text's bounding box
    /// matches what [`text_extent`] reports. When `bg` is `None` the
    /// background of dim pixels is left alone, which lets the text "see
    /// through" to whatever its parent painted (e.g. a coloured button).
    fn draw_text_bitmap(&mut self, x: i32, y: i32, text: &str, run: BitmapTextRun) {
        let BitmapTextRun {
            scale,
            bold,
            fg,
            bg,
        } = run;
        use crate::font::{GLYPH_H, GLYPH_W, glyph};

        // Symmetric bold smear: one extra source pixel on each axis.
        // A source pixel renders as `scale` cells wide × `scale / 2`
        // cell rows tall via half-block packing — and in the standard
        // ~1:2 cell aspect, that's a *square* on screen. Adding one
        // source pixel of smear in each direction therefore gives
        // equal physical stroke thickness on both axes.
        let extra_w = if bold { 1 } else { 0 };
        let extra_h = if bold { 1 } else { 0 };
        let glyph_w_px = (GLYPH_W + extra_w) * scale;
        let glyph_h_px = (GLYPH_H + extra_h) * scale;
        // One logical pixel of dark space between adjacent glyphs —
        // independent of `scale`, so big titles feel tightly kerned.
        let inter_gap: usize = 1;
        let cell_rows = glyph_h_px.div_ceil(2);

        let pixel_at = |bitmap: &[u8; GLYPH_H], col: usize, row: usize| -> bool {
            col < GLYPH_W && row < GLYPH_H && (bitmap[row] >> col) & 1 != 0
        };

        let row_bits = |bitmap: &[u8; GLYPH_H], py: usize, glyph_px: usize| -> bool {
            if py >= glyph_h_px {
                return false;
            }
            let col = glyph_px / scale;
            let row = py / scale;
            if !bold {
                return pixel_at(bitmap, col, row);
            }
            // Cell is lit if *any* source pixel inside the smear box
            // [col-extra_w..=col, row-extra_h..=row] is lit.
            for dy in 0..=extra_h {
                if row < dy {
                    break;
                }
                let r = row - dy;
                for dx in 0..=extra_w {
                    if col < dx {
                        break;
                    }
                    if pixel_at(bitmap, col - dx, r) {
                        return true;
                    }
                }
            }
            false
        };

        let mut cx = x;
        let mut first = true;
        for ch in text.chars() {
            if !first {
                cx += inter_gap as i32;
            }
            first = false;
            let bitmap = glyph(ch);
            for cy in 0..cell_rows {
                let upper_py = cy * 2;
                let lower_py = upper_py + 1;
                for px in 0..glyph_w_px {
                    let upper_on = row_bits(&bitmap, upper_py, px);
                    let lower_on = row_bits(&bitmap, lower_py, px);
                    let cell_x = cx + px as i32;
                    let cell_y = y + cy as i32;
                    let Some(cell) = self.cell_mut(cell_x, cell_y) else {
                        continue;
                    };
                    match (upper_on, lower_on) {
                        (true, true) => {
                            cell.ch = '█';
                            cell.fg = fg;
                            if let Some(b) = bg {
                                cell.bg = b;
                            }
                        }
                        (true, false) => {
                            cell.ch = '▀';
                            cell.fg = fg;
                            if let Some(b) = bg {
                                cell.bg = b;
                            }
                        }
                        (false, true) => {
                            cell.ch = '▄';
                            cell.fg = fg;
                            if let Some(b) = bg {
                                cell.bg = b;
                            }
                        }
                        (false, false) => {
                            if let Some(b) = bg {
                                cell.ch = ' ';
                                cell.bg = b;
                            }
                        }
                    }
                }
            }
            cx += glyph_w_px as i32;
        }
    }

    fn flush<W: Write>(&self, out: &mut W) -> io::Result<()> {
        let mut cur_fg: Option<Color> = None;
        let mut cur_bg: Option<Color> = None;
        let mut cur_reverse = false;
        queue!(out, SetAttribute(Attribute::Reset))?;
        for y in 0..self.rows {
            queue!(out, cursor::MoveTo(0, y as u16))?;
            let mut x = 0;
            while x < self.cols {
                let cell = self.cells[y * self.cols + x];
                apply_cell_colors(out, &mut cur_fg, &mut cur_bg, &mut cur_reverse, cell)?;
                if cell.ch == WIDE_CONT {
                    // Orphaned continuation (its wide lead was painted
                    // over) — print a blank so the column isn't left to
                    // whatever the terminal had. Covered continuations
                    // never reach here: the lead's branch advances by 2.
                    queue!(out, Print(' '))?;
                    x += 1;
                    continue;
                }
                let wide = char_cells(cell.ch) == 2;
                let covered =
                    wide && x + 1 < self.cols && self.cells[y * self.cols + x + 1].ch == WIDE_CONT;
                if wide && !covered {
                    // Clipped wide glyph: the next column belongs to
                    // another cell, so printing the glyph would shift
                    // the rest of the row. Blank this column instead.
                    queue!(out, Print(' '))?;
                    x += 1;
                } else {
                    // The terminal cursor advances by the glyph's full
                    // width, matching the `x` step.
                    queue!(out, Print(cell.ch))?;
                    x += if wide { 2 } else { 1 };
                }
            }
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        Ok(())
    }

    /// Write only the cells that differ from `previous`. Cursor movement
    /// jumps directly to each changed cell with `MoveTo`, avoiding the
    /// row-by-row sweep `flush` does.
    fn flush_diff<W: Write>(&self, previous: &TermBuffer, out: &mut W) -> io::Result<()> {
        debug_assert_eq!(self.cols, previous.cols);
        debug_assert_eq!(self.rows, previous.rows);

        let mut cur_fg: Option<Color> = None;
        let mut cur_bg: Option<Color> = None;
        let mut cur_reverse = false;
        let mut cursor_at: Option<(usize, usize)> = None;
        queue!(out, SetAttribute(Attribute::Reset))?;

        for y in 0..self.rows {
            let mut x = 0;
            while x < self.cols {
                let index = y * self.cols + x;
                let new_cell = self.cells[index];
                if new_cell.ch == WIDE_CONT {
                    // Orphaned continuation — its wide lead was painted
                    // over by a narrow glyph, so no other branch repaints
                    // this column (covered continuations never reach
                    // here: the lead's branch advances by 2). Mirror
                    // `flush` and blank it, but only when the column can
                    // actually differ on screen: either the cell changed,
                    // or the previous frame had it covered by a wide lead
                    // (printing a narrow glyph over half a wide one
                    // leaves terminal-specific garbage in the other half).
                    let prev_cell = previous.cells[index];
                    let was_covered = prev_cell.ch == WIDE_CONT
                        && x > 0
                        && char_cells(previous.cells[index - 1].ch) == 2;
                    if new_cell != prev_cell || was_covered {
                        if cursor_at != Some((x, y)) {
                            queue!(out, cursor::MoveTo(x as u16, y as u16))?;
                        }
                        apply_cell_colors(out, &mut cur_fg, &mut cur_bg, &mut cur_reverse, new_cell)?;
                        queue!(out, Print(' '))?;
                        cursor_at = Some((x + 1, y));
                    }
                    x += 1;
                    continue;
                }
                let wide = char_cells(new_cell.ch) == 2;
                let covered = wide && x + 1 < self.cols && self.cells[index + 1].ch == WIDE_CONT;
                let span = if covered { 2 } else { 1 };
                // A wide glyph spans two columns, so a change in *either*
                // half must repaint the pair — comparing only the lead
                // would leave half-stale glyphs on screen.
                let mut changed = new_cell != previous.cells[index];
                if covered {
                    changed |= self.cells[index + 1] != previous.cells[index + 1];
                }
                if !changed {
                    x += span;
                    continue;
                }
                if cursor_at != Some((x, y)) {
                    queue!(out, cursor::MoveTo(x as u16, y as u16))?;
                }
                apply_cell_colors(out, &mut cur_fg, &mut cur_bg, &mut cur_reverse, new_cell)?;
                if wide && !covered {
                    // Clipped wide glyph — blank the column rather than
                    // shifting the rest of the row right.
                    queue!(out, Print(' '))?;
                } else {
                    queue!(out, Print(new_cell.ch))?;
                }
                cursor_at = Some((x + span, y));
                x += span;
            }
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        Ok(())
    }
}

/// Emit the SGR escape sequences for `cell`, but only when they differ
/// from the cached state (`cur_fg` / `cur_bg` / `cur_reverse`).
///
/// Cells may carry semi-transparent colours (`alpha < 255`). Terminals
/// can't render partial transparency, so we composite against the
/// terminal default (black) and emit an opaque RGB triplet instead.
fn apply_cell_colors<W: Write>(
    out: &mut W,
    cur_fg: &mut Option<Color>,
    cur_bg: &mut Option<Color>,
    cur_reverse: &mut bool,
    cell: Cell,
) -> io::Result<()> {
    // ── reverse attribute ────────────────────────────────────────
    // Textual's cross-combination border styles (BORDER_LOCATIONS
    // values 2 and 3) emit `reverse=True` so the terminal itself
    // flips fg/bg.  We reproduce the exact SGR stream here.
    if cell.reverse != *cur_reverse {
        if cell.reverse {
            queue!(out, SetAttribute(Attribute::Reverse))?;
        } else {
            queue!(out, SetAttribute(Attribute::NoReverse))?;
        }
        *cur_reverse = cell.reverse;
        // The *displayed* colours change when reverse toggles, so
        // force re-emit even if the raw values haven't changed.
        *cur_fg = None;
        *cur_bg = None;
    }

    // ── colour compositing ───────────────────────────────────────
    // Background composite: transparent → reset, partial → blend over
    // black, opaque → keep as-is.
    let bg_resolved = match cell.bg.alpha() {
        0 => None,
        255 => Some(cell.bg),
        _ => Some(blend_over(cell.bg, Color::BLACK)),
    };
    // Foreground composite: when partially transparent, blend over the
    // *resolved* background so the user actually sees the colour.
    let fg_bg = bg_resolved.unwrap_or(Color::BLACK);
    let fg_resolved = if cell.fg.alpha() == 255 {
        cell.fg
    } else {
        blend_over(cell.fg, fg_bg)
    };

    if *cur_fg != Some(fg_resolved) {
        queue!(out, SetForegroundColor(to_xcolor(fg_resolved)))?;
        *cur_fg = Some(fg_resolved);
    }
    let cur_bg_color = bg_resolved.unwrap_or(Color::TRANSPARENT);
    if *cur_bg != Some(cur_bg_color) {
        match bg_resolved {
            None => {
                queue!(out, cstyle::ResetColor)?;
                *cur_bg = Some(Color::TRANSPARENT);
                // ResetColor clears reverse too — re-establish it.
                if *cur_reverse {
                    queue!(out, SetAttribute(Attribute::Reverse))?;
                }
                if let Some(fg) = *cur_fg {
                    queue!(out, SetForegroundColor(to_xcolor(fg)))?;
                }
            }
            Some(bg) => {
                queue!(out, SetBackgroundColor(to_xcolor(bg)))?;
                *cur_bg = Some(bg);
            }
        }
    }
    Ok(())
}

/// Flatten a `Dimension` to logical pixels when possible. Returns
/// `None` for units the TUI can't resolve without extra context
/// (`Percent`, `Em`, `Vw`, …).
fn dimension_to_px(d: &Dimension) -> Option<f32> {
    match d {
        Dimension::Length(v) | Dimension::Px(v) => Some(*v),
        _ => None,
    }
}

/// Convert `style` to `taffy::Style`.
///
/// Used to fork the layout per tag (form widgets used to opt into
/// `border-box` here), but the framework default is now `border-box`
/// for every tag — see `kou_layout::to_taffy` — so this is just a
/// thin pass-through. Kept as a hook so future tag-specific tweaks
/// have an obvious place to land.
fn taffy_style_for(style: &Style, _tag: ElementTag) -> taffy::Style {
    kou_layout::to_taffy(style)
}

/// Default colour for a focused `Input` / `TextArea` border — matches
/// Textual's `$border` from the `catppuccin-mocha` (a.k.a.
/// `textual-dark`) theme. Soft lavender; reads as "active" against
/// both light and dark surfaces.
const INPUT_BORDER_FOCUSED: Color = Color::rgb(0xb4, 0xbe, 0xfe);

/// Default colour for an unfocused `Input` / `TextArea` border —
/// matches Textual's `$border-blurred` from the same theme: a muted
/// blue-grey that recedes into the surface fill.
const INPUT_BORDER_BLURRED: Color = Color::rgb(0x58, 0x5b, 0x70);

/// Which of Textual's four border-cell styles to apply.
///
/// Mirrors Textual's `BORDER_LOCATIONS` values (0–3):
///
/// | Value | Textual expression | Effective display |
/// |-------|---------------------------------------------|----------------------------|
/// | 0 | `inner.rich_style` | fg=border, bg=widget |
/// | 1 | `outer.rich_style` | fg=border, bg=parent |
/// | 2 | `Style(outer.bg, inner.fg, reverse=True)` | fg=border, bg=parent (rev) |
/// | 3 | `Style(inner.bg, outer.fg, reverse=True)` | fg=border, bg=widget (rev) |
///
/// Styles 2 and 3 use the terminal `reverse` attribute exactly as
/// Textual emits it, so the byte stream to the terminal matches.
#[derive(Copy, Clone, Debug)]
enum BorderBg {
    /// Style 0 — widget background, border foreground.
    Inner,
    /// Style 1 — parent background, border foreground.
    Outer,
    /// Style 2 — `reverse` with parent-bg as emitted fg, border-color
    /// as emitted bg.  Terminal swaps them → display matches Outer.
    CrossOuter,
    /// Style 3 — `reverse` with widget-bg as emitted fg, border-color
    /// as emitted bg.  Terminal swaps them → display matches Inner.
    CrossInner,
}

/// 3×3 matrix of border glyphs:
/// rows = (top, middle, bottom), cols = (left, fill, right).
type BorderGlyphs = [[char; 3]; 3];

/// 3×3 matrix of background-source pickers, one per glyph cell.
type BorderLocations = [[BorderBg; 3]; 3];

/// Pick the glyphs and the per-cell background source for a given
/// border style. Mirrors Textual's `BORDER_CHARS` / `BORDER_LOCATIONS`
/// table so a TUI ported from there reads the same.
fn border_table(style: BorderStyle, rounded: bool) -> (BorderGlyphs, BorderLocations) {
    use BorderBg::*;
    // Convenience: rows of widget-bg glyphs.
    const INNER_3: [BorderBg; 3] = [Inner, Inner, Inner];
    const OUTER_3: [BorderBg; 3] = [Outer, Outer, Outer];

    let chars: BorderGlyphs = match style {
        BorderStyle::Solid if rounded => [['╭', '─', '╮'], ['│', ' ', '│'], ['╰', '─', '╯']],
        BorderStyle::Solid
        | BorderStyle::Groove
        | BorderStyle::Ridge
        | BorderStyle::Inset
        | BorderStyle::Outset => [['┌', '─', '┐'], ['│', ' ', '│'], ['└', '─', '┘']],
        BorderStyle::Round => [['╭', '─', '╮'], ['│', ' ', '│'], ['╰', '─', '╯']],
        BorderStyle::Double => [['╔', '═', '╗'], ['║', ' ', '║'], ['╚', '═', '╝']],
        BorderStyle::Dashed => [['┏', '╍', '┓'], ['╏', ' ', '╏'], ['┗', '╍', '┛']],
        BorderStyle::Dotted => [['┌', '┄', '┐'], ['┆', ' ', '┆'], ['└', '┄', '┘']],
        BorderStyle::Heavy => [['┏', '━', '┓'], ['┃', ' ', '┃'], ['┗', '━', '┛']],
        BorderStyle::Ascii => [['+', '-', '+'], ['|', ' ', '|'], ['+', '-', '+']],
        BorderStyle::Inner => [['▗', '▄', '▖'], ['▐', ' ', '▌'], ['▝', '▀', '▘']],
        BorderStyle::Outer => [['▛', '▀', '▜'], ['▌', ' ', '▐'], ['▙', '▄', '▟']],
        BorderStyle::Thick => [['█', '▀', '█'], ['█', ' ', '█'], ['█', '▄', '█']],
        BorderStyle::Block => [['▄', '▄', '▄'], ['█', ' ', '█'], ['▀', '▀', '▀']],
        BorderStyle::Hkey => [['▔', '▔', '▔'], [' ', ' ', ' '], ['▁', '▁', '▁']],
        BorderStyle::Vkey => [['▏', ' ', '▕'], ['▏', ' ', '▕'], ['▏', ' ', '▕']],
        BorderStyle::Tall => [['▊', '▔', '▎'], ['▊', ' ', '▎'], ['▊', '▁', '▎']],
        BorderStyle::Wide => [['▁', '▁', '▁'], ['▎', ' ', '▊'], ['▔', '▔', '▔']],
        BorderStyle::Panel => [['▊', '█', '▎'], ['▊', ' ', '▎'], ['▊', '▁', '▎']],
        BorderStyle::Tab => [['▁', '▁', '▁'], ['▎', ' ', '▊'], ['▔', '▔', '▔']],
        BorderStyle::None | BorderStyle::Hidden | BorderStyle::Blank => {
            [[' ', ' ', ' '], [' ', ' ', ' '], [' ', ' ', ' ']]
        }
        _ => [['┌', '─', '┐'], ['│', ' ', '│'], ['└', '─', '┘']],
    };

    // Where each border cell pulls its background from. Mirrors
    // Textual's `BORDER_LOCATIONS` table verbatim — the half-block
    // families (`Inner`, `Outer`, `Block`, `Tall`, `Panel`, `Wide`,
    // `Tab`) lean on the parent's bg to fake depth, every other style
    // sits flush on the widget's own fill.
    let locations: BorderLocations = match style {
        BorderStyle::Inner => [OUTER_3, OUTER_3, OUTER_3],
        BorderStyle::Block => [OUTER_3, INNER_3, OUTER_3],
        BorderStyle::Tall => [
            [CrossOuter, Inner, Outer],
            [CrossOuter, Inner, Outer],
            [CrossOuter, Inner, Outer],
        ],
        BorderStyle::Panel => [
            [CrossOuter, Inner, Outer],
            [CrossOuter, Inner, Outer],
            [CrossOuter, Inner, Outer],
        ],
        BorderStyle::Wide | BorderStyle::Tab => [OUTER_3, [Inner, Outer, CrossInner], OUTER_3],
        _ => [INNER_3, INNER_3, INNER_3],
    };

    (chars, locations)
}

fn to_xcolor(c: Color) -> XColor {
    let [r, g, b, _a] = c.to_srgb_u8();
    XColor::Rgb { r, g, b }
}

/// Multiply the alpha channel by `factor` (clamped to `0..=1`).
/// Used for opacity cascade — every nested node multiplies the
/// effective opacity, so a 50% wrapper around a 50% child shows
/// through at 25%.
fn scale_alpha(c: Color, factor: f32) -> Color {
    if factor >= 0.999 {
        return c;
    }
    let factor = factor.clamp(0.0, 1.0);
    let [r, g, b, a] = c.to_srgb_u8();
    let new_a = (a as f32 * factor).round().clamp(0.0, 255.0) as u8;
    Color::rgba(r, g, b, new_a)
}

/// Alpha-composite `fg` over `bg` (Porter-Duff "over"). Returns an
/// opaque sRGB colour — terminals only paint solid cells.
fn blend_over(fg: Color, bg: Color) -> Color {
    let [fr, fg_b, fb, fa] = fg.to_srgb_u8();
    let [br, bg_b, bb, _] = bg.to_srgb_u8();
    if fa == 255 {
        return Color::rgb(fr, fg_b, fb);
    }
    if fa == 0 {
        return Color::rgb(br, bg_b, bb);
    }
    let a = fa as f32 / 255.0;
    let r = (fr as f32 * a + br as f32 * (1.0 - a)).round() as u8;
    let g = (fg_b as f32 * a + bg_b as f32 * (1.0 - a)).round() as u8;
    let b = (fb as f32 * a + bb as f32 * (1.0 - a)).round() as u8;
    Color::rgb(r, g, b)
}

/// Recolour the 1-cell border ring of `(x, y, w, h)` with `gradient`,
/// walking the perimeter clockwise from the top-left corner so the
/// gradient reads as one continuous sweep: top row left→right, right
/// column top→bottom, bottom row right→left, left column bottom→top.
///
/// Only the foreground changes — glyphs and backgrounds laid down by
/// `draw_border` stay untouched, so every border style (Round, Double,
/// Tall, …) picks up the gradient for free.
fn paint_border_gradient(
    buf: &mut TermBuffer,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    gradient: &crate::border_gradient::BorderGradient,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let mut ring: Vec<(i32, i32)> = Vec::with_capacity((2 * (w + h)) as usize);
    for cx in 0..w {
        ring.push((x + cx, y));
    }
    for cy in 1..h - 1 {
        ring.push((x + w - 1, y + cy));
    }
    if h > 1 {
        for cx in (0..w).rev() {
            ring.push((x + cx, y + h - 1));
        }
    }
    if w > 1 {
        for cy in (1..h - 1).rev() {
            ring.push((x, y + cy));
        }
    }
    let len = ring.len().max(1) as f32;
    for (index, (cx, cy)) in ring.into_iter().enumerate() {
        if let Some(cell) = buf.cell_mut(cx, cy) {
            cell.fg = gradient.sample(index as f32 / len);
        }
    }
}

/// Kill the word before the caret, readline-style: trailing whitespace
/// goes first, then the word itself, and the whitespace *before* that
/// word survives — `"foo bar baz"` → `"foo bar "`, `"foo"` → `""`.
fn delete_last_word(s: &str) -> String {
    let trimmed = s.trim_end();
    // `char_indices` (not `rfind` + `..=idx`) because the whitespace
    // may be multi-byte — NBSP, U+2000.., ideographic space — and a
    // byte-index `..=idx` slice would split it mid-char and panic.
    match trimmed.char_indices().rfind(|(_, c)| c.is_whitespace()) {
        Some((idx, ws)) => trimmed[..idx + ws.len_utf8()].to_string(),
        None => String::new(),
    }
}

/// `true` when *any* border side has a non-`None` style and a width.
fn border_has_visible_edge(edges: &BorderEdges) -> bool {
    let any = [&edges.top, &edges.right, &edges.bottom, &edges.left];
    any.iter().any(|side| {
        !matches!(side.style, BorderStyle::None | BorderStyle::Hidden)
            && dimension_to_px(&side.width)
                .map(|w| w > 0.0)
                .unwrap_or(false)
    })
}

/// Per-side clip insets (top, right, bottom, left) for a node whose
/// children are clipped (`overflow != visible`): one cell for every side
/// that paints a border rim, so children stop at the padding box instead
/// of stomping the frame.
///
/// Mirrors the side-visibility rules of `TuiRenderer::draw_border`,
/// including the synthetic `tall` frame fabricated for unstyled
/// `<input>` / `<textarea>`.
fn border_clip_insets(node: &TuiNode) -> (i32, i32, i32, i32) {
    let visible = |s: BorderStyle| -> bool {
        !matches!(
            s,
            BorderStyle::None | BorderStyle::Hidden | BorderStyle::Blank
        )
    };
    let border = &node.style.border;
    let mut top = visible(border.top.style);
    let mut right = visible(border.right.style);
    let mut bottom = visible(border.bottom.style);
    let mut left = visible(border.left.style);
    let is_input_like = matches!(node.tag, ElementTag::Input | ElementTag::TextArea);
    if !(top || right || bottom || left) && is_input_like {
        (top, right, bottom, left) = (true, true, true, true);
    }
    (top as i32, right as i32, bottom as i32, left as i32)
}

/// `true` when any corner of `radius` has a non-zero value.
fn border_radius_is_set(radius: &BorderRadius) -> bool {
    let nonzero = |v: &BorderRadiusValue| match v {
        BorderRadiusValue::Single(d) => dimension_to_px(d).map(|x| x > 0.0).unwrap_or(false),
        BorderRadiusValue::Elliptical(a, b) => {
            dimension_to_px(a).map(|x| x > 0.0).unwrap_or(false)
                || dimension_to_px(b).map(|x| x > 0.0).unwrap_or(false)
        }
    };
    nonzero(&radius.top_left)
        || nonzero(&radius.top_right)
        || nonzero(&radius.bottom_left)
        || nonzero(&radius.bottom_right)
}

/// Compute the horizontal offset to honour `text-align` inside a box
/// of width `box_w` containing text of width `text_w`.
fn text_align_offset(align: TextAlign, box_w: f32, text_w: f32) -> f32 {
    if text_w >= box_w {
        return 0.0;
    }
    match align {
        TextAlign::Center => ((box_w - text_w) / 2.0).max(0.0),
        TextAlign::Right | TextAlign::End => (box_w - text_w).max(0.0),
        TextAlign::Justify | TextAlign::JustifyAll => 0.0,
        // `Start` / `Left` / `MatchParent` all hug the left in LTR.
        _ => 0.0,
    }
}

/// Bitmap-render scale factor implied by a `font_size`.
///
/// * `None` / `<= 1.0` → flat single-line text (returns `None`).
/// * `> 1.0` → bitmap text. The base glyph is 5×7 logical pixels rendered with
///   half-block characters, so unscaled it already occupies 5 cells wide × 4
///   cells tall. `scale = max(1, round(font_size / 4))` — a `font_size` of 4
///   roughly equals 4 cells of text height, 8 ≈ 7 cells, 12 ≈ 11 cells, etc.
fn glyph_scale(font_size: Option<f32>) -> Option<usize> {
    let size = font_size?;
    if size <= 1.0 {
        return None;
    }
    Some(((size / 4.0).round().max(1.0)) as usize)
}

/// Layout size of a text run in cells.
///
/// Matches [`TermBuffer::draw_text_bitmap`]: `chars` glyphs of width
/// `(GLYPH_W + 1) * scale` and height `(GLYPH_H + 1) * scale` when bold
/// (`+1` source pixel of smear room on each axis — symmetric in the
/// standard 1:2 cell aspect), separated by a *single* logical pixel of
/// inter-glyph gap with no trailing gap after the last glyph.
fn text_extent(chars: usize, font_size: f32, bold: bool) -> (f32, f32) {
    use crate::font::{GLYPH_H, GLYPH_W};
    match glyph_scale(Some(font_size)) {
        None => (chars as f32, 1.0),
        Some(scale) => {
            let extra = if bold { 1 } else { 0 };
            let glyph_w = (GLYPH_W + extra) * scale;
            let glyph_h_px = (GLYPH_H + extra) * scale;
            let gap: usize = 1;
            let w = if chars == 0 {
                0
            } else {
                chars * glyph_w + chars.saturating_sub(1) * gap
            };
            let h = glyph_h_px.div_ceil(2);
            (w as f32, h as f32)
        }
    }
}

// ── entry point ────────────────────────────────────────────────────────────

/// Run the app with default options.
pub fn launch<F>(app: F) -> Result<(), LaunchError>
where
    F: Fn() -> Element + Copy + 'static,
{
    launch_with_options(app, LaunchOptions::default())
}

/// Run the app with custom options.
pub fn launch_with_options<F>(app: F, options: LaunchOptions) -> Result<(), LaunchError>
where
    F: Fn() -> Element + Copy + 'static,
{
    install_panic_hook(&options);
    let concurrent_budget = options.concurrent_budget;
    let renderer = TuiRenderer::new(options)?;
    let mut reconciler = Reconciler::new(renderer);

    // Install the TUI host adapter so hooks (animation_frame_when,
    // timers, …) can ask the loop to wake them up next iteration.
    let host = crate::TuiHostRuntime::new();
    reconciler
        .runtime()
        .set_host_runtime(Box::new(host.clone()));

    reconciler.mount(component(app));

    // The loop body runs inside a closure so that *any* early `?`
    // return (a paint error mid-session) still falls through to
    // `shutdown()` below — otherwise the user's shell would be left in
    // raw mode / the alternate screen. `shutdown` is idempotent
    // best-effort teardown, so the happy path is unchanged.
    let mut run = || -> Result<(), LaunchError> {
        reconciler.renderer_mut().paint()?;

        loop {
            // 0) Frame-pacing gate: while an animation callback is queued,
            //    instruct the renderer to shorten its next poll by the
            //    time already spent in this iteration. Lets a 60 Hz
            //    animation stay at 60 Hz instead of slipping to ~52 by
            //    paying full `poll_timeout` + work_time per frame.
            //    Parked timers don't frame-pace — they clamp the poll to
            //    their deadline instead, so a 1 s `use_timeout` costs one
            //    wake-up rather than sixty.
            {
                let renderer = reconciler.renderer_mut();
                renderer.set_paced_frame_pending(host.has_pending());
                renderer.set_next_timer_deadline(host.next_deadline());
            }

            // 1) Synchronous tick: drain queued host events + blocking lanes
            //    (SYNC / INPUT_CONTINUOUS / DEFAULT / RETRY). This always runs
            //    every loop turn so user input has the smallest possible
            //    latency.
            reconciler.tick();

            // 2) Concurrent slice: drain TRANSITION / IDLE lanes within
            //    `concurrent_budget`. Anything that doesn't fit gets retried
            //    on the next loop turn, after the next `tick` polls events
            //    again — that's how a long transition can be preempted by
            //    fresh input.
            if reconciler.has_concurrent_work() {
                let budget = kou_core::WorkBudget::for_duration(concurrent_budget);
                reconciler.tick_concurrent(budget);
            }

            // 3) Drain queued host callbacks (animation frames, debounced
            //    timers, …). A callback typically calls a setter, which marks
            //    a scope dirty.
            //
            //    We then call `flush_pending` — **not** `tick` — to apply
            //    those dirty updates before paint. `tick` would re-enter
            //    `poll_events`, blocking for another full `poll_timeout`;
            //    that turns a 60 Hz animation into a 30 Hz one because each
            //    frame would wait the poll twice. `flush_pending` reuses the
            //    same poll cycle.
            let callbacks = host.drain();
            let callbacks_ran = !callbacks.is_empty();
            for cb in callbacks {
                cb();
            }
            if callbacks_ran {
                reconciler.flush_pending();
            }

            if reconciler.renderer().should_quit() {
                break;
            }
            if reconciler.renderer().dirty {
                reconciler.renderer_mut().paint()?;
            }
        }
        Ok(())
    };
    let result = run();
    let shutdown = reconciler.renderer_mut().shutdown();
    result.and(shutdown)
}

// ── Pixmap painting ────────────────────────────────────────────────────────
//
// Direct-to-buffer rasteriser for nodes carrying a `crate::pixmap::Pixmap`
// attachment. Replaces the "thousands of `<span>` runs per frame" path you'd
// otherwise need to colour a video frame — one `SetAttribute` mutation per
// frame, one pass over the node's layout rect, done.

fn paint_pixmap(pix: &crate::pixmap::Pixmap, x: i32, y: i32, w: i32, h: i32, buf: &mut TermBuffer) {
    if w <= 0 || h <= 0 || pix.width == 0 || pix.height == 0 {
        return;
    }
    match pix.mode {
        crate::pixmap::PixmapMode::HalfBlock => paint_pixmap_half_block(pix, x, y, w, h, buf),
        crate::pixmap::PixmapMode::AsciiGradient => paint_pixmap_ascii(pix, x, y, w, h, buf, false),
        crate::pixmap::PixmapMode::ColoredAscii => paint_pixmap_ascii(pix, x, y, w, h, buf, true),
        crate::pixmap::PixmapMode::Braille => paint_pixmap_braille(pix, x, y, w, h, buf),
    }
}

fn paint_pixmap_half_block(
    pix: &crate::pixmap::Pixmap,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    buf: &mut TermBuffer,
) {
    let cols = w as u32;
    let rows = h as u32;
    let mask = pix.quantize_mask();

    // Two pixel rows per terminal row. Each half-cell averages every
    // source pixel that falls inside its span — point-sampling here
    // aliased badly on large downscale ratios (a 1080p frame on an
    // 80-column grid kept 1 pixel in ~180), while the ASCII path
    // already averaged. `cell_span` degrades to a single pixel on
    // upscale, so small sources keep the old nearest-neighbour look.
    for cy in 0..rows {
        let (top_start, top_end) = cell_span(cy * 2, rows * 2, pix.height);
        let (bot_start, bot_end) = cell_span(cy * 2 + 1, rows * 2, pix.height);
        for cx in 0..cols {
            let (x_start, x_end) = cell_span(cx, cols, pix.width);
            let top = quantise_pixel(
                block_mean_rgba(pix, x_start, x_end, top_start, top_end),
                mask,
            );
            let bot = quantise_pixel(
                block_mean_rgba(pix, x_start, x_end, bot_start, bot_end),
                mask,
            );
            let (ch, fg, bg) = classify_half(top, bot);
            if let Some(cell) = buf.cell_mut(x + cx as i32, y + cy as i32) {
                cell.ch = ch;
                cell.fg = fg;
                cell.bg = bg;
            }
        }
    }
}

/// Braille rasteriser — each cell carries a 2×4 dot matrix (`U+2800` block),
/// i.e. 8 source samples per cell against half-block's 2. The trade-off:
/// one foreground colour per cell, so it shines on luma-dominated content
/// (line art, noise fields, shader plasma) and monochrome terminals.
///
/// Dots switch on by comparing each sub-block's luma against a per-cell
/// threshold: the midpoint of the cell's luma range when the cell has
/// contrast (≥ [`BRAILLE_CONTRAST_FLOOR`]), else a fixed mid-grey. The
/// adaptive midpoint keeps edges crisp; the flat fallback stops uniform
/// regions from dithering into noise (flat bright ⇒ all dots, flat dark ⇒
/// blank).
const BRAILLE_CONTRAST_FLOOR: u8 = 32;

fn paint_pixmap_braille(
    pix: &crate::pixmap::Pixmap,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    buf: &mut TermBuffer,
) {
    let cols = w as u32;
    let rows = h as u32;
    let mask = pix.quantize_mask();

    // Unicode braille dot weights by (sub-column, sub-row).
    const DOT_BITS: [[u32; 4]; 2] = [
        [0x01, 0x02, 0x04, 0x40], // left column: dots 1, 2, 3, 7
        [0x08, 0x10, 0x20, 0x80], // right column: dots 4, 5, 6, 8
    ];

    for cy in 0..rows {
        for cx in 0..cols {
            // Mean colour + luma of all 8 sub-blocks of this cell.
            let mut means = [[[0u8; 4]; 4]; 2];
            let mut lumas = [[0u8; 4]; 2];
            let mut lum_min = u8::MAX;
            let mut lum_max = u8::MIN;
            for (sub_x, col_means) in means.iter_mut().enumerate() {
                let (x_start, x_end) = cell_span(cx * 2 + sub_x as u32, cols * 2, pix.width);
                for (sub_y, mean) in col_means.iter_mut().enumerate() {
                    let (y_start, y_end) = cell_span(cy * 4 + sub_y as u32, rows * 4, pix.height);
                    *mean = block_mean_rgba(pix, x_start, x_end, y_start, y_end);
                    let lum = if mean[3] == 0 {
                        0
                    } else {
                        rec601_luma(mean[0], mean[1], mean[2])
                    };
                    lumas[sub_x][sub_y] = lum;
                    lum_min = lum_min.min(lum);
                    lum_max = lum_max.max(lum);
                }
            }

            let threshold = if lum_max.saturating_sub(lum_min) >= BRAILLE_CONTRAST_FLOOR {
                ((lum_min as u16 + lum_max as u16) / 2) as u8
            } else {
                127
            };

            let mut bits: u32 = 0;
            let mut r_sum: u32 = 0;
            let mut g_sum: u32 = 0;
            let mut b_sum: u32 = 0;
            let mut on: u32 = 0;
            for sub_x in 0..2 {
                for sub_y in 0..4 {
                    let mean = means[sub_x][sub_y];
                    if mean[3] > 0 && lumas[sub_x][sub_y] > threshold {
                        bits |= DOT_BITS[sub_x][sub_y];
                        r_sum += mean[0] as u32;
                        g_sum += mean[1] as u32;
                        b_sum += mean[2] as u32;
                        on += 1;
                    }
                }
            }

            let (ch, fg) = if bits == 0 {
                (' ', Color::BLACK)
            } else {
                let mean = quantise_pixel(
                    [
                        (r_sum / on) as u8,
                        (g_sum / on) as u8,
                        (b_sum / on) as u8,
                        255,
                    ],
                    mask,
                );
                let glyph = char::from_u32(0x2800 + bits).unwrap_or('⣿');
                (glyph, Color::rgb(mean[0], mean[1], mean[2]))
            };
            if let Some(cell) = buf.cell_mut(x + cx as i32, y + cy as i32) {
                cell.ch = ch;
                cell.fg = fg;
                cell.bg = Color::BLACK;
            }
        }
    }
}

fn paint_pixmap_ascii(
    pix: &crate::pixmap::Pixmap,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    buf: &mut TermBuffer,
    colored: bool,
) {
    let cols = w as u32;
    let rows = h as u32;
    if cols == 0 || rows == 0 {
        return;
    }
    let ramp: Vec<char> = pix.ascii_ramp.chars().collect();
    let mask = pix.quantize_mask();

    for cy in 0..rows {
        let (y_start, y_end) = cell_span(cy, rows, pix.height);
        for cx in 0..cols {
            let (x_start, x_end) = cell_span(cx, cols, pix.width);
            // Average over every source pixel that falls inside the
            // cell instead of point-sampling its top-left corner —
            // otherwise downscaling a high-resolution frame to a small
            // cell grid throws away ~99% of the colour information and
            // produces obvious banding next to half-block mode (which
            // packs two pixels per row and so loses far less on the
            // same downscale ratio).
            let mean = block_mean_rgba(pix, x_start, x_end, y_start, y_end);
            // Glyph picked from the averaged luma — keeps the ramp
            // stable when adjacent source pixels disagree.
            let lum = if mean[3] == 0 {
                0
            } else {
                rec601_luma(mean[0], mean[1], mean[2])
            };
            let ch = ramp_glyph(&ramp, lum);
            let fg = if colored {
                let q = quantise_pixel(mean, mask);
                Color::rgb(q[0], q[1], q[2])
            } else {
                Color::WHITE
            };
            if let Some(cell) = buf.cell_mut(x + cx as i32, y + cy as i32) {
                cell.ch = ch;
                cell.fg = fg;
                cell.bg = Color::BLACK;
            }
        }
    }
}

/// Integer span `[start, end)` of source pixels covered by cell `cell_index`
/// when `src_size` pixels are mapped onto `cell_count` cells.
///
/// Always returns a non-empty span (`end > start`) — when the source is
/// smaller than the cell grid (upscale) `end` is clamped to `start + 1`
/// so each cell still samples at least one pixel.
#[inline]
fn cell_span(cell_index: u32, cell_count: u32, src_size: u32) -> (u32, u32) {
    if src_size == 0 {
        return (0, 0);
    }
    let start = (cell_index as u64 * src_size as u64 / cell_count as u64) as u32;
    let end = ((cell_index as u64 + 1) * src_size as u64 / cell_count as u64) as u32;
    let end = end.max(start + 1).min(src_size);
    (start, end)
}

/// Mean RGBA over a rectangular block of source pixels.
///
/// Colour channels are averaged only over **opaque** pixels so a few
/// transparent samples on the edge of a sprite don't drag the visible
/// colour toward black. Alpha is averaged across the whole block so a
/// half-transparent cell still reads as half-transparent for the glyph
/// picker.
#[inline]
fn block_mean_rgba(
    pix: &crate::pixmap::Pixmap,
    x_start: u32,
    x_end: u32,
    y_start: u32,
    y_end: u32,
) -> [u8; 4] {
    let mut r_sum: u32 = 0;
    let mut g_sum: u32 = 0;
    let mut b_sum: u32 = 0;
    let mut a_sum: u32 = 0;
    let mut opaque: u32 = 0;
    let total = (y_end - y_start) * (x_end - x_start);
    for py in y_start..y_end {
        for px in x_start..x_end {
            let pixel = pix.pixel(px, py);
            a_sum += pixel[3] as u32;
            if pixel[3] > 0 {
                r_sum += pixel[0] as u32;
                g_sum += pixel[1] as u32;
                b_sum += pixel[2] as u32;
                opaque += 1;
            }
        }
    }
    if opaque == 0 {
        return [0, 0, 0, 0];
    }
    [
        (r_sum / opaque) as u8,
        (g_sum / opaque) as u8,
        (b_sum / opaque) as u8,
        (a_sum / total.max(1)) as u8,
    ]
}

#[inline]
fn quantise_pixel(p: [u8; 4], mask: u8) -> [u8; 4] {
    // Mask only the colour channels; alpha keeps its full resolution
    // so transparent halves stay transparent (the classifier reads
    // alpha == 0 to pick `' '` vs `▀`).
    [p[0] & mask, p[1] & mask, p[2] & mask, p[3]]
}

fn classify_half(top: [u8; 4], bot: [u8; 4]) -> (char, Color, Color) {
    let top_on = top[3] > 0;
    let bot_on = bot[3] > 0;
    let tc = Color::rgb(top[0], top[1], top[2]);
    let bc = Color::rgb(bot[0], bot[1], bot[2]);
    // Rule for transparent halves: fall back to opaque black so the
    // previous frame doesn't bleed through (`flush_diff` reads
    // `(ch, fg, bg)` and treats unchanged cells as no-op).
    match (top_on, bot_on) {
        (true, true) => ('▀', tc, bc),
        (true, false) => ('▀', tc, Color::BLACK),
        (false, true) => ('▄', bc, Color::BLACK),
        (false, false) => (' ', Color::BLACK, Color::BLACK),
    }
}

#[inline]
fn rec601_luma(r: u8, g: u8, b: u8) -> u8 {
    let y = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    y.clamp(0.0, 255.0) as u8
}

#[inline]
fn ramp_glyph(ramp: &[char], luma: u8) -> char {
    if ramp.is_empty() {
        return ' ';
    }
    let idx = (luma as usize * (ramp.len() - 1)) / 255;
    ramp[idx]
}

/// Restore terminal on panic so the user gets a usable shell back.
fn install_panic_hook(options: &LaunchOptions) {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    let alternate = options.alternate_screen;
    let mouse = options.enable_mouse;
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let mut out = io::stdout();
            let _ = execute!(out, cev::PopKeyboardEnhancementFlags);
            if mouse {
                let _ = execute!(out, cev::DisableMouseCapture);
            }
            if alternate {
                let _ = execute!(out, terminal::LeaveAlternateScreen);
            }
            let _ = execute!(out, cursor::Show);
            let _ = terminal::disable_raw_mode();
            previous(info);
        }));
    });
}

#[cfg(test)]
mod wide_char_tests {
    use super::*;

    fn ch_at(buf: &TermBuffer, x: usize, y: usize) -> char {
        buf.cells[y * buf.cols + x].ch
    }

    #[test]
    fn char_and_text_cells() {
        assert_eq!(char_cells('a'), 1);
        assert_eq!(char_cells('日'), 2);
        assert_eq!(char_cells('😀'), 2);
        assert_eq!(char_cells('\u{0301}'), 0); // combining acute
        assert_eq!(text_cells("日aб"), 4);
        assert_eq!(text_cells(""), 0);
    }

    #[test]
    fn draw_text_marks_wide_continuations() {
        let mut buf = TermBuffer::new(10, 1);
        buf.draw_text(0, 0, "日aé", Color::WHITE, None);
        assert_eq!(ch_at(&buf, 0, 0), '日');
        assert_eq!(ch_at(&buf, 1, 0), WIDE_CONT);
        assert_eq!(ch_at(&buf, 2, 0), 'a');
        assert_eq!(ch_at(&buf, 3, 0), 'é');
        assert_eq!(ch_at(&buf, 4, 0), ' '); // untouched default
    }

    #[test]
    fn wide_glyph_clipped_at_buffer_edge_degrades_to_space() {
        let mut buf = TermBuffer::new(3, 1);
        // 'a' then '日' starting at the last column — the wide glyph
        // can't fit, so its visible half must blank out, not bleed.
        buf.draw_text(0, 0, "ab日", Color::WHITE, None);
        assert_eq!(ch_at(&buf, 0, 0), 'a');
        assert_eq!(ch_at(&buf, 1, 0), 'b');
        assert_eq!(ch_at(&buf, 2, 0), ' ');
    }

    #[test]
    fn wide_glyph_clipped_by_clip_rect_degrades_to_space() {
        let mut buf = TermBuffer::new(10, 1);
        buf.push_clip(ClipRect {
            x: 0,
            y: 0,
            w: 3,
            h: 1,
        });
        buf.draw_text(0, 0, "ab日", Color::WHITE, None);
        buf.pop_clip();
        assert_eq!(ch_at(&buf, 0, 0), 'a');
        assert_eq!(ch_at(&buf, 1, 0), 'b');
        assert_eq!(ch_at(&buf, 2, 0), ' ');
        assert_eq!(ch_at(&buf, 3, 0), ' ');
    }

    #[test]
    fn zero_width_chars_take_no_cell() {
        let mut buf = TermBuffer::new(10, 1);
        buf.draw_text(0, 0, "e\u{0301}x", Color::WHITE, None);
        assert_eq!(ch_at(&buf, 0, 0), 'e');
        assert_eq!(ch_at(&buf, 1, 0), 'x');
    }

    #[test]
    fn narrow_text_layout_unchanged() {
        let mut buf = TermBuffer::new(10, 1);
        buf.draw_text(2, 0, "hi", Color::WHITE, None);
        assert_eq!(ch_at(&buf, 2, 0), 'h');
        assert_eq!(ch_at(&buf, 3, 0), 'i');
    }

    /// Printable payload of a flush: the raw stream minus the CSI
    /// escape sequences (`MoveTo`, SGR colours, …) — what would land
    /// in visible cells.
    fn printable(bytes: &[u8]) -> String {
        let s = String::from_utf8_lossy(bytes);
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c != '\x1b' {
                out.push(c);
                continue;
            }
            if chars.next() == Some('[') {
                // CSI: parameter/intermediate bytes end at the first
                // final byte in `@`..=`~`.
                for c2 in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c2) {
                        break;
                    }
                }
            }
        }
        out
    }

    #[test]
    fn flush_diff_blanks_orphaned_wide_continuation() {
        let mut prev = TermBuffer::new(4, 1);
        prev.draw_text(0, 0, "日", Color::WHITE, None);
        let mut next = TermBuffer::new(4, 1);
        next.draw_text(0, 0, "日", Color::WHITE, None);
        // Overwrite the lead with a narrow glyph, orphaning the
        // continuation cell at x=1 (same colours as before, so a pure
        // cell comparison would miss the half-stale glyph).
        next.cells[0].ch = 'a';
        let mut out: Vec<u8> = Vec::new();
        next.flush_diff(&prev, &mut out).unwrap();
        assert_eq!(printable(&out), "a ");
    }

    #[test]
    fn flush_diff_skips_unchanged_covered_pair() {
        let mut prev = TermBuffer::new(4, 1);
        prev.draw_text(0, 0, "日", Color::WHITE, None);
        let mut next = TermBuffer::new(4, 1);
        next.draw_text(0, 0, "日", Color::WHITE, None);
        let mut out: Vec<u8> = Vec::new();
        next.flush_diff(&prev, &mut out).unwrap();
        assert_eq!(printable(&out), "");
    }

    #[test]
    fn flush_diff_skips_unchanged_orphan() {
        let mut prev = TermBuffer::new(4, 1);
        prev.draw_text(0, 0, "日", Color::WHITE, None);
        prev.cells[0].ch = 'a';
        let mut next = TermBuffer::new(4, 1);
        next.draw_text(0, 0, "日", Color::WHITE, None);
        next.cells[0].ch = 'a';
        // The orphan was already blanked by the previous flush — no
        // spurious repaint this frame.
        let mut out: Vec<u8> = Vec::new();
        next.flush_diff(&prev, &mut out).unwrap();
        assert_eq!(printable(&out), "");
    }
}

#[cfg(test)]
mod delete_last_word_tests {
    use super::*;

    #[test]
    fn readline_semantics() {
        assert_eq!(delete_last_word("foo bar baz"), "foo bar ");
        assert_eq!(delete_last_word("foo bar "), "foo ");
        assert_eq!(delete_last_word("foo"), "");
        assert_eq!(delete_last_word(""), "");
    }

    #[test]
    fn multibyte_whitespace_does_not_panic() {
        // NBSP / em-space / ideographic space are multi-byte: slicing
        // at `byte_idx + 1` used to split the char and panic.
        assert_eq!(delete_last_word("foo\u{a0}bar"), "foo\u{a0}");
        assert_eq!(delete_last_word("foo\u{2003}bar"), "foo\u{2003}");
        assert_eq!(delete_last_word("foo\u{3000}bar"), "foo\u{3000}");
    }
}

#[cfg(test)]
mod key_translation_tests {
    use super::*;

    #[test]
    fn insert_capslock_backtab_map_to_named_keys() {
        assert_eq!(translate_key(cev::KeyCode::Insert), Key::Insert);
        assert_eq!(translate_key(cev::KeyCode::CapsLock), Key::CapsLock);
        assert_eq!(translate_key(cev::KeyCode::BackTab), Key::Tab);
    }

    #[test]
    fn meta_and_hyper_modifiers_translate() {
        let mods = translate_modifiers(cev::KeyModifiers::META | cev::KeyModifiers::HYPER);
        assert!(mods.contains(Modifiers::META));
        assert!(mods.contains(Modifiers::HYPER));
        let cmd = translate_modifiers(cev::KeyModifiers::SUPER);
        assert!(cmd.contains(Modifiers::META));
    }
}

#[cfg(test)]
mod renderer_state_tests {
    use super::*;

    fn renderer() -> TuiRenderer {
        let mut r = TuiRenderer::new_headless(LaunchOptions::default());
        r.ensure_root().expect("root node");
        r
    }

    fn add_div(r: &mut TuiRenderer, id: HostId, parent: HostId, style: Style) {
        r.apply_one(&Mutation::CreateElement {
            id,
            tag: ElementTag::Div,
            namespace: None,
        });
        r.apply_one(&Mutation::SetStyle {
            id,
            style: Box::new(style),
        });
        r.apply_one(&Mutation::AppendChild { parent, child: id });
    }

    #[test]
    fn bounding_rect_accumulates_ancestor_offsets() {
        let mut r = renderer();
        // Root is flex-col: a 3-row spacer pushes the container down,
        // so the nested child's *viewport* position (0, 3) differs from
        // its parent-relative taffy location (0, 0).
        add_div(&mut r, 1, ROOT_ID, Style::flex_col().width(10.0).height(3.0));
        add_div(&mut r, 2, ROOT_ID, Style::flex_col().width(10.0).height(5.0));
        add_div(&mut r, 3, 2, Style::flex_col().width(4.0).height(1.0));
        r.compute_layout().expect("layout");

        let rect = r.bounding_rect(3).expect("rect");
        assert_eq!((rect.x, rect.y), (0.0, 3.0));
        assert_eq!((rect.width, rect.height), (4.0, 1.0));
    }

    #[test]
    fn bounding_rect_subtracts_ancestor_scroll() {
        let mut r = renderer();
        let mut container = Style::flex_col().width(10.0).height(3.0);
        container.overflow = kou_style::Overflow::Scroll;
        add_div(&mut r, 1, ROOT_ID, container);
        add_div(&mut r, 2, 1, Style::flex_col().width(10.0).height(1.0));
        add_div(&mut r, 3, 1, Style::flex_col().width(10.0).height(1.0));
        add_div(&mut r, 4, 1, Style::flex_col().width(10.0).height(1.0));
        r.compute_layout().expect("layout");
        r.auto_scroll.insert(1, (0.0, 2.0));

        // Third row sits at y=2 inside the container; scrolled down by
        // 2 it lands back on the container's top edge — the same
        // translation `draw_node` / `hit_test_rec` apply.
        let rect = r.bounding_rect(4).expect("rect");
        assert_eq!((rect.x, rect.y), (0.0, 0.0));
    }

    #[test]
    fn replace_with_sibling_already_under_same_parent() {
        let mut r = renderer();
        // children: [1, 2, 3]; replacing 3 with 1 makes the retain drop
        // *two* entries (1's old slot and 3 itself) — the insertion
        // index captured before the retain used to overshoot the list
        // and panic in `Vec::insert`.
        add_div(&mut r, 1, ROOT_ID, Style::flex_col());
        add_div(&mut r, 2, ROOT_ID, Style::flex_col());
        add_div(&mut r, 3, ROOT_ID, Style::flex_col());
        r.apply_one(&Mutation::ReplaceWith {
            id: 3,
            replacement: 1,
        });

        assert_eq!(r.nodes[&ROOT_ID].children, vec![2, 1]);
        assert!(!r.nodes.contains_key(&3));
        assert_eq!(r.nodes[&1].parent, Some(ROOT_ID));
    }

    #[test]
    fn replace_with_fresh_node_keeps_slot() {
        let mut r = renderer();
        add_div(&mut r, 1, ROOT_ID, Style::flex_col());
        add_div(&mut r, 2, ROOT_ID, Style::flex_col());
        add_div(&mut r, 3, ROOT_ID, Style::flex_col());
        r.apply_one(&Mutation::CreateElement {
            id: 9,
            tag: ElementTag::Div,
            namespace: None,
        });
        r.apply_one(&Mutation::ReplaceWith {
            id: 2,
            replacement: 9,
        });

        assert_eq!(r.nodes[&ROOT_ID].children, vec![1, 9, 3]);
        assert_eq!(r.nodes[&9].parent, Some(ROOT_ID));
        assert!(!r.nodes.contains_key(&2));
    }
}
