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
    ClickEvent, DomEvent, EventKind, FocusEvent, FocusKind, Key, KeyKind, KeyboardEvent, Modifiers,
    MouseButton, PointerEvent, PointerKind,
};
use kou_renderer::{
    AttrName, AttrValue, ElementTag, EventSink, HostId, Mutation, ROOT_ID, Renderer,
};
use kou_style::{Color, Dimension, Style};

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
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            poll_timeout: Duration::from_millis(16),
            enable_mouse: true,
            alternate_screen: true,
        }
    }
}

#[derive(Debug)]
struct TuiNode {
    #[allow(dead_code, reason = "kept for z-order / role in later phases")]
    tag: ElementTag,
    style: Style,
    text: Option<String>,
    children: Vec<HostId>,
    parent: Option<HostId>,
    taffy: Option<taffy::NodeId>,
    listeners: FxHashSet<EventKind>,
    attrs: FxHashMap<AttrName, AttrValue>,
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
        }
    }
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
    dirty: bool,
    initialized: bool,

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
        if options.alternate_screen {
            execute!(stdout, terminal::EnterAlternateScreen)?;
        }
        execute!(stdout, cursor::Hide)?;
        if options.enable_mouse {
            execute!(stdout, cev::EnableMouseCapture)?;
        }

        Ok(Self {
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
            options,
            stdout,
        })
    }

    pub fn shutdown(&mut self) -> Result<(), LaunchError> {
        if self.options.enable_mouse {
            let _ = execute!(self.stdout, cev::DisableMouseCapture);
        }
        if self.options.alternate_screen {
            let _ = execute!(self.stdout, terminal::LeaveAlternateScreen);
        }
        let _ = execute!(self.stdout, cursor::Show);
        let _ = terminal::disable_raw_mode();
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
        let root_style = Style::flex_col()
            .width(cols as f32)
            .height(rows as f32)
            .justify_content(kou_style::JustifyContent::Center)
            .align_items(kou_style::AlignItems::Center);

        let tnode = self.taffy.new_leaf(kou_layout::to_taffy(&root_style))?;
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
    pub fn paint(&mut self) -> Result<(), LaunchError> {
        self.ensure_root()?;
        self.update_text_sizes();
        self.compute_layout()?;

        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        queue!(self.stdout, terminal::Clear(terminal::ClearType::All))?;
        let mut buf = TermBuffer::new(cols as usize, rows as usize);
        self.draw_node(self.root, 0.0, 0.0, &mut buf);
        buf.flush(&mut self.stdout)?;
        self.stdout.flush()?;
        self.dirty = false;
        Ok(())
    }

    fn update_text_sizes(&mut self) {
        // Walk all text nodes and make sure their taffy style reflects the
        // current text length and (cascaded) font_size.
        let ids: Vec<HostId> = self.nodes.keys().copied().collect();
        for id in ids {
            let (taffy_id, text_chars) = {
                let Some(node) = self.nodes.get(&id) else {
                    continue;
                };
                let Some(text) = &node.text else { continue };
                let Some(tid) = node.taffy else { continue };
                (tid, text.chars().count())
            };
            let font_size = self.inherited_font_size(id).unwrap_or(1.0);
            let (w, h) = text_extent(text_chars, font_size);
            let style = self.nodes[&id].style.clone();
            let mut taffy_style = kou_layout::to_taffy(&style);
            taffy_style.size.width = taffy::Dimension::length(w);
            taffy_style.size.height = taffy::Dimension::length(h);
            let _ = self.taffy.set_style(taffy_id, taffy_style);
        }
    }

    /// Walk up the parent chain looking for the nearest `font_size`.
    fn inherited_font_size(&self, id: HostId) -> Option<f32> {
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let node = self.nodes.get(&nid)?;
            if let Some(fs) = node.style.font_size {
                return Some(fs);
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

    fn draw_node(&self, id: HostId, ox: f32, oy: f32, buf: &mut TermBuffer) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let Some(taffy_id) = node.taffy else { return };
        let layout = match self.taffy.layout(taffy_id) {
            Ok(l) => l,
            Err(_) => return,
        };
        let x = ox + layout.location.x;
        let y = oy + layout.location.y;
        let w = layout.size.width;
        let h = layout.size.height;

        // background fill
        if let Some(bg) = node.style.background {
            buf.fill_rect(x as i32, y as i32, w as i32, h as i32, bg);
        }

        // text
        if let Some(text) = &node.text {
            let fg = self.inherited_color(id).unwrap_or(Color::WHITE);
            let bg = node.style.background;
            let font_size = self.inherited_font_size(id);
            match glyph_scale(font_size) {
                None => buf.draw_text(x as i32, y as i32, text, fg, bg),
                Some(scale) => buf.draw_text_bitmap(x as i32, y as i32, text, scale, fg, bg),
            }
        }

        for &c in &node.children {
            self.draw_node(c, x, y, buf);
        }
    }

    fn hit_test(&self, col: u16, row: u16) -> Option<HostId> {
        self.hit_test_rec(self.root, 0.0, 0.0, col as f32, row as f32)
    }

    fn hit_test_rec(&self, id: HostId, ox: f32, oy: f32, x: f32, y: f32) -> Option<HostId> {
        let node = self.nodes.get(&id)?;
        let taffy_id = node.taffy?;
        let layout = self.taffy.layout(taffy_id).ok()?;
        let nx = ox + layout.location.x;
        let ny = oy + layout.location.y;
        let nw = layout.size.width;
        let nh = layout.size.height;
        if x < nx || y < ny || x >= nx + nw || y >= ny + nh {
            return None;
        }
        // Deepest match wins.
        for &c in node.children.iter().rev() {
            if let Some(hit) = self.hit_test_rec(c, nx, ny, x, y) {
                return Some(hit);
            }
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
                self.last_press = Some((target, button));
                self.pending_events.push(DomEvent::Pointer(PointerEvent {
                    kind: PointerKind::Down,
                    target,
                    pos,
                    button,
                    modifiers: mods,
                }));
            }
            cev::MouseEventKind::Up(btn) => {
                let button = translate_mouse_button(btn);
                self.pending_events.push(DomEvent::Pointer(PointerEvent {
                    kind: PointerKind::Up,
                    target,
                    pos,
                    button,
                    modifiers: mods,
                }));
                if let Some((press_target, press_btn)) = self.last_press.take()
                    && press_btn == button
                    && press_target == target
                {
                    self.pending_events.push(DomEvent::Click(ClickEvent {
                        target,
                        button,
                        modifiers: mods,
                    }));
                }
            }
            cev::MouseEventKind::Drag(_) | cev::MouseEventKind::Moved => {
                let button = match me.kind {
                    cev::MouseEventKind::Drag(b) => translate_mouse_button(b),
                    _ => MouseButton::Left,
                };
                self.pending_events.push(DomEvent::Pointer(PointerEvent {
                    kind: PointerKind::Move,
                    target,
                    pos,
                    button,
                    modifiers: mods,
                }));
                if self.hovered != Some(target) {
                    if let Some(prev) = self.hovered {
                        self.pending_events.push(DomEvent::Pointer(PointerEvent {
                            kind: PointerKind::Leave,
                            target: prev,
                            pos,
                            button,
                            modifiers: mods,
                        }));
                    }
                    self.pending_events.push(DomEvent::Pointer(PointerEvent {
                        kind: PointerKind::Enter,
                        target,
                        pos,
                        button,
                        modifiers: mods,
                    }));
                    self.hovered = Some(target);
                }
            }
            cev::MouseEventKind::ScrollUp => {
                self.pending_events
                    .push(DomEvent::Scroll(kou_events::ScrollEvent {
                        target,
                        delta: (0.0, -1.0),
                    }));
            }
            cev::MouseEventKind::ScrollDown => {
                self.pending_events
                    .push(DomEvent::Scroll(kou_events::ScrollEvent {
                        target,
                        delta: (0.0, 1.0),
                    }));
            }
            cev::MouseEventKind::ScrollLeft => {
                self.pending_events
                    .push(DomEvent::Scroll(kou_events::ScrollEvent {
                        target,
                        delta: (-1.0, 0.0),
                    }));
            }
            cev::MouseEventKind::ScrollRight => {
                self.pending_events
                    .push(DomEvent::Scroll(kou_events::ScrollEvent {
                        target,
                        delta: (1.0, 0.0),
                    }));
            }
        }
    }

    fn translate_key(&mut self, ke: cev::KeyEvent) {
        // Ctrl-C / Ctrl-Q / Esc → quit
        if matches!(ke.code, cev::KeyCode::Char('c' | 'q') if ke.modifiers.contains(cev::KeyModifiers::CONTROL))
            || matches!(ke.code, cev::KeyCode::Esc)
        {
            self.should_quit = true;
            return;
        }

        if !matches!(
            ke.kind,
            cev::KeyEventKind::Press | cev::KeyEventKind::Repeat
        ) {
            return;
        }
        let key = translate_key(ke.code);
        let target = self.focused.unwrap_or(self.root);
        self.pending_events.push(DomEvent::Keyboard(KeyboardEvent {
            kind: KeyKind::Down,
            target,
            key,
            modifiers: translate_modifiers(ke.modifiers),
        }));
    }

    fn translate_resize(&mut self) {
        let (cols, rows) = terminal::size().unwrap_or((80, 24));
        if let Some(node) = self.nodes.get_mut(&self.root) {
            node.style.width = Some(Dimension::Length(cols as f32));
            node.style.height = Some(Dimension::Length(rows as f32));
            if let Some(taffy_id) = node.taffy {
                let _ = self
                    .taffy
                    .set_style(taffy_id, kou_layout::to_taffy(&node.style));
            }
        }
        self.dirty = true;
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
        if cev::poll(self.options.poll_timeout).unwrap_or(false) {
            while let Ok(true) = cev::poll(Duration::from_millis(0)) {
                match cev::read() {
                    Ok(cev::Event::Mouse(me)) => self.translate_mouse(me),
                    Ok(cev::Event::Key(ke)) => self.translate_key(ke),
                    Ok(cev::Event::Resize(_, _)) => self.translate_resize(),
                    Ok(cev::Event::FocusGained) => {
                        if let Some(t) = self.focused {
                            self.pending_events.push(DomEvent::Focus(FocusEvent {
                                kind: FocusKind::Focus,
                                target: t,
                            }));
                        }
                    }
                    Ok(cev::Event::FocusLost) => {
                        if let Some(t) = self.focused {
                            self.pending_events.push(DomEvent::Focus(FocusEvent {
                                kind: FocusKind::Blur,
                                target: t,
                            }));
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
}

impl TuiRenderer {
    fn apply_one(&mut self, m: &Mutation) {
        match m {
            Mutation::CreateElement { id, tag } => {
                let node = TuiNode::new_element(*tag);
                let tnode = self.taffy.new_leaf(taffy::Style::default()).expect("taffy");
                let mut node = node;
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
            }
            Mutation::CreateText { id, text } => {
                // Real size (with cascaded font_size) is set by
                // `update_text_sizes` on the next `paint`.
                let mut node = TuiNode::new_text(text.clone());
                let mut style = taffy::Style::default();
                style.size.width = taffy::Dimension::length(text.chars().count() as f32);
                style.size.height = taffy::Dimension::length(1.0);
                let tnode = self.taffy.new_leaf(style).expect("taffy");
                node.taffy = Some(tnode);
                self.nodes.insert(*id, node);
            }
            Mutation::RemoveNode { id } => self.remove_subtree(*id),
            Mutation::SetAttribute { id, name, value } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.attrs.insert(name.clone(), value.clone());
                }
            }
            Mutation::RemoveAttribute { id, name } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.attrs.remove(name);
                }
            }
            Mutation::SetText { id, text } => {
                // Size with cascaded font_size is recomputed in
                // `update_text_sizes`; here we just stash the new string.
                if let Some(n) = self.nodes.get_mut(id) {
                    n.text = Some(text.clone());
                }
            }
            Mutation::SetStyle { id, style } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.style = style.clone();
                    if let Some(t) = n.taffy {
                        let _ = self.taffy.set_style(t, kou_layout::to_taffy(style));
                    }
                }
            }
            Mutation::AppendChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.push(*child);
                }
                if let Some(c) = self.nodes.get_mut(child) {
                    c.parent = Some(*parent);
                }
                if let (Some(pt), Some(ct)) = (
                    self.nodes.get(parent).and_then(|n| n.taffy),
                    self.nodes.get(child).and_then(|n| n.taffy),
                ) {
                    let _ = self.taffy.add_child(pt, ct);
                }
            }
            Mutation::InsertBefore {
                parent,
                new_child,
                anchor,
            } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    let pos = p.children.iter().position(|c| c == anchor);
                    if let Some(i) = pos {
                        p.children.insert(i, *new_child);
                    } else {
                        p.children.push(*new_child);
                    }
                }
                if let Some(c) = self.nodes.get_mut(new_child) {
                    c.parent = Some(*parent);
                }
                // Rebuild taffy children for simplicity (Phase 1).
                self.sync_taffy_children(*parent);
            }
            Mutation::RemoveChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.retain(|c| c != child);
                }
                self.sync_taffy_children(*parent);
            }
            Mutation::AttachListener { id, kind } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.listeners.insert(*kind);
                }
            }
            Mutation::DetachListener { id, kind } => {
                if let Some(n) = self.nodes.get_mut(id) {
                    n.listeners.remove(kind);
                }
            }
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
    if m.contains(cev::KeyModifiers::SUPER) {
        out |= Modifiers::META;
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
        cev::KeyCode::Backspace => Key::Backspace,
        cev::KeyCode::Delete => Key::Delete,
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

struct TermBuffer {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

#[derive(Copy, Clone)]
struct Cell {
    ch: char,
    fg: Color,
    bg: Color,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::WHITE,
            bg: Color::TRANSPARENT,
        }
    }
}

impl TermBuffer {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
        }
    }

    fn cell_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        if x < 0 || y < 0 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.cols || y >= self.rows {
            return None;
        }
        self.cells.get_mut(y * self.cols + x)
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        for dy in 0..h {
            for dx in 0..w {
                if let Some(cell) = self.cell_mut(x + dx, y + dy) {
                    cell.bg = color;
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, fg: Color, bg: Option<Color>) {
        for (i, ch) in text.chars().enumerate() {
            if let Some(cell) = self.cell_mut(x + i as i32, y) {
                cell.ch = ch;
                cell.fg = fg;
                if let Some(b) = bg {
                    cell.bg = b;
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
    /// Glyphs are placed at the run's left edge with one logical pixel of
    /// gap *between* them — never trailing — so the text's bounding box
    /// matches what [`text_extent`] reports. When `bg` is `None` the
    /// background of dim pixels is left alone, which lets the text "see
    /// through" to whatever its parent painted (e.g. a coloured button).
    fn draw_text_bitmap(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        scale: usize,
        fg: Color,
        bg: Option<Color>,
    ) {
        use crate::font::{GLYPH_H, GLYPH_W, glyph};

        let glyph_w_px = GLYPH_W * scale;
        let glyph_h_px = GLYPH_H * scale;
        let inter_gap = scale; // 1 pixel of dark space between adjacent glyphs.
        let cell_rows = glyph_h_px.div_ceil(2);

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
                    let lx = px / scale;
                    let upper_on = upper_py < glyph_h_px
                        && (bitmap[upper_py / scale] >> lx) & 1 != 0;
                    let lower_on = lower_py < glyph_h_px
                        && (bitmap[lower_py / scale] >> lx) & 1 != 0;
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

    fn flush(&self, out: &mut Stdout) -> io::Result<()> {
        let mut cur_fg: Option<Color> = None;
        let mut cur_bg: Option<Color> = None;
        queue!(out, SetAttribute(Attribute::Reset))?;
        for y in 0..self.rows {
            queue!(out, cursor::MoveTo(0, y as u16))?;
            for x in 0..self.cols {
                let cell = self.cells[y * self.cols + x];
                if cur_fg != Some(cell.fg) {
                    queue!(out, SetForegroundColor(to_xcolor(cell.fg)))?;
                    cur_fg = Some(cell.fg);
                }
                if cur_bg != Some(cell.bg) {
                    if cell.bg.a == 0 {
                        queue!(out, cstyle::ResetColor)?;
                        cur_bg = Some(Color::TRANSPARENT);
                        if let Some(fg) = cur_fg {
                            queue!(out, SetForegroundColor(to_xcolor(fg)))?;
                        }
                    } else {
                        queue!(out, SetBackgroundColor(to_xcolor(cell.bg)))?;
                        cur_bg = Some(cell.bg);
                    }
                }
                queue!(out, Print(cell.ch))?;
            }
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        Ok(())
    }
}

fn to_xcolor(c: Color) -> XColor {
    XColor::Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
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
/// `GLYPH_W * scale` separated by `scale` cells of inter-glyph gap, with no
/// trailing gap after the last glyph.
fn text_extent(chars: usize, font_size: f32) -> (f32, f32) {
    use crate::font::{GLYPH_H, GLYPH_W};
    match glyph_scale(Some(font_size)) {
        None => (chars as f32, 1.0),
        Some(scale) => {
            let glyph_w = GLYPH_W * scale;
            let gap = scale;
            let w = if chars == 0 {
                0
            } else {
                chars * glyph_w + chars.saturating_sub(1) * gap
            };
            let h = (GLYPH_H * scale).div_ceil(2);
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
    let renderer = TuiRenderer::new(options)?;
    let mut reconciler = Reconciler::new(renderer);
    reconciler.mount(component(app));
    reconciler.renderer_mut().paint()?;

    loop {
        let did_work = reconciler.tick();
        if reconciler.renderer().should_quit() {
            break;
        }
        if did_work || reconciler.renderer().dirty {
            reconciler.renderer_mut().paint()?;
        }
    }
    reconciler.renderer_mut().shutdown()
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
