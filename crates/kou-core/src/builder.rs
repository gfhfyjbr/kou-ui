//! Builder API for constructing host elements without a macro.
//!
//! This is the Phase-1 user surface; Phase 5 adds an `rsx!` macro that lowers
//! to these calls.
//!
//! `ElementBuilder<T>` is parametrised over a *tag-type* — a ZST that
//! identifies the underlying [`ElementTag`] at compile time and unlocks the
//! per-tag methods declared in `impl ElementBuilder<XxxElementType>` blocks
//! (e.g. `value()` only exists on `ElementBuilder<InputElementType>`). The
//! default parameter [`AnyElementType`] keeps the existing call sites
//! (`let b: ElementBuilder = …`) compiling.

use std::marker::PhantomData;
use std::rc::Rc;

use kou_events::{DomEvent, EventKind};
use kou_renderer::{AttrName, AttrValue, ElementTag, HostId, ListenerOptions, PropMode};
use kou_style::{AlignContent, AlignItems, BorderStyle, Color, Dimension, JustifyContent, Style};

use crate::element::{Element, EventCallback, EventHandler, HostElement, PortalTarget};
use crate::node_ref::NodeRef;

// ── User-agent default styles ─────────────────────────────────────────────
//
// Form controls (`button`, `input`, checkbox-flavoured `input`) ship with
// the bevelled Textual-inspired palette so a bare `button()` / `input()`
// reads as a real widget without the caller wiring colours by hand. The
// chained `.style(...)` call still wins — these are the *initial* values
// the builder seeds, not a merged cascade.
//
// Palette mirrors the smoke-test example so existing visuals don't drift:
// dark surface + lighter top edge / darker bottom edge for a faux 3-D
// "raised key" affordance.
const FORM_FIELD_BG: Color = Color::rgb(40, 40, 55);
const FORM_FIELD_BORDER: Color = Color::rgb(70, 75, 95);
const BUTTON_BG: Color = Color::rgb(60, 140, 80);
const BUTTON_BORDER_TOP: Color = Color::rgb(110, 200, 135);
const BUTTON_BORDER_BOTTOM: Color = Color::rgb(30, 80, 45);
const CHECKBOX_BG: Color = Color::rgb(60, 95, 145);
const CHECKBOX_BORDER_TOP: Color = Color::rgb(110, 150, 200);
const CHECKBOX_BORDER_BOTTOM: Color = Color::rgb(25, 55, 95);

/// User-agent default [`Style`] for a tag. Returns `Style::default()` for
/// tags without a built-in look — the caller's `.style(...)` chain takes
/// over from there.
fn default_style_for_tag(tag: ElementTag) -> Style {
    match tag {
        ElementTag::Button => default_button_style(),
        ElementTag::Input => default_input_style(),
        _ => Style::default(),
    }
}

/// Submit-button look from the form example: green fill with a bevelled
/// `Hkey` border (lighter top, darker bottom) plus centred contents.
fn default_button_style() -> Style {
    Style::flex_row()
        .background(BUTTON_BG)
        .color(Color::WHITE)
        .border_width(1)
        .border_style(BorderStyle::Hkey)
        .border_top_color(BUTTON_BORDER_TOP)
        .border_bottom_color(BUTTON_BORDER_BOTTOM)
        .justify_content(JustifyContent::Center)
        .align_items(AlignItems::Center)
}

/// Text-input look from the form example: vertical room for the framed
/// row, centred padding, `Tab`-style border around a muted fill.
fn default_input_style() -> Style {
    Style::flex_row()
        .min_height(Dimension::Length(3.0))
        .padding_x(2)
        .padding_y(2)
        .padding_bottom(3)
        .align_content(AlignContent::Center)
        .background(FORM_FIELD_BG)
        .color(Color::WHITE)
        .border_style(BorderStyle::Tab)
        .justify_content(JustifyContent::Center)
        .border_color(FORM_FIELD_BORDER)
}

/// Checkbox / radio swatch: blue fill, bevelled `Hkey` rim, glyph
/// centred. The minimum size keeps room for the 3-cell `[x]` / `( )`
/// glyph drawn by the renderer plus the half-block top/bottom border
/// rows — without it taffy would collapse the empty `<input>` to
/// zero and the glyph wouldn't show.
fn default_checkbox_style() -> Style {
    Style::flex_row()
        .min_width(Dimension::Length(5.0))
        .min_height(Dimension::Length(3.0))
        .background(CHECKBOX_BG)
        .color(Color::WHITE)
        .border_width(1)
        .border_style(BorderStyle::Hkey)
        .border_top_color(CHECKBOX_BORDER_TOP)
        .border_bottom_color(CHECKBOX_BORDER_BOTTOM)
        .justify_content(JustifyContent::Center)
        .align_items(AlignItems::Center)
}

// ── ZST tag-types ─────────────────────────────────────────────────────────

/// Marker trait implemented by every tag-type ZST.
///
/// Per-tag method sets are bolted onto `ElementBuilder<T>` via
/// `impl ElementBuilder<XxxElementType>` blocks; this trait only exists so
/// generic bounds like `T: ElementType` work.
pub trait ElementType: 'static {}

/// Fallback tag-type used when no specific one is known (e.g. `comment()`
/// or `custom()`'s builder). Bears no extra methods of its own.
#[derive(Debug, Default)]
pub struct AnyElementType;
impl ElementType for AnyElementType {}

macro_rules! define_element_types {
    ($($name:ident),* $(,)?) => {
        $(
            #[derive(Debug, Default)]
            pub struct $name;
            impl ElementType for $name {}
        )*
    };
}

define_element_types! {
    DivElementType, SpanElementType, ButtonElementType, InputElementType,
    AElementType, ImgElementType, FormElementType, LabelElementType,
    SelectElementType, OptionElementType, OptgroupElementType, TextareaElementType,
    FieldsetElementType, LegendElementType, DatalistElementType, OutputElementType,
    ProgressElementType, MeterElementType, DetailsElementType, SummaryElementType,
    DialogElementType, AudioElementType, VideoElementType, IframeElementType,
    TableElementType, TrElementType, TdElementType, ThElementType,
    TheadElementType, TbodyElementType, TfootElementType, CaptionElementType,
    ColgroupElementType, ColElementType,
    HtmlElementType, HeadElementType, BodyElementType,
    HeaderElementType, FooterElementType, NavElementType, MainElementType,
    SectionElementType, ArticleElementType, AsideElementType, AddressElementType,
    H1ElementType, H2ElementType, H3ElementType, H4ElementType, H5ElementType, H6ElementType,
    PElementType, PreElementType, BlockquoteElementType, HrElementType,
    OlElementType, UlElementType, LiElementType,
    DlElementType, DtElementType, DdElementType,
    FigureElementType, FigcaptionElementType,
    AbbrElementType, BElementType, BrElementType, CiteElementType, CodeElementType,
    EmElementType, IElementType, KbdElementType, MarkElementType, QElementType,
    SElementType, SampElementType, SmallElementType, StrongElementType,
    SubElementType, SupElementType, TimeElementType, UElementType, VarElementType,
    WbrElementType, InsElementType, DelElementType,
    PictureElementType, SourceElementType, TrackElementType, MapElementType, AreaElementType,
    CanvasElementType, EmbedElementType, ObjectElementType, SvgElementType,
    SlotElementType, TemplateElementType, ScriptElementType, StyleElementType, LinkElementType,
    MetaElementType, NoScriptElementType, TitleElementType, BaseElementType,
    FragmentElementType, CommentElementType, PortalElementType, CustomElementType,
}

// ── ElementBuilder ────────────────────────────────────────────────────────

/// Chainable builder for a host element.
pub struct ElementBuilder<T: ElementType = AnyElementType> {
    inner: HostElement,
    _marker: PhantomData<fn() -> T>,
}

impl<T: ElementType> std::fmt::Debug for ElementBuilder<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElementBuilder")
            .field("inner", &self.inner)
            .finish()
    }
}

impl<T: ElementType> ElementBuilder<T> {
    /// Construct a builder for `tag`. The runtime tag is decoupled from
    /// the type parameter — `define_tag_helpers!` keeps them paired.
    ///
    /// Form controls (`button`, `input`) start out with a user-agent
    /// default look (see [`default_style_for_tag`]). The chained
    /// `.style(...)` call still replaces the whole [`Style`], so callers
    /// keep full control — the default only kicks in when nothing else
    /// touches `.style`.
    pub fn new(tag: ElementTag) -> Self {
        Self {
            inner: HostElement {
                tag,
                namespace: None,
                style: default_style_for_tag(tag),
                attrs: Vec::new(),
                listeners: Vec::new(),
                children: Vec::new(),
                key: None,
                node_ref: None,
                inner_html: None,
                style_overrides: Vec::new(),
            },
            _marker: PhantomData,
        }
    }

    pub fn style(mut self, style: Style) -> Self {
        self.inner.style = style;
        self
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.inner.key = Some(key.into());
        self
    }

    /// Override the element's XML namespace (rarely needed — SVG/MathML
    /// are inferred from the tag).
    pub fn namespace(mut self, ns: &'static str) -> Self {
        self.inner.namespace = Some(ns);
        self
    }

    /// Push a `(name, value)` attribute pair using the attribute's
    /// default [`PropMode`] (see [`AttrName::prop_mode`]).
    pub fn attr(mut self, name: AttrName, value: impl Into<AttrValue>) -> Self {
        let mode = name.prop_mode();
        self.inner.attrs.push((name, value.into(), mode));
        self
    }

    /// Push an attribute with an explicit [`PropMode`] — used by controlled
    /// inputs to force the volatile property assignment.
    pub fn attr_with_mode(
        mut self,
        name: AttrName,
        value: impl Into<AttrValue>,
        mode: PropMode,
    ) -> Self {
        self.inner.attrs.push((name, value.into(), mode));
        self
    }

    /// `data-<name>="<value>"`.
    pub fn data(self, name: &'static str, value: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Data(name), value)
    }

    /// `aria-<name>="<value>"` for ARIA attributes not covered by the
    /// typed shortcuts in [`crate::aria::AriaAttributes`].
    pub fn aria(self, name: &'static str, value: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Aria(name), value)
    }

    /// Arbitrary attribute name — escape hatch for everything outside the
    /// typed [`AttrName`] registry (web components, vendor prefixes, …).
    pub fn attr_raw(self, name: &'static str, value: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Custom(name), value)
    }

    /// Push the attribute through `element.name = value` instead of
    /// `setAttribute`. Useful for non-stringy host values.
    pub fn prop(self, name: AttrName, value: impl Into<AttrValue>) -> Self {
        self.attr_with_mode(name, value, PropMode::Property)
    }

    /// Custom-named property assignment — see [`ElementBuilder::prop`].
    pub fn prop_raw(self, name: &'static str, value: impl Into<AttrValue>) -> Self {
        self.attr_with_mode(AttrName::Custom(name), value, PropMode::Property)
    }

    /// Append a single CSS property override on top of the typed
    /// [`Style`] block. Emitted as `Mutation::SetStyleProperty` after
    /// the main style commit.
    pub fn style_prop(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.inner.style_overrides.push((name, value.into()));
        self
    }

    /// CSS custom property — `style_var("foo", "1rem")` writes
    /// `--foo: 1rem`. Wraps [`ElementBuilder::style_prop`].
    pub fn style_var(self, name: &'static str, value: impl Into<String>) -> Self {
        // CSS variable names are usually static strings in user code; the
        // `--name` form is interned so we leak exactly once per unique name
        // (not per call — components re-render every frame) while the
        // property name stays `&'static str` for the
        // [`Mutation::SetStyleProperty`] payload.
        thread_local! {
            static VAR_NAMES: std::cell::RefCell<rustc_hash::FxHashMap<&'static str, &'static str>> =
                std::cell::RefCell::new(rustc_hash::FxHashMap::default());
        }
        let interned = VAR_NAMES.with(|names| {
            *names
                .borrow_mut()
                .entry(name)
                .or_insert_with(|| Box::leak(format!("--{name}").into_boxed_str()))
        });
        self.style_prop(interned, value)
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.inner.children.push(child.into_element());
        self
    }

    pub fn children<I, E>(mut self, iter: I) -> Self
    where
        I: IntoIterator<Item = E>,
        E: IntoElement,
    {
        self.inner
            .children
            .extend(iter.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn on(mut self, kind: EventKind, callback: EventCallback) -> Self {
        self.inner.listeners.push(EventHandler {
            kind,
            callback,
            options: ListenerOptions::default(),
        });
        self
    }

    pub fn on_with<F>(mut self, kind: EventKind, options: ListenerOptions, cb: F) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        self.inner.listeners.push(EventHandler {
            kind,
            callback: Rc::new(cb),
            options,
        });
        self
    }

    pub fn on_passive<F>(self, kind: EventKind, cb: F) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        let options = ListenerOptions {
            passive: true,
            ..Default::default()
        };
        self.on_with(kind, options, cb)
    }

    pub fn on_capture<F>(self, kind: EventKind, cb: F) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        let options = ListenerOptions {
            capture: true,
            ..Default::default()
        };
        self.on_with(kind, options, cb)
    }

    pub fn on_once<F>(self, kind: EventKind, cb: F) -> Self
    where
        F: Fn(&DomEvent<HostId>) + 'static,
    {
        let options = ListenerOptions {
            once: true,
            ..Default::default()
        };
        self.on_with(kind, options, cb)
    }

    /// Mark `inner_html` for the host. Bypasses children — the renderer
    /// owns the subtree from that point on. Use with care.
    pub fn dangerously_set_inner_html(mut self, html: impl Into<String>) -> Self {
        self.inner.inner_html = Some(html.into());
        self
    }

    /// Bind a [`NodeRef`] to this element — see the type's docs.
    pub fn node_ref(mut self, r: NodeRef) -> Self {
        self.inner.node_ref = Some(r);
        self
    }

    pub fn build(self) -> Element {
        Element::Host(Box::new(self.inner))
    }
}

// ── Global attribute shortcuts ────────────────────────────────────────────

impl<T: ElementType> ElementBuilder<T> {
    pub fn id(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Id, v.into())
    }
    pub fn class(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Class, v.into())
    }
    pub fn class_if(self, name: impl Into<String>, condition: bool) -> Self {
        if condition { self.class(name) } else { self }
    }
    pub fn classes<I, S>(self, iter: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let joined = iter
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .join(" ");
        self.attr(AttrName::Class, joined)
    }
    pub fn title(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Title, v.into())
    }
    pub fn lang(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Lang, v.into())
    }
    pub fn dir(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Dir, v.into())
    }
    pub fn tab_index(self, v: i32) -> Self {
        self.attr(AttrName::TabIndex, v)
    }
    pub fn hidden(self) -> Self {
        self.attr(AttrName::Hidden, true)
    }
    pub fn hidden_if(self, v: bool) -> Self {
        self.attr(AttrName::Hidden, v)
    }
    pub fn inert(self) -> Self {
        self.attr(AttrName::Inert, true)
    }
    pub fn inert_if(self, v: bool) -> Self {
        self.attr(AttrName::Inert, v)
    }
    pub fn draggable(self, v: bool) -> Self {
        self.attr(AttrName::Draggable, v)
    }
    pub fn spellcheck(self, v: bool) -> Self {
        self.attr(AttrName::SpellCheck, v)
    }
    pub fn contenteditable(self, v: bool) -> Self {
        self.attr(AttrName::ContentEditable, v)
    }
}

// ── Event shortcuts ───────────────────────────────────────────────────────

macro_rules! define_event_shortcuts {
    ($($fn_name:ident => $kind:ident),* $(,)?) => {
        impl<T: ElementType> ElementBuilder<T> {
            $(
                pub fn $fn_name<F>(self, cb: F) -> Self
                where F: Fn(&DomEvent<HostId>) + 'static
                {
                    self.on(EventKind::$kind, Rc::new(cb))
                }
            )*
        }
    };
}

define_event_shortcuts! {
    on_click => Click,
    on_dbl_click => DblClick,
    on_aux_click => AuxClick,
    on_context_menu => ContextMenu,

    on_mouse_down => MouseDown,
    on_mouse_up => MouseUp,
    on_mouse_move => MouseMove,
    on_mouse_enter => MouseEnter,
    on_mouse_leave => MouseLeave,
    on_mouse_over => MouseOver,
    on_mouse_out => MouseOut,

    on_pointer_down => PointerDown,
    on_pointer_up => PointerUp,
    on_pointer_move => PointerMove,
    on_pointer_enter => PointerEnter,
    on_pointer_leave => PointerLeave,
    on_pointer_over => PointerOver,
    on_pointer_out => PointerOut,
    on_pointer_cancel => PointerCancel,

    on_wheel => Wheel,
    on_touch_start => TouchStart,
    on_touch_move => TouchMove,
    on_touch_end => TouchEnd,
    on_touch_cancel => TouchCancel,

    on_key_down => KeyDown,
    on_key_up => KeyUp,

    on_input => Input,
    on_before_input => BeforeInput,
    on_change => Change,

    on_submit => Submit,
    on_reset => Reset,
    on_invalid => Invalid,

    on_focus => Focus,
    on_blur => Blur,
    on_focus_in => FocusIn,
    on_focus_out => FocusOut,

    on_composition_start => CompositionStart,
    on_composition_update => CompositionUpdate,
    on_composition_end => CompositionEnd,

    on_copy => Copy,
    on_cut => Cut,
    on_paste => Paste,

    on_drag_start => DragStart,
    on_drag => Drag,
    on_drag_end => DragEnd,
    on_drag_enter => DragEnter,
    on_drag_over => DragOver,
    on_drag_leave => DragLeave,
    on_drop => Drop,

    on_animation_start => AnimationStart,
    on_animation_end => AnimationEnd,
    on_animation_iteration => AnimationIteration,

    on_transition_start => TransitionStart,
    on_transition_end => TransitionEnd,
    on_transition_run => TransitionRun,

    on_toggle => Toggle,
    on_before_toggle => BeforeToggle,

    on_load => Load,
    on_error => Error,
    on_select => Select,

    on_scroll => Scroll,

    on_mounted => Mounted,
    on_unmounted => Unmounted,
}

// ── IntoElement ───────────────────────────────────────────────────────────

/// Anything convertible to an [`Element`] (so `child("text")` works).
pub trait IntoElement {
    fn into_element(self) -> Element;
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl<T: ElementType> IntoElement for ElementBuilder<T> {
    fn into_element(self) -> Element {
        self.build()
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        Element::Text(self.to_owned())
    }
}

impl IntoElement for String {
    fn into_element(self) -> Element {
        Element::Text(self)
    }
}

/// Render `Some(x)` as `x`, and `None` as nothing (an empty fragment).
///
/// Lets you write `.child(maybe_label())` where `maybe_label() -> Option<…>`
/// without sprinkling `if let Some(_)` at every call site.
impl<T: IntoElement> IntoElement for Option<T> {
    fn into_element(self) -> Element {
        match self {
            Some(inner) => inner.into_element(),
            None => Element::Fragment(Vec::new()),
        }
    }
}

/// `()` renders to nothing — convenient when a closure or branch needs to
/// say "no element here" and the compiler infers a unit type.
impl IntoElement for () {
    fn into_element(self) -> Element {
        Element::Fragment(Vec::new())
    }
}

// ── Tag helpers ───────────────────────────────────────────────────────────

macro_rules! define_tag_helpers {
    ($($fn_name:ident => $tag:ident => $ty:ident),* $(,)?) => {
        $(
            pub fn $fn_name() -> ElementBuilder<$ty> {
                ElementBuilder::new(ElementTag::$tag)
            }
        )*
    };
}

define_tag_helpers! {
    // Sectioning / layout
    div => Div => DivElementType,
    span => Span => SpanElementType,
    header => Header => HeaderElementType,
    footer => Footer => FooterElementType,
    nav => Nav => NavElementType,
    main_ => Main => MainElementType,
    section => Section => SectionElementType,
    article => Article => ArticleElementType,
    aside => Aside => AsideElementType,
    address => Address => AddressElementType,

    // Document root
    html => Html => HtmlElementType,
    head => Head => HeadElementType,
    body => Body => BodyElementType,

    // Headings
    h1 => H1 => H1ElementType,
    h2 => H2 => H2ElementType,
    h3 => H3 => H3ElementType,
    h4 => H4 => H4ElementType,
    h5 => H5 => H5ElementType,
    h6 => H6 => H6ElementType,

    // Block text
    p => P => PElementType,
    pre => Pre => PreElementType,
    blockquote => Blockquote => BlockquoteElementType,
    hr => Hr => HrElementType,

    // Lists
    ol => Ol => OlElementType,
    ul => Ul => UlElementType,
    li => Li => LiElementType,
    dl => Dl => DlElementType,
    dt => Dt => DtElementType,
    dd => Dd => DdElementType,

    // Figures
    figure => Figure => FigureElementType,
    figcaption => FigCaption => FigcaptionElementType,

    // Inline phrasing
    a => A => AElementType,
    abbr => Abbr => AbbrElementType,
    b => B => BElementType,
    br => Br => BrElementType,
    cite => Cite => CiteElementType,
    code => Code => CodeElementType,
    em => Em => EmElementType,
    i => I => IElementType,
    kbd => Kbd => KbdElementType,
    mark => Mark => MarkElementType,
    q => Q => QElementType,
    s => S => SElementType,
    samp => Samp => SampElementType,
    small => Small => SmallElementType,
    strong => Strong => StrongElementType,
    sub => Sub => SubElementType,
    sup => Sup => SupElementType,
    time => Time => TimeElementType,
    u => U => UElementType,
    var_ => Var => VarElementType,
    wbr => Wbr => WbrElementType,
    ins => Ins => InsElementType,
    del => Del => DelElementType,

    // Forms / interactive
    button => Button => ButtonElementType,
    input => Input => InputElementType,
    form => Form => FormElementType,
    label => Label => LabelElementType,
    select => Select => SelectElementType,
    option => Option => OptionElementType,
    optgroup => OptGroup => OptgroupElementType,
    textarea => TextArea => TextareaElementType,
    fieldset => FieldSet => FieldsetElementType,
    legend => Legend => LegendElementType,
    datalist => DataList => DatalistElementType,
    output => Output => OutputElementType,
    progress => Progress => ProgressElementType,
    meter => Meter => MeterElementType,

    // Interactive
    details => Details => DetailsElementType,
    summary => Summary => SummaryElementType,
    dialog => Dialog => DialogElementType,

    // Media / embedded
    img => Img => ImgElementType,
    picture => Picture => PictureElementType,
    source => Source => SourceElementType,
    audio => Audio => AudioElementType,
    video => Video => VideoElementType,
    track => Track => TrackElementType,
    map_ => Map => MapElementType,
    area => Area => AreaElementType,
    canvas => Canvas => CanvasElementType,
    iframe => Iframe => IframeElementType,
    embed => Embed => EmbedElementType,
    object_ => Object => ObjectElementType,
    svg => Svg => SvgElementType,

    // Tables
    table => Table => TableElementType,
    tr => Tr => TrElementType,
    td => Td => TdElementType,
    th => Th => ThElementType,
    thead => THead => TheadElementType,
    tbody => TBody => TbodyElementType,
    tfoot => TFoot => TfootElementType,
    caption => Caption => CaptionElementType,
    colgroup => ColGroup => ColgroupElementType,
    col => Col => ColElementType,

    // Web components / metadata
    slot => Slot => SlotElementType,
    template => Template => TemplateElementType,
    script => Script => ScriptElementType,
    style_ => Style => StyleElementType,
    link => Link => LinkElementType,
    meta => Meta => MetaElementType,
    noscript => NoScript => NoScriptElementType,
    title => Title => TitleElementType,
    base => Base => BaseElementType,
}

// ── Framework-level builders ──────────────────────────────────────────────

pub fn text(s: impl Into<String>) -> Element {
    Element::Text(s.into())
}

pub fn fragment(children: impl IntoIterator<Item = impl IntoElement>) -> Element {
    Element::Fragment(
        children
            .into_iter()
            .map(IntoElement::into_element)
            .collect(),
    )
}

pub fn comment(s: impl Into<String>) -> Element {
    Element::Comment(s.into())
}

pub fn portal(
    target: PortalTarget,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> Element {
    Element::Portal {
        target,
        children: children
            .into_iter()
            .map(IntoElement::into_element)
            .collect(),
    }
}

pub fn custom(tag_name: &'static str) -> ElementBuilder<CustomElementType> {
    ElementBuilder::new(ElementTag::Custom(tag_name))
}

// ── Per-tag method blocks ─────────────────────────────────────────────────

impl ElementBuilder<InputElementType> {
    // Common attrs (kept inline so `.placeholder()` etc work on inputs
    // without further imports).
    //
    // `AttrName::Type` (not `attr_raw("type", …)`) is critical — the
    // TUI renderer reads the type discriminator off the typed slot to
    // pick the right `draw_input_decor` branch (checkbox / radio /
    // text). Routing through the untyped `Custom("type")` slot would
    // silently fall through to the text-input path.
    pub fn input_type(self, t: impl Into<String>) -> Self {
        self.attr(AttrName::Type, AttrValue::from(t.into()))
    }
    pub fn text(self) -> Self {
        self.input_type("text")
    }
    pub fn password(self) -> Self {
        self.input_type("password")
    }
    pub fn email(self) -> Self {
        self.input_type("email")
    }
    pub fn number(self) -> Self {
        self.input_type("number")
    }
    pub fn tel(self) -> Self {
        self.input_type("tel")
    }
    pub fn url(self) -> Self {
        self.input_type("url")
    }
    pub fn search(self) -> Self {
        self.input_type("search")
    }
    pub fn date(self) -> Self {
        self.input_type("date")
    }
    pub fn time(self) -> Self {
        self.input_type("time")
    }
    pub fn datetime_local(self) -> Self {
        self.input_type("datetime-local")
    }
    pub fn month(self) -> Self {
        self.input_type("month")
    }
    pub fn week(self) -> Self {
        self.input_type("week")
    }
    pub fn color(self) -> Self {
        self.input_type("color")
    }
    pub fn file(self) -> Self {
        self.input_type("file")
    }
    pub fn range(self) -> Self {
        self.input_type("range")
    }
    /// Switch the input to `type="checkbox"` and seed it with the
    /// user-agent checkbox look. Chain `.style(...)` afterwards to
    /// override.
    pub fn checkbox(mut self) -> Self {
        self.inner.style = default_checkbox_style();
        self.input_type("checkbox")
    }
    /// Switch the input to `type="radio"` and reuse the checkbox swatch
    /// look — both controls share the same bevelled rim in the TUI.
    pub fn radio(mut self) -> Self {
        self.inner.style = default_checkbox_style();
        self.input_type("radio")
    }
    pub fn hidden_input(self) -> Self {
        self.input_type("hidden")
    }
    pub fn submit_input(self) -> Self {
        self.input_type("submit")
    }
    pub fn reset_input(self) -> Self {
        self.input_type("reset")
    }
    pub fn button_input(self) -> Self {
        self.input_type("button")
    }
    pub fn image_input(self) -> Self {
        self.input_type("image")
    }

    /// Controlled value — re-applied every render so user typing can't
    /// drift from the model.
    pub fn value(self, v: impl Into<AttrValue>) -> Self {
        self.attr_with_mode(AttrName::Value, v, PropMode::PropertyVolatile)
    }
    pub fn checked(self, v: bool) -> Self {
        self.attr_with_mode(AttrName::Checked, v, PropMode::PropertyVolatile)
    }
    pub fn indeterminate(self, v: bool) -> Self {
        self.attr_with_mode(AttrName::Indeterminate, v, PropMode::Property)
    }

    /// Uncontrolled initial value — only written once on mount.
    pub fn default_value(self, v: impl Into<String>) -> Self {
        self.attr_with_mode(AttrName::DefaultValue, v.into(), PropMode::Attribute)
    }
    pub fn default_checked(self, v: bool) -> Self {
        self.attr_with_mode(AttrName::DefaultChecked, v, PropMode::Attribute)
    }

    pub fn placeholder(self, p: impl Into<String>) -> Self {
        self.attr(AttrName::Placeholder, p.into())
    }
    pub fn disabled(self, v: bool) -> Self {
        self.attr(AttrName::Disabled, v)
    }
    pub fn required(self, v: bool) -> Self {
        self.attr(AttrName::Required, v)
    }
    pub fn readonly(self, v: bool) -> Self {
        self.attr(AttrName::ReadOnly, v)
    }
    pub fn name(self, n: impl Into<String>) -> Self {
        self.attr(AttrName::Name, n.into())
    }
    pub fn min(self, v: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Min, v)
    }
    pub fn max(self, v: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Max, v)
    }
    pub fn step(self, v: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Step, v)
    }
    pub fn pattern(self, p: impl Into<String>) -> Self {
        self.attr(AttrName::Pattern, p.into())
    }
    pub fn min_length(self, n: u32) -> Self {
        self.attr(AttrName::MinLength, n)
    }
    pub fn max_length(self, n: u32) -> Self {
        self.attr(AttrName::MaxLength, n)
    }
    pub fn size(self, n: u32) -> Self {
        self.attr(AttrName::Size, n)
    }
    pub fn autofocus(self, v: bool) -> Self {
        self.attr(AttrName::AutoFocus, v)
    }
    pub fn multiple(self, v: bool) -> Self {
        self.attr(AttrName::Multiple, v)
    }
    pub fn accept(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Accept, v.into())
    }
    pub fn list(self, datalist_id: impl Into<String>) -> Self {
        self.attr(AttrName::List, datalist_id.into())
    }
}

impl ElementBuilder<AElementType> {
    pub fn href(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Href, v.into())
    }
    pub fn target(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Target, v.into())
    }
    pub fn rel(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Rel, v.into())
    }
    pub fn download(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Download, v.into())
    }
    pub fn hreflang(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::HrefLang, v.into())
    }
    pub fn referrer_policy(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::ReferrerPolicy, v.into())
    }
}

impl ElementBuilder<ImgElementType> {
    pub fn src(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Src, v.into())
    }
    pub fn alt(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Alt, v.into())
    }
    pub fn srcset(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::SrcSet, v.into())
    }
    pub fn sizes(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Sizes, v.into())
    }
    pub fn width(self, v: u32) -> Self {
        self.attr(AttrName::Width, v)
    }
    pub fn height(self, v: u32) -> Self {
        self.attr(AttrName::Height, v)
    }
    pub fn loading(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Loading, v.into())
    }
    pub fn decoding(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Decoding, v.into())
    }
    pub fn cross_origin(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::CrossOrigin, v.into())
    }
}

impl ElementBuilder<FormElementType> {
    pub fn action(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Action, v.into())
    }
    pub fn method(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Method, v.into())
    }
    pub fn enctype(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::EncType, v.into())
    }
    pub fn target(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Target, v.into())
    }
    pub fn novalidate(self, v: bool) -> Self {
        self.attr(AttrName::NoValidate, v)
    }
    pub fn autocomplete(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AutoComplete, v.into())
    }
    pub fn accept_charset(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AcceptCharset, v.into())
    }
    pub fn name(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Name, v.into())
    }
}

impl ElementBuilder<ButtonElementType> {
    pub fn button_type(self, t: impl Into<String>) -> Self {
        self.attr_raw("type", AttrValue::from(t.into()))
    }
    pub fn submit(self) -> Self {
        self.button_type("submit")
    }
    pub fn reset(self) -> Self {
        self.button_type("reset")
    }
    pub fn disabled(self, v: bool) -> Self {
        self.attr(AttrName::Disabled, v)
    }
    pub fn name(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Name, v.into())
    }
    pub fn value(self, v: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Value, v)
    }
    pub fn form(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Form, v.into())
    }
    pub fn form_action(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::FormAction, v.into())
    }
    pub fn autofocus(self, v: bool) -> Self {
        self.attr(AttrName::AutoFocus, v)
    }
}

impl ElementBuilder<SelectElementType> {
    pub fn value(self, v: impl Into<AttrValue>) -> Self {
        self.attr_with_mode(AttrName::Value, v, PropMode::PropertyVolatile)
    }
    pub fn multiple(self, v: bool) -> Self {
        self.attr(AttrName::Multiple, v)
    }
    pub fn size(self, n: u32) -> Self {
        self.attr(AttrName::Size, n)
    }
    pub fn disabled(self, v: bool) -> Self {
        self.attr(AttrName::Disabled, v)
    }
    pub fn required(self, v: bool) -> Self {
        self.attr(AttrName::Required, v)
    }
    pub fn autofocus(self, v: bool) -> Self {
        self.attr(AttrName::AutoFocus, v)
    }
    pub fn name(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Name, v.into())
    }
}

impl ElementBuilder<OptionElementType> {
    pub fn value(self, v: impl Into<AttrValue>) -> Self {
        self.attr(AttrName::Value, v)
    }
    pub fn selected(self, v: bool) -> Self {
        self.attr_with_mode(AttrName::Selected, v, PropMode::PropertyVolatile)
    }
    pub fn disabled(self, v: bool) -> Self {
        self.attr(AttrName::Disabled, v)
    }
    pub fn label(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Label, v.into())
    }
}

impl ElementBuilder<TextareaElementType> {
    pub fn value(self, v: impl Into<AttrValue>) -> Self {
        self.attr_with_mode(AttrName::Value, v, PropMode::PropertyVolatile)
    }
    pub fn rows(self, n: u32) -> Self {
        self.attr(AttrName::Rows, n)
    }
    pub fn cols(self, n: u32) -> Self {
        self.attr(AttrName::Cols, n)
    }
    pub fn placeholder(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Placeholder, v.into())
    }
    pub fn wrap(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Wrap, v.into())
    }
    pub fn max_length(self, n: u32) -> Self {
        self.attr(AttrName::MaxLength, n)
    }
    pub fn min_length(self, n: u32) -> Self {
        self.attr(AttrName::MinLength, n)
    }
    pub fn disabled(self, v: bool) -> Self {
        self.attr(AttrName::Disabled, v)
    }
    pub fn readonly(self, v: bool) -> Self {
        self.attr(AttrName::ReadOnly, v)
    }
    pub fn required(self, v: bool) -> Self {
        self.attr(AttrName::Required, v)
    }
    pub fn name(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Name, v.into())
    }
}

impl ElementBuilder<LabelElementType> {
    /// `for="<id>"` — the `_` suffix avoids the `for` keyword.
    pub fn for_(self, id: impl Into<String>) -> Self {
        self.attr(AttrName::For, id.into())
    }
}

impl ElementBuilder<DialogElementType> {
    pub fn open(self, v: bool) -> Self {
        self.attr(AttrName::Open, v)
    }
}

impl ElementBuilder<DetailsElementType> {
    pub fn open(self, v: bool) -> Self {
        self.attr(AttrName::Open, v)
    }
}

impl ElementBuilder<AudioElementType> {
    pub fn src(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Src, v.into())
    }
    pub fn controls(self, v: bool) -> Self {
        self.attr(AttrName::Controls, v)
    }
    pub fn autoplay(self, v: bool) -> Self {
        self.attr(AttrName::AutoPlay, v)
    }
    /// `loop` is a keyword — methods get the `_` suffix.
    pub fn loop_(self, v: bool) -> Self {
        self.attr(AttrName::Loop, v)
    }
    pub fn muted(self, v: bool) -> Self {
        self.attr(AttrName::Muted, v)
    }
    pub fn preload(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Preload, v.into())
    }
    pub fn cross_origin(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::CrossOrigin, v.into())
    }
}

impl ElementBuilder<VideoElementType> {
    pub fn src(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Src, v.into())
    }
    pub fn controls(self, v: bool) -> Self {
        self.attr(AttrName::Controls, v)
    }
    pub fn autoplay(self, v: bool) -> Self {
        self.attr(AttrName::AutoPlay, v)
    }
    pub fn loop_(self, v: bool) -> Self {
        self.attr(AttrName::Loop, v)
    }
    pub fn muted(self, v: bool) -> Self {
        self.attr(AttrName::Muted, v)
    }
    pub fn preload(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Preload, v.into())
    }
    pub fn cross_origin(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::CrossOrigin, v.into())
    }
    pub fn poster(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Poster, v.into())
    }
    pub fn width(self, v: u32) -> Self {
        self.attr(AttrName::Width, v)
    }
    pub fn height(self, v: u32) -> Self {
        self.attr(AttrName::Height, v)
    }
    pub fn plays_inline(self, v: bool) -> Self {
        self.attr(AttrName::PlaysInline, v)
    }
}

impl ElementBuilder<IframeElementType> {
    pub fn src(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Src, v.into())
    }
    pub fn srcdoc(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::SrcDoc, v.into())
    }
    pub fn sandbox(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Sandbox, v.into())
    }
    pub fn allow(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Allow, v.into())
    }
    pub fn allow_fullscreen(self, v: bool) -> Self {
        self.attr(AttrName::AllowFullscreen, v)
    }
    pub fn loading(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Loading, v.into())
    }
    pub fn referrer_policy(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::ReferrerPolicy, v.into())
    }
    pub fn width(self, v: u32) -> Self {
        self.attr(AttrName::Width, v)
    }
    pub fn height(self, v: u32) -> Self {
        self.attr(AttrName::Height, v)
    }
}

impl ElementBuilder<TdElementType> {
    pub fn colspan(self, n: u32) -> Self {
        self.attr(AttrName::ColSpan, n)
    }
    pub fn rowspan(self, n: u32) -> Self {
        self.attr(AttrName::RowSpan, n)
    }
    pub fn headers(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Headers, v.into())
    }
}

impl ElementBuilder<ThElementType> {
    pub fn colspan(self, n: u32) -> Self {
        self.attr(AttrName::ColSpan, n)
    }
    pub fn rowspan(self, n: u32) -> Self {
        self.attr(AttrName::RowSpan, n)
    }
    pub fn headers(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Headers, v.into())
    }
    pub fn scope(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::Scope, v.into())
    }
    pub fn abbr(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AbbrAttr, v.into())
    }
}

impl ElementBuilder<OlElementType> {
    pub fn reversed(self, v: bool) -> Self {
        self.attr(AttrName::Reversed, v)
    }
    pub fn start(self, n: i32) -> Self {
        self.attr(AttrName::Start, n)
    }
    /// `type` is a keyword.
    pub fn ol_type(self, v: impl Into<String>) -> Self {
        self.attr_raw("type", AttrValue::from(v.into()))
    }
}

impl ElementBuilder<ProgressElementType> {
    pub fn value(self, v: f64) -> Self {
        self.attr(AttrName::Value, v)
    }
    pub fn max(self, v: f64) -> Self {
        self.attr(AttrName::Max, v)
    }
}

impl ElementBuilder<MeterElementType> {
    pub fn value(self, v: f64) -> Self {
        self.attr(AttrName::Value, v)
    }
    pub fn min(self, v: f64) -> Self {
        self.attr(AttrName::Min, v)
    }
    pub fn max(self, v: f64) -> Self {
        self.attr(AttrName::Max, v)
    }
    pub fn low(self, v: f64) -> Self {
        self.attr_raw("low", v)
    }
    pub fn high(self, v: f64) -> Self {
        self.attr_raw("high", v)
    }
    pub fn optimum(self, v: f64) -> Self {
        self.attr_raw("optimum", v)
    }
}
