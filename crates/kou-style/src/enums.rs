//! Top-level display / position / flex / overflow enums and small
//! placeholder types for properties whose full shape can land later.

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Display {
    #[default]
    Block,
    Inline,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    FlowRoot,
    Contents,
    None,
    Table,
    TableRow,
    TableCell,
    TableRowGroup,
    TableHeaderGroup,
    TableFooterGroup,
    TableColumn,
    TableColumnGroup,
    TableCaption,
    ListItem,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
    InlineStart,
    InlineEnd,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
    InlineStart,
    InlineEnd,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
    Collapse,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BoxSizing {
    /// "Defer to the renderer" — mirrors the user-agent stylesheet
    /// pattern in browsers and Textual: form widgets (`Input`,
    /// `TextArea`) opt into `border-box` so a declared height stays
    /// the *outer* height once a border is added, while everything
    /// else keeps the CSS-historical `content-box` semantics.
    ///
    /// Layout engines that don't know the tag (`kou_layout::to_taffy`)
    /// collapse `Auto` to `ContentBox`. The TUI / web renderers carry
    /// the tag through and pick the right value per element.
    #[default]
    Auto,
    ContentBox,
    BorderBox,
}

// ── Flex ───────────────────────────────────────────────────────────────

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum JustifyContent {
    #[default]
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Left,
    Right,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
    Normal,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AlignItems {
    #[default]
    Stretch,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    FirstBaseline,
    LastBaseline,
    Normal,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AlignContent {
    #[default]
    Normal,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    Baseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AlignSelf {
    #[default]
    Auto,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    Baseline,
    FirstBaseline,
    LastBaseline,
    Normal,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum JustifySelf {
    #[default]
    Auto,
    Start,
    End,
    Center,
    Stretch,
    FlexStart,
    FlexEnd,
    Left,
    Right,
    Normal,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum JustifyItems {
    #[default]
    Normal,
    Start,
    End,
    Center,
    Stretch,
    Baseline,
    Left,
    Right,
    SelfStart,
    SelfEnd,
    FlexStart,
    FlexEnd,
}

// ── Overflow ───────────────────────────────────────────────────────────

/// Legacy single-axis overflow used by the v1 surface. Kept for
/// backward-compat alongside the new per-axis [`OverflowAxis`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum OverflowAxis {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Auto,
    Clip,
}

impl From<Overflow> for OverflowAxis {
    fn from(o: Overflow) -> Self {
        match o {
            Overflow::Visible => OverflowAxis::Visible,
            Overflow::Hidden => OverflowAxis::Hidden,
            Overflow::Scroll => OverflowAxis::Scroll,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Isolation {
    #[default]
    Auto,
    Isolate,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum AspectRatio {
    #[default]
    Auto,
    Ratio(f32, f32),
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ObjectFit {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollBehavior {
    #[default]
    Auto,
    Smooth,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollSnapType {
    #[default]
    None,
    XMandatory,
    YMandatory,
    BothMandatory,
    XProximity,
    YProximity,
    BothProximity,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollSnapAlign {
    #[default]
    None,
    Start,
    End,
    Center,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollSnapStop {
    #[default]
    Normal,
    Always,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollbarWidth {
    #[default]
    Auto,
    Thin,
    None,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollbarColor {
    #[default]
    Auto,
    Pair(crate::color::Color, crate::color::Color),
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ScrollbarGutter {
    #[default]
    Auto,
    Stable,
    BothEdges,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum OverscrollBehavior {
    #[default]
    Auto,
    Contain,
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Resize {
    #[default]
    None,
    Both,
    Horizontal,
    Vertical,
    Block,
    Inline,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ListStyleType {
    #[default]
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BorderCollapse {
    #[default]
    Separate,
    Collapse,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum TableLayout {
    #[default]
    Auto,
    Fixed,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum CaptionSide {
    #[default]
    Top,
    Bottom,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum EmptyCells {
    #[default]
    Show,
    Hide,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ColumnSpan {
    #[default]
    None,
    All,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ColumnFill {
    #[default]
    Balance,
    Auto,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BreakBetween {
    #[default]
    Auto,
    Avoid,
    Always,
    All,
    AvoidPage,
    Page,
    Left,
    Right,
    Recto,
    Verso,
    AvoidColumn,
    Column,
    AvoidRegion,
    Region,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum BreakInside {
    #[default]
    Auto,
    Avoid,
    AvoidPage,
    AvoidColumn,
    AvoidRegion,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ContainerType {
    #[default]
    Normal,
    Size,
    InlineSize,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ImageRendering {
    #[default]
    Auto,
    CrispEdges,
    Pixelated,
    Smooth,
    HighQuality,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ForcedColorAdjust {
    #[default]
    Auto,
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum PrintColorAdjust {
    #[default]
    Economy,
    Exact,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ContentVisibility {
    #[default]
    Visible,
    Auto,
    Hidden,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Contain {
    #[default]
    None,
    Strict,
    Content,
    Size,
    Layout,
    Style,
    Paint,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Appearance {
    #[default]
    Auto,
    None,
    Textfield,
    Button,
    MenulistButton,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum FieldSizing {
    #[default]
    Fixed,
    Content,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum Mask {
    #[default]
    None,
}

#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum ClipPath {
    #[default]
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub enum OverflowAnchor {
    #[default]
    Auto,
    None,
}
