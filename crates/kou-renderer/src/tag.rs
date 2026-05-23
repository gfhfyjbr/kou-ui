//! HTML/SVG/MathML element tag registry.
//!
//! [`ElementTag`] is the runtime marker the reconciler hands to a renderer
//! when it builds a host node. Each variant carries enough static metadata
//! (tag name, namespace, void-ness, content category) for the renderer to
//! decide between `createElement` / `createElementNS` and to know whether
//! children are even legal.

use crate::svg::{MATHML_NS, SVG_NS};

/// Broad WHATWG content category of an element.
///
/// The reconciler uses this in a future pass to validate "phrasing content
/// inside `<p>`" style invariants; renderers can ignore it today.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum ContentCategory {
    Metadata,
    Flow,
    Sectioning,
    Heading,
    Phrasing,
    Embedded,
    Interactive,
    FormAssociated,
    Other,
}

/// Tag of a host element — the platform decides how to materialize it.
///
/// The list mirrors the HTML5 element index plus the core SVG subset.
/// Obsolete tags (`<acronym>`, `<applet>`, `<center>`, `<font>`, …) are
/// deliberately omitted. Custom elements and unknown tags go through
/// [`ElementTag::Custom`].
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum ElementTag {
    // ── Document root + metadata ───────────────────────────────────────
    Html,
    Head,
    Title,
    Base,
    Link,
    Meta,
    Style,
    Script,
    NoScript,
    Template,

    // ── Sectioning ─────────────────────────────────────────────────────
    Body,
    Header,
    Footer,
    Nav,
    Main,
    Section,
    Article,
    Aside,
    Address,
    Search,
    HGroup,

    // ── Headings ───────────────────────────────────────────────────────
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,

    // ── Grouping / block text ──────────────────────────────────────────
    Div,
    P,
    Blockquote,
    Pre,
    Hr,
    Ol,
    Ul,
    Li,
    Menu,
    Dl,
    Dt,
    Dd,
    Figure,
    FigCaption,

    // ── Inline phrasing ────────────────────────────────────────────────
    Span,
    A,
    Abbr,
    B,
    Bdi,
    Bdo,
    Br,
    Cite,
    Code,
    Data,
    Dfn,
    Em,
    I,
    Kbd,
    Mark,
    Q,
    Ruby,
    Rt,
    Rp,
    S,
    Samp,
    Small,
    Strong,
    Sub,
    Sup,
    Time,
    U,
    Var,
    Wbr,

    // ── Edit semantic ──────────────────────────────────────────────────
    Ins,
    Del,

    // ── Media / embedded ───────────────────────────────────────────────
    Img,
    Picture,
    Source,
    Audio,
    Video,
    Track,
    Map,
    Area,
    Canvas,
    Iframe,
    Embed,
    Object,
    Svg,
    Math,

    // ── Tables ─────────────────────────────────────────────────────────
    Table,
    Caption,
    ColGroup,
    Col,
    THead,
    TBody,
    TFoot,
    Tr,
    Td,
    Th,

    // ── Forms ──────────────────────────────────────────────────────────
    Form,
    Label,
    Input,
    Button,
    Select,
    OptGroup,
    Option,
    TextArea,
    FieldSet,
    Legend,
    DataList,
    Output,
    Progress,
    Meter,

    // ── Interactive ────────────────────────────────────────────────────
    Details,
    Summary,
    Dialog,

    // ── Web components ─────────────────────────────────────────────────
    Slot,

    // ── Pseudo-nodes (used by the core, never serialised) ──────────────
    Text,
    Fragment,
    Comment,
    Placeholder,

    // ── SVG subset (full registry lives in `kou_ui::svg`) ──────────────
    SvgG,
    SvgPath,
    SvgCircle,
    SvgRect,
    SvgLine,
    SvgPolyline,
    SvgPolygon,
    SvgEllipse,
    SvgText,
    SvgDefs,
    SvgClipPath,
    SvgMask,
    SvgFilter,
    SvgLinearGradient,
    SvgRadialGradient,
    SvgStop,
    SvgUse,
    SvgImage,
    SvgSymbol,
    SvgPattern,
    SvgMarker,
    SvgForeignObject,

    // ── Escape hatch ───────────────────────────────────────────────────
    /// Custom / unknown tag — used for web-components (`my-widget`) and
    /// anything not covered by the registry above.
    Custom(&'static str),
}

impl ElementTag {
    /// Lower-case HTML tag name (or camelCase SVG name).
    pub const fn tag_name(self) -> &'static str {
        match self {
            // metadata
            ElementTag::Html => "html",
            ElementTag::Head => "head",
            ElementTag::Title => "title",
            ElementTag::Base => "base",
            ElementTag::Link => "link",
            ElementTag::Meta => "meta",
            ElementTag::Style => "style",
            ElementTag::Script => "script",
            ElementTag::NoScript => "noscript",
            ElementTag::Template => "template",

            // sectioning
            ElementTag::Body => "body",
            ElementTag::Header => "header",
            ElementTag::Footer => "footer",
            ElementTag::Nav => "nav",
            ElementTag::Main => "main",
            ElementTag::Section => "section",
            ElementTag::Article => "article",
            ElementTag::Aside => "aside",
            ElementTag::Address => "address",
            ElementTag::Search => "search",
            ElementTag::HGroup => "hgroup",

            // headings
            ElementTag::H1 => "h1",
            ElementTag::H2 => "h2",
            ElementTag::H3 => "h3",
            ElementTag::H4 => "h4",
            ElementTag::H5 => "h5",
            ElementTag::H6 => "h6",

            // grouping
            ElementTag::Div => "div",
            ElementTag::P => "p",
            ElementTag::Blockquote => "blockquote",
            ElementTag::Pre => "pre",
            ElementTag::Hr => "hr",
            ElementTag::Ol => "ol",
            ElementTag::Ul => "ul",
            ElementTag::Li => "li",
            ElementTag::Menu => "menu",
            ElementTag::Dl => "dl",
            ElementTag::Dt => "dt",
            ElementTag::Dd => "dd",
            ElementTag::Figure => "figure",
            ElementTag::FigCaption => "figcaption",

            // inline
            ElementTag::Span => "span",
            ElementTag::A => "a",
            ElementTag::Abbr => "abbr",
            ElementTag::B => "b",
            ElementTag::Bdi => "bdi",
            ElementTag::Bdo => "bdo",
            ElementTag::Br => "br",
            ElementTag::Cite => "cite",
            ElementTag::Code => "code",
            ElementTag::Data => "data",
            ElementTag::Dfn => "dfn",
            ElementTag::Em => "em",
            ElementTag::I => "i",
            ElementTag::Kbd => "kbd",
            ElementTag::Mark => "mark",
            ElementTag::Q => "q",
            ElementTag::Ruby => "ruby",
            ElementTag::Rt => "rt",
            ElementTag::Rp => "rp",
            ElementTag::S => "s",
            ElementTag::Samp => "samp",
            ElementTag::Small => "small",
            ElementTag::Strong => "strong",
            ElementTag::Sub => "sub",
            ElementTag::Sup => "sup",
            ElementTag::Time => "time",
            ElementTag::U => "u",
            ElementTag::Var => "var",
            ElementTag::Wbr => "wbr",

            // edit
            ElementTag::Ins => "ins",
            ElementTag::Del => "del",

            // media
            ElementTag::Img => "img",
            ElementTag::Picture => "picture",
            ElementTag::Source => "source",
            ElementTag::Audio => "audio",
            ElementTag::Video => "video",
            ElementTag::Track => "track",
            ElementTag::Map => "map",
            ElementTag::Area => "area",
            ElementTag::Canvas => "canvas",
            ElementTag::Iframe => "iframe",
            ElementTag::Embed => "embed",
            ElementTag::Object => "object",
            ElementTag::Svg => "svg",
            ElementTag::Math => "math",

            // tables
            ElementTag::Table => "table",
            ElementTag::Caption => "caption",
            ElementTag::ColGroup => "colgroup",
            ElementTag::Col => "col",
            ElementTag::THead => "thead",
            ElementTag::TBody => "tbody",
            ElementTag::TFoot => "tfoot",
            ElementTag::Tr => "tr",
            ElementTag::Td => "td",
            ElementTag::Th => "th",

            // forms
            ElementTag::Form => "form",
            ElementTag::Label => "label",
            ElementTag::Input => "input",
            ElementTag::Button => "button",
            ElementTag::Select => "select",
            ElementTag::OptGroup => "optgroup",
            ElementTag::Option => "option",
            ElementTag::TextArea => "textarea",
            ElementTag::FieldSet => "fieldset",
            ElementTag::Legend => "legend",
            ElementTag::DataList => "datalist",
            ElementTag::Output => "output",
            ElementTag::Progress => "progress",
            ElementTag::Meter => "meter",

            // interactive
            ElementTag::Details => "details",
            ElementTag::Summary => "summary",
            ElementTag::Dialog => "dialog",

            // web components
            ElementTag::Slot => "slot",

            // pseudo-nodes — no meaningful tag name; renderers should special-case
            ElementTag::Text => "#text",
            ElementTag::Fragment => "#fragment",
            ElementTag::Comment => "#comment",
            ElementTag::Placeholder => "#placeholder",

            // svg
            ElementTag::SvgG => "g",
            ElementTag::SvgPath => "path",
            ElementTag::SvgCircle => "circle",
            ElementTag::SvgRect => "rect",
            ElementTag::SvgLine => "line",
            ElementTag::SvgPolyline => "polyline",
            ElementTag::SvgPolygon => "polygon",
            ElementTag::SvgEllipse => "ellipse",
            ElementTag::SvgText => "text",
            ElementTag::SvgDefs => "defs",
            ElementTag::SvgClipPath => "clipPath",
            ElementTag::SvgMask => "mask",
            ElementTag::SvgFilter => "filter",
            ElementTag::SvgLinearGradient => "linearGradient",
            ElementTag::SvgRadialGradient => "radialGradient",
            ElementTag::SvgStop => "stop",
            ElementTag::SvgUse => "use",
            ElementTag::SvgImage => "image",
            ElementTag::SvgSymbol => "symbol",
            ElementTag::SvgPattern => "pattern",
            ElementTag::SvgMarker => "marker",
            ElementTag::SvgForeignObject => "foreignObject",

            ElementTag::Custom(name) => name,
        }
    }

    /// Namespace URI for `createElementNS`. `None` ⇒ plain `createElement`.
    pub const fn namespace(self) -> Option<&'static str> {
        match self {
            ElementTag::Svg
            | ElementTag::SvgG
            | ElementTag::SvgPath
            | ElementTag::SvgCircle
            | ElementTag::SvgRect
            | ElementTag::SvgLine
            | ElementTag::SvgPolyline
            | ElementTag::SvgPolygon
            | ElementTag::SvgEllipse
            | ElementTag::SvgText
            | ElementTag::SvgDefs
            | ElementTag::SvgClipPath
            | ElementTag::SvgMask
            | ElementTag::SvgFilter
            | ElementTag::SvgLinearGradient
            | ElementTag::SvgRadialGradient
            | ElementTag::SvgStop
            | ElementTag::SvgUse
            | ElementTag::SvgImage
            | ElementTag::SvgSymbol
            | ElementTag::SvgPattern
            | ElementTag::SvgMarker
            | ElementTag::SvgForeignObject => Some(SVG_NS),
            ElementTag::Math => Some(MATHML_NS),
            _ => None,
        }
    }

    /// Whether the element is *void* — has no closing tag and no children
    /// per HTML5 syntax. The 13-element list is defined by WHATWG.
    pub const fn is_void(self) -> bool {
        matches!(
            self,
            ElementTag::Area
                | ElementTag::Base
                | ElementTag::Br
                | ElementTag::Col
                | ElementTag::Embed
                | ElementTag::Hr
                | ElementTag::Img
                | ElementTag::Input
                | ElementTag::Link
                | ElementTag::Meta
                | ElementTag::Source
                | ElementTag::Track
                | ElementTag::Wbr
        )
    }

    /// Whether the element participates in form submission and exposes
    /// `ValidityState` / `validationMessage`.
    pub const fn is_form_associated(self) -> bool {
        matches!(
            self,
            ElementTag::Input
                | ElementTag::Button
                | ElementTag::Select
                | ElementTag::TextArea
                | ElementTag::Form
                | ElementTag::Label
                | ElementTag::FieldSet
                | ElementTag::Output
                | ElementTag::Progress
                | ElementTag::Meter
        )
    }

    /// Broad WHATWG content category — coarse but enough for the runtime
    /// validator we'll add in a later phase.
    pub const fn content_category(self) -> ContentCategory {
        match self {
            ElementTag::Base
            | ElementTag::Link
            | ElementTag::Meta
            | ElementTag::Title
            | ElementTag::Style
            | ElementTag::Script
            | ElementTag::NoScript
            | ElementTag::Template
            | ElementTag::Head => ContentCategory::Metadata,

            ElementTag::Article
            | ElementTag::Aside
            | ElementTag::Nav
            | ElementTag::Section
            | ElementTag::Header
            | ElementTag::Footer
            | ElementTag::Main
            | ElementTag::Address
            | ElementTag::Search
            | ElementTag::HGroup
            | ElementTag::Body => ContentCategory::Sectioning,

            ElementTag::H1
            | ElementTag::H2
            | ElementTag::H3
            | ElementTag::H4
            | ElementTag::H5
            | ElementTag::H6 => ContentCategory::Heading,

            ElementTag::Img
            | ElementTag::Picture
            | ElementTag::Source
            | ElementTag::Audio
            | ElementTag::Video
            | ElementTag::Track
            | ElementTag::Canvas
            | ElementTag::Iframe
            | ElementTag::Embed
            | ElementTag::Object
            | ElementTag::Svg
            | ElementTag::Math => ContentCategory::Embedded,

            ElementTag::A
            | ElementTag::Button
            | ElementTag::Details
            | ElementTag::Dialog
            | ElementTag::Summary
            | ElementTag::Label => ContentCategory::Interactive,

            ElementTag::Input
            | ElementTag::Select
            | ElementTag::TextArea
            | ElementTag::Form
            | ElementTag::FieldSet
            | ElementTag::Output
            | ElementTag::Progress
            | ElementTag::Meter => ContentCategory::FormAssociated,

            ElementTag::Span
            | ElementTag::Abbr
            | ElementTag::B
            | ElementTag::Bdi
            | ElementTag::Bdo
            | ElementTag::Br
            | ElementTag::Cite
            | ElementTag::Code
            | ElementTag::Data
            | ElementTag::Dfn
            | ElementTag::Em
            | ElementTag::I
            | ElementTag::Kbd
            | ElementTag::Mark
            | ElementTag::Q
            | ElementTag::Ruby
            | ElementTag::Rt
            | ElementTag::Rp
            | ElementTag::S
            | ElementTag::Samp
            | ElementTag::Small
            | ElementTag::Strong
            | ElementTag::Sub
            | ElementTag::Sup
            | ElementTag::Time
            | ElementTag::U
            | ElementTag::Var
            | ElementTag::Wbr
            | ElementTag::Ins
            | ElementTag::Del
            | ElementTag::Text => ContentCategory::Phrasing,

            ElementTag::Div
            | ElementTag::P
            | ElementTag::Blockquote
            | ElementTag::Pre
            | ElementTag::Hr
            | ElementTag::Ol
            | ElementTag::Ul
            | ElementTag::Li
            | ElementTag::Menu
            | ElementTag::Dl
            | ElementTag::Dt
            | ElementTag::Dd
            | ElementTag::Figure
            | ElementTag::FigCaption => ContentCategory::Flow,

            _ => ContentCategory::Other,
        }
    }
}
