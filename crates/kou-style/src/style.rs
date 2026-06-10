//! The big [`Style`] struct that every component speaks.

use rustc_hash::FxHashMap;

use crate::animation::{Animation, Transition, WillChange};
use crate::background::{
    Background, BackgroundAttachment, BackgroundClip, BackgroundLayer, BackgroundPosition,
    BackgroundRepeat, BackgroundSize, BlendMode,
};
use crate::border::{BorderEdges, BorderRadius, Outline};
use crate::color::Color;
use crate::cursor::{Cursor, PointerEventsMode, TouchAction, UserSelect};
use crate::dimension::{Dimension, DimensionAuto};
use crate::edges::{Edges, EdgesAuto, GapSize};
use crate::enums::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BoxSizing, Clear, Display, FlexDirection,
    FlexWrap, Float, Isolation, JustifyContent, JustifyItems, JustifySelf, ObjectFit, Overflow,
    OverflowAxis, Position, ScrollBehavior, Visibility,
};
use crate::filter::FilterFunction;
use crate::grid::{GridAutoFlow, GridLine, TrackList};
use crate::shadow::BoxShadow;
use crate::text::{
    Direction, FontFamilyList, FontStretch, FontStyle, FontWeight, Hyphens, LineHeight,
    OverflowWrap, TextAlign, TextDecoration, TextOverflow, TextShadow, TextTransform, TextWrap,
    WhiteSpace, WordBreak, WritingMode,
};
use crate::transform::{BackfaceVisibility, TransformFunction, TransformOrigin};

/// A complete style declaration for a single node.
///
/// Renderers translate `Style` to whatever the platform speaks
/// (`taffy::Style` for layout, terminal colours for TUI, CSS for web).
/// The user writes one `Style` and it just works everywhere.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Style {
    // ── Box model ──────────────────────────────────────────────────────
    pub width: Option<Dimension>,
    pub height: Option<Dimension>,
    pub min_width: Option<Dimension>,
    pub min_height: Option<Dimension>,
    pub max_width: Option<Dimension>,
    pub max_height: Option<Dimension>,
    pub aspect_ratio: Option<AspectRatio>,
    pub box_sizing: BoxSizing,
    pub padding: Edges<Dimension>,
    pub margin: EdgesAuto,
    pub border: BorderEdges,
    pub border_radius: BorderRadius,

    // ── Position ───────────────────────────────────────────────────────
    pub position: Position,
    pub inset: EdgesAuto,
    pub z_index: Option<i32>,
    pub float: Float,
    pub clear: Clear,

    // ── Display / visibility ───────────────────────────────────────────
    pub display: Display,
    pub visibility: Visibility,
    pub opacity: Option<f32>,

    // Per-axis overflow. The legacy single-axis `overflow` field is
    // kept below for backward compat and feeds `overflow_x` / `_y`
    // when the per-axis values are at their defaults.
    //
    // Known wart: because `OverflowAxis::Visible` doubles as "unset",
    // an *explicit* `overflow_x(Visible)` cannot override a
    // non-visible legacy `overflow` — consumers (kou-layout, the TUI
    // renderer) can't tell the two apart without an `Option`-typed
    // field, which would break their direct reads. Set the legacy
    // `overflow` to `Visible` when you want one axis visible.
    pub overflow: Overflow,
    pub overflow_x: OverflowAxis,
    pub overflow_y: OverflowAxis,

    // ── Flexbox ────────────────────────────────────────────────────────
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_content: AlignContent,
    pub align_self: Option<AlignSelf>,
    pub justify_self: Option<JustifySelf>,
    pub justify_items: JustifyItems,
    pub gap: GapSize,
    /// `flex-grow` — how much of the parent's free main-axis space this
    /// child should claim. `None` keeps the taffy default (`0`).
    pub flex_grow: Option<f32>,
    /// `flex-shrink` — how aggressively this child gives up its size
    /// when the parent runs out of room. `None` keeps the CSS default (`1`).
    pub flex_shrink: Option<f32>,
    /// `flex-basis` — the child's hypothetical main-axis size before
    /// grow/shrink kicks in. `None` ≡ `auto`.
    pub flex_basis: Option<Dimension>,
    /// CSS `order`. **Not yet implemented**: taffy has no equivalent,
    /// so no renderer consumes this field — children always lay out in
    /// document order.
    pub order: i32,

    // ── Grid ───────────────────────────────────────────────────────────
    pub grid_template_rows: TrackList,
    pub grid_template_columns: TrackList,
    pub grid_template_areas: Option<Vec<Vec<String>>>,
    pub grid_auto_rows: TrackList,
    pub grid_auto_columns: TrackList,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_row: GridLine,
    pub grid_column: GridLine,
    pub grid_area: Option<String>,
    pub row_gap: Option<Dimension>,
    pub column_gap: Option<Dimension>,

    // ── Typography / text ──────────────────────────────────────────────
    pub color: Option<Color>,
    pub font_family: Option<FontFamilyList>,
    pub font_size: Option<Dimension>,
    pub font_weight: FontWeight,
    pub font_style: FontStyle,
    pub font_stretch: FontStretch,
    pub line_height: LineHeight,
    pub letter_spacing: Option<Dimension>,
    pub word_spacing: Option<Dimension>,
    pub tab_size: Option<Dimension>,
    pub text_align: TextAlign,
    pub text_align_last: TextAlign,
    pub text_decoration: TextDecoration,
    pub text_transform: TextTransform,
    pub text_indent: Option<Dimension>,
    pub text_shadow: Vec<TextShadow>,
    pub text_overflow: TextOverflow,
    pub text_wrap: TextWrap,
    pub white_space: WhiteSpace,
    pub word_break: WordBreak,
    pub overflow_wrap: OverflowWrap,
    pub hyphens: Hyphens,
    pub direction: Direction,
    pub writing_mode: WritingMode,

    // ── Background ─────────────────────────────────────────────────────
    /// Convenience field: solid background colour. Equivalent to
    /// `background_color`. The legacy v1 `background(Color)` builder
    /// fills this so older code keeps painting.
    pub background: Option<Color>,
    pub background_color: Option<Color>,
    pub background_image: Vec<BackgroundLayer>,
    pub background_repeat: BackgroundRepeat,
    pub background_position: BackgroundPosition,
    pub background_size: BackgroundSize,
    pub background_attachment: BackgroundAttachment,
    pub background_clip: BackgroundClip,
    pub background_blend_mode: BlendMode,
    /// Long-form background value (`Background::Color | Gradient | Image`).
    /// Renderers prefer `background_color` / `background_image` and
    /// only consult this when neither short-form field is set.
    pub background_long: Background,

    // ── Border (colour shortcut) ──────────────────────────────────────
    pub border_color: Option<Color>,
    pub outline: Option<Outline>,
    pub outline_offset: Option<Dimension>,

    // ── Effects ────────────────────────────────────────────────────────
    pub box_shadow: Vec<BoxShadow>,
    pub filter: Vec<FilterFunction>,
    pub backdrop_filter: Vec<FilterFunction>,
    pub mix_blend_mode: BlendMode,
    pub isolation: Isolation,

    // ── Transforms ────────────────────────────────────────────────────
    pub transform: Vec<TransformFunction>,
    pub transform_origin: TransformOrigin,
    pub perspective: Option<Dimension>,
    pub backface_visibility: BackfaceVisibility,

    // ── Transitions / animations ──────────────────────────────────────
    pub transition: Vec<Transition>,
    pub animation: Vec<Animation>,
    pub will_change: WillChange,

    // ── Scrolling ──────────────────────────────────────────────────────
    /// Horizontal scroll offset in logical pixels — paint-time
    /// translation only, must be paired with `overflow` clipping to
    /// do anything useful.
    pub scroll_x: f32,
    /// Vertical scroll offset (see [`Style::scroll_x`]).
    pub scroll_y: f32,
    pub scroll_behavior: ScrollBehavior,

    // ── Interaction ────────────────────────────────────────────────────
    pub cursor: Option<Cursor>,
    pub pointer_events: PointerEventsMode,
    pub user_select: UserSelect,
    pub touch_action: TouchAction,
    pub caret_color: Option<Color>,
    pub accent_color: Option<Color>,

    // ── Object (img/video) ─────────────────────────────────────────────
    pub object_fit: ObjectFit,
    pub object_position: BackgroundPosition,

    // ── Custom properties (CSS variables) ──────────────────────────────
    pub custom_properties: FxHashMap<&'static str, String>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            aspect_ratio: None,
            box_sizing: BoxSizing::default(),
            // CSS default for padding/margin/border is **zero**, not
            // `auto`. The blanket `Edges::default()` (via T::default())
            // gives `Dimension::Auto` / `DimensionAuto::Auto`, which
            // turns a flex item with no explicit margin into a fully
            // auto-centered one — and that quietly broke every layout.
            padding: Edges::all(Dimension::Length(0.0)),
            margin: Edges::all(DimensionAuto::Value(Dimension::Length(0.0))),
            border: BorderEdges::default(),
            border_radius: BorderRadius::default(),

            position: Position::default(),
            // Inset stays `auto` everywhere — that matches CSS (and is
            // what positioned items expect). For `position: static`
            // (the default) inset is ignored by the layout engine, so
            // this only affects relative/absolute elements.
            inset: EdgesAuto::default(),
            z_index: None,
            float: Float::default(),
            clear: Clear::default(),

            display: Display::default(),
            visibility: Visibility::default(),
            opacity: None,
            overflow: Overflow::default(),
            overflow_x: OverflowAxis::default(),
            overflow_y: OverflowAxis::default(),

            flex_direction: FlexDirection::default(),
            flex_wrap: FlexWrap::default(),
            justify_content: JustifyContent::default(),
            align_items: AlignItems::default(),
            align_content: AlignContent::default(),
            align_self: None,
            justify_self: None,
            justify_items: JustifyItems::default(),
            gap: GapSize::default(),
            flex_grow: None,
            flex_shrink: None,
            flex_basis: None,
            order: 0,

            grid_template_rows: TrackList::default(),
            grid_template_columns: TrackList::default(),
            grid_template_areas: None,
            grid_auto_rows: TrackList::default(),
            grid_auto_columns: TrackList::default(),
            grid_auto_flow: GridAutoFlow::default(),
            grid_row: GridLine::default(),
            grid_column: GridLine::default(),
            grid_area: None,
            row_gap: None,
            column_gap: None,

            color: None,
            font_family: None,
            font_size: None,
            font_weight: FontWeight::default(),
            font_style: FontStyle::default(),
            font_stretch: FontStretch::default(),
            line_height: LineHeight::default(),
            letter_spacing: None,
            word_spacing: None,
            tab_size: None,
            text_align: TextAlign::default(),
            text_align_last: TextAlign::default(),
            text_decoration: TextDecoration::default(),
            text_transform: TextTransform::default(),
            text_indent: None,
            text_shadow: Vec::new(),
            text_overflow: TextOverflow::default(),
            text_wrap: TextWrap::default(),
            white_space: WhiteSpace::default(),
            word_break: WordBreak::default(),
            overflow_wrap: OverflowWrap::default(),
            hyphens: Hyphens::default(),
            direction: Direction::default(),
            writing_mode: WritingMode::default(),

            background: None,
            background_color: None,
            background_image: Vec::new(),
            background_repeat: BackgroundRepeat::default(),
            background_position: BackgroundPosition::default(),
            background_size: BackgroundSize::default(),
            background_attachment: BackgroundAttachment::default(),
            background_clip: BackgroundClip::default(),
            background_blend_mode: BlendMode::default(),
            background_long: Background::default(),

            border_color: None,
            outline: None,
            outline_offset: None,

            box_shadow: Vec::new(),
            filter: Vec::new(),
            backdrop_filter: Vec::new(),
            mix_blend_mode: BlendMode::default(),
            isolation: Isolation::default(),

            transform: Vec::new(),
            transform_origin: TransformOrigin::default(),
            perspective: None,
            backface_visibility: BackfaceVisibility::default(),

            transition: Vec::new(),
            animation: Vec::new(),
            will_change: WillChange::default(),

            scroll_x: 0.0,
            scroll_y: 0.0,
            scroll_behavior: ScrollBehavior::default(),

            cursor: None,
            pointer_events: PointerEventsMode::default(),
            user_select: UserSelect::default(),
            touch_action: TouchAction::default(),
            caret_color: None,
            accent_color: None,

            object_fit: ObjectFit::default(),
            object_position: BackgroundPosition::default(),

            custom_properties: FxHashMap::default(),
        }
    }
}
