//! Fluent builder methods on [`Style`]. Every method takes `self`,
//! mutates one field, and returns `self` so chains compose freely.

use crate::animation::{Time, Transition, TransitionProperty};
use crate::background::{Background, LinearGradient};
use crate::border::{BorderRadius, BorderStyle};
use crate::color::Color;
use crate::cursor::{Cursor, PointerEventsMode, UserSelect};
use crate::dimension::{Dimension, DimensionAuto};
use crate::edges::{Edges, EdgesAuto, GapSize};
use crate::enums::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BoxSizing, Display, FlexDirection, FlexWrap,
    JustifyContent, Overflow, OverflowAxis, Position, Visibility,
};
use crate::filter::FilterFunction;
use crate::grid::{GridLine, TrackList};
use crate::shadow::BoxShadow;
use crate::style::Style;
use crate::text::{
    FontFamilyList, FontStyle, FontWeight, LineHeight, TextAlign, TextDecoration,
    TextDecorationLine, TextOverflow, TextShadow, TextTransform, WhiteSpace,
};
use crate::transform::{Angle, TransformFunction};

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn flex_row() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Self::default()
        }
    }

    pub fn flex_col() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Self::default()
        }
    }

    // ── Sizing ─────────────────────────────────────────────────────────

    pub fn width(mut self, w: impl Into<Dimension>) -> Self {
        self.width = Some(w.into());
        self
    }

    pub fn height(mut self, h: impl Into<Dimension>) -> Self {
        self.height = Some(h.into());
        self
    }

    pub fn size(mut self, d: impl Into<Dimension> + Clone) -> Self {
        let v = d.into();
        self.width = Some(v.clone());
        self.height = Some(v);
        self
    }

    pub fn min_width(mut self, value: impl Into<Dimension>) -> Self {
        self.min_width = Some(value.into());
        self
    }

    pub fn min_height(mut self, value: impl Into<Dimension>) -> Self {
        self.min_height = Some(value.into());
        self
    }

    pub fn min_size(mut self, d: impl Into<Dimension> + Clone) -> Self {
        let v = d.into();
        self.min_width = Some(v.clone());
        self.min_height = Some(v);
        self
    }

    pub fn max_width(mut self, value: impl Into<Dimension>) -> Self {
        self.max_width = Some(value.into());
        self
    }

    pub fn max_height(mut self, value: impl Into<Dimension>) -> Self {
        self.max_height = Some(value.into());
        self
    }

    pub fn max_size(mut self, d: impl Into<Dimension> + Clone) -> Self {
        let v = d.into();
        self.max_width = Some(v.clone());
        self.max_height = Some(v);
        self
    }

    pub fn aspect_ratio(mut self, r: AspectRatio) -> Self {
        self.aspect_ratio = Some(r);
        self
    }

    pub fn box_sizing(mut self, b: BoxSizing) -> Self {
        self.box_sizing = b;
        self
    }

    // ── Padding ────────────────────────────────────────────────────────

    /// Padding shorthand. Accepts a numeric literal (treated as logical
    /// pixels) or any `Dimension`-convertible value.
    pub fn padding(mut self, p: impl Into<Dimension> + Clone) -> Self {
        self.padding = Edges::all(p.into());
        self
    }

    pub fn padding_x(mut self, value: impl Into<Dimension> + Clone) -> Self {
        let v = value.into();
        self.padding.left = v.clone();
        self.padding.right = v;
        self
    }

    pub fn padding_y(mut self, value: impl Into<Dimension> + Clone) -> Self {
        let v = value.into();
        self.padding.top = v.clone();
        self.padding.bottom = v;
        self
    }

    pub fn padding_top(mut self, v: impl Into<Dimension>) -> Self {
        self.padding.top = v.into();
        self
    }
    pub fn padding_right(mut self, v: impl Into<Dimension>) -> Self {
        self.padding.right = v.into();
        self
    }
    pub fn padding_bottom(mut self, v: impl Into<Dimension>) -> Self {
        self.padding.bottom = v.into();
        self
    }
    pub fn padding_left(mut self, v: impl Into<Dimension>) -> Self {
        self.padding.left = v.into();
        self
    }
    pub fn padding_edges(mut self, e: Edges<Dimension>) -> Self {
        self.padding = e;
        self
    }

    // ── Margin ─────────────────────────────────────────────────────────

    pub fn margin(mut self, m: impl Into<Dimension> + Clone) -> Self {
        let v = DimensionAuto::Value(m.into());
        self.margin = Edges {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        };
        self
    }

    pub fn margin_auto(mut self) -> Self {
        let auto = DimensionAuto::Auto;
        self.margin = Edges {
            top: auto.clone(),
            right: auto.clone(),
            bottom: auto.clone(),
            left: auto,
        };
        self
    }

    pub fn margin_x(mut self, v: impl Into<Dimension> + Clone) -> Self {
        let d = DimensionAuto::Value(v.into());
        self.margin.left = d.clone();
        self.margin.right = d;
        self
    }
    pub fn margin_y(mut self, v: impl Into<Dimension> + Clone) -> Self {
        let d = DimensionAuto::Value(v.into());
        self.margin.top = d.clone();
        self.margin.bottom = d;
        self
    }
    pub fn margin_top(mut self, v: impl Into<Dimension>) -> Self {
        self.margin.top = DimensionAuto::Value(v.into());
        self
    }
    pub fn margin_right(mut self, v: impl Into<Dimension>) -> Self {
        self.margin.right = DimensionAuto::Value(v.into());
        self
    }
    pub fn margin_bottom(mut self, v: impl Into<Dimension>) -> Self {
        self.margin.bottom = DimensionAuto::Value(v.into());
        self
    }
    pub fn margin_left(mut self, v: impl Into<Dimension>) -> Self {
        self.margin.left = DimensionAuto::Value(v.into());
        self
    }

    // ── Border (width + colour) ────────────────────────────────────────

    pub fn border(mut self, width: impl Into<Dimension> + Clone) -> Self {
        let w = width.into();
        self.border.top.width = w.clone();
        self.border.right.width = w.clone();
        self.border.bottom.width = w.clone();
        self.border.left.width = w;
        // A border with no style renders nothing; lift it to `Solid` so
        // the shorthand "just works" like the CSS one does.
        self.border.top.style = BorderStyle::Solid;
        self.border.right.style = BorderStyle::Solid;
        self.border.bottom.style = BorderStyle::Solid;
        self.border.left.style = BorderStyle::Solid;
        self
    }

    pub fn border_width(self, width: impl Into<Dimension> + Clone) -> Self {
        self.border(width)
    }

    pub fn border_top(mut self, w: impl Into<Dimension>) -> Self {
        self.border.top.width = w.into();
        self.border.top.style = BorderStyle::Solid;
        self
    }
    pub fn border_right(mut self, w: impl Into<Dimension>) -> Self {
        self.border.right.width = w.into();
        self.border.right.style = BorderStyle::Solid;
        self
    }
    pub fn border_bottom(mut self, w: impl Into<Dimension>) -> Self {
        self.border.bottom.width = w.into();
        self.border.bottom.style = BorderStyle::Solid;
        self
    }
    pub fn border_left(mut self, w: impl Into<Dimension>) -> Self {
        self.border.left.width = w.into();
        self.border.left.style = BorderStyle::Solid;
        self
    }

    pub fn border_color(mut self, c: Color) -> Self {
        self.border_color = Some(c);
        self.border.top.color = c;
        self.border.right.color = c;
        self.border.bottom.color = c;
        self.border.left.color = c;
        self
    }

    /// Recolour only the top edge. Pair with `border_right_color` /
    /// `border_bottom_color` / `border_left_color` to give each side
    /// its own shade (Textual `border-top: heavy red` style).
    pub fn border_top_color(mut self, c: Color) -> Self {
        self.border.top.color = c;
        self
    }
    pub fn border_right_color(mut self, c: Color) -> Self {
        self.border.right.color = c;
        self
    }
    pub fn border_bottom_color(mut self, c: Color) -> Self {
        self.border.bottom.color = c;
        self
    }
    pub fn border_left_color(mut self, c: Color) -> Self {
        self.border.left.color = c;
        self
    }

    pub fn border_style(mut self, s: BorderStyle) -> Self {
        self.border.top.style = s;
        self.border.right.style = s;
        self.border.bottom.style = s;
        self.border.left.style = s;
        self
    }

    /// Restyle only the top edge — mirrors Textual's `border-top: heavy`.
    pub fn border_top_style(mut self, s: BorderStyle) -> Self {
        self.border.top.style = s;
        self
    }
    pub fn border_right_style(mut self, s: BorderStyle) -> Self {
        self.border.right.style = s;
        self
    }
    pub fn border_bottom_style(mut self, s: BorderStyle) -> Self {
        self.border.bottom.style = s;
        self
    }
    pub fn border_left_style(mut self, s: BorderStyle) -> Self {
        self.border.left.style = s;
        self
    }

    pub fn border_radius(mut self, d: impl Into<Dimension>) -> Self {
        self.border_radius = BorderRadius::all(d.into());
        self
    }

    pub fn rounded(self, d: impl Into<Dimension>) -> Self {
        self.border_radius(d)
    }

    // ── Position ───────────────────────────────────────────────────────

    pub fn position(mut self, p: Position) -> Self {
        self.position = p;
        self
    }

    pub fn relative(mut self) -> Self {
        self.position = Position::Relative;
        self
    }
    pub fn absolute(mut self) -> Self {
        self.position = Position::Absolute;
        self
    }
    pub fn fixed(mut self) -> Self {
        self.position = Position::Fixed;
        self
    }
    pub fn sticky(mut self) -> Self {
        self.position = Position::Sticky;
        self
    }

    pub fn top(mut self, v: impl Into<Dimension>) -> Self {
        self.inset.top = DimensionAuto::Value(v.into());
        self
    }
    pub fn right(mut self, v: impl Into<Dimension>) -> Self {
        self.inset.right = DimensionAuto::Value(v.into());
        self
    }
    pub fn bottom(mut self, v: impl Into<Dimension>) -> Self {
        self.inset.bottom = DimensionAuto::Value(v.into());
        self
    }
    pub fn left(mut self, v: impl Into<Dimension>) -> Self {
        self.inset.left = DimensionAuto::Value(v.into());
        self
    }
    pub fn inset(mut self, v: impl Into<Dimension> + Clone) -> Self {
        let d = DimensionAuto::Value(v.into());
        self.inset = EdgesAuto {
            top: d.clone(),
            right: d.clone(),
            bottom: d.clone(),
            left: d,
        };
        self
    }
    pub fn z_index(mut self, z: i32) -> Self {
        self.z_index = Some(z);
        self
    }

    // ── Display ────────────────────────────────────────────────────────

    pub fn display(mut self, d: Display) -> Self {
        self.display = d;
        self
    }
    pub fn block(mut self) -> Self {
        self.display = Display::Block;
        self
    }
    pub fn inline(mut self) -> Self {
        self.display = Display::Inline;
        self
    }
    pub fn inline_block(mut self) -> Self {
        self.display = Display::InlineBlock;
        self
    }
    pub fn flex(mut self) -> Self {
        self.display = Display::Flex;
        self
    }
    pub fn grid(mut self) -> Self {
        self.display = Display::Grid;
        self
    }
    pub fn hidden(mut self) -> Self {
        self.display = Display::None;
        self
    }

    pub fn visibility(mut self, v: Visibility) -> Self {
        self.visibility = v;
        self
    }
    pub fn opacity(mut self, v: f32) -> Self {
        self.opacity = Some(v);
        self
    }

    // ── Flexbox ────────────────────────────────────────────────────────

    pub fn gap(mut self, g: f32) -> Self {
        self.gap = GapSize::all(g);
        self
    }

    pub fn justify_content(mut self, j: JustifyContent) -> Self {
        self.justify_content = j;
        self
    }

    pub fn justify(self, j: JustifyContent) -> Self {
        self.justify_content(j)
    }

    pub fn align_items(mut self, a: AlignItems) -> Self {
        self.align_items = a;
        self
    }

    pub fn items(self, a: AlignItems) -> Self {
        self.align_items(a)
    }

    pub fn align_content(mut self, a: AlignContent) -> Self {
        self.align_content = a;
        self
    }

    pub fn content(self, a: AlignContent) -> Self {
        self.align_content(a)
    }

    pub fn align_self(mut self, a: AlignSelf) -> Self {
        self.align_self = Some(a);
        self
    }

    pub fn self_align(self, a: AlignSelf) -> Self {
        self.align_self(a)
    }

    pub fn flex_direction(mut self, d: FlexDirection) -> Self {
        self.flex_direction = d;
        self
    }

    pub fn flex_wrap(mut self, w: FlexWrap) -> Self {
        self.flex_wrap = w;
        self
    }

    pub fn flex_grow(mut self, value: f32) -> Self {
        self.flex_grow = Some(value);
        self
    }

    pub fn flex_shrink(mut self, value: f32) -> Self {
        self.flex_shrink = Some(value);
        self
    }

    pub fn flex_basis(mut self, value: impl Into<Dimension>) -> Self {
        self.flex_basis = Some(value.into());
        self
    }

    /// CSS `order`. **Not yet implemented** — taffy has no equivalent
    /// and no renderer consumes the field yet; children always lay out
    /// in document order. Kept so styles round-trip.
    pub fn order(mut self, o: i32) -> Self {
        self.order = o;
        self
    }

    // ── Grid ───────────────────────────────────────────────────────────

    pub fn grid_rows(mut self, tracks: TrackList) -> Self {
        self.grid_template_rows = tracks;
        self
    }
    pub fn grid_cols(mut self, tracks: TrackList) -> Self {
        self.grid_template_columns = tracks;
        self
    }
    pub fn grid_row(mut self, line: GridLine) -> Self {
        self.grid_row = line;
        self
    }
    pub fn grid_col(mut self, line: GridLine) -> Self {
        self.grid_column = line;
        self
    }
    pub fn grid_area(mut self, name: impl Into<String>) -> Self {
        self.grid_area = Some(name.into());
        self
    }
    pub fn row_gap(mut self, d: impl Into<Dimension>) -> Self {
        self.row_gap = Some(d.into());
        self
    }
    pub fn column_gap(mut self, d: impl Into<Dimension>) -> Self {
        self.column_gap = Some(d.into());
        self
    }

    // ── Background ─────────────────────────────────────────────────────

    pub fn background(mut self, c: Color) -> Self {
        self.background = Some(c);
        self.background_color = Some(c);
        self
    }

    pub fn bg_color(self, c: Color) -> Self {
        self.background(c)
    }

    pub fn bg_image(mut self, url: impl Into<String>) -> Self {
        self.background_long = Background::Image {
            url: url.into(),
            repeat: self.background_repeat,
            size: self.background_size.clone(),
            position: self.background_position.clone(),
        };
        self
    }

    pub fn bg_gradient(mut self, g: LinearGradient) -> Self {
        self.background_long = Background::LinearGradient(g);
        self
    }

    pub fn background_long(mut self, b: Background) -> Self {
        self.background_long = b;
        self
    }

    // ── Typography ─────────────────────────────────────────────────────

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// Glyph height in logical pixels.
    ///
    /// Renderer semantics in TUI:
    /// * `None` or `<= 1.0` — native single-line text (the default).
    /// * `> 1.0` — rendered as a bitmap glyph. The TUI renderer rounds
    ///   the request to the nearest multiple of the bundled 8×8 font
    ///   (8 → ×1, 16 → ×2, ...).
    pub fn font_size(mut self, size: impl Into<Dimension>) -> Self {
        self.font_size = Some(size.into());
        self
    }

    pub fn font_family(mut self, f: FontFamilyList) -> Self {
        self.font_family = Some(f);
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn font_style(mut self, s: FontStyle) -> Self {
        self.font_style = s;
        self
    }

    pub fn italic(self) -> Self {
        self.font_style(FontStyle::Italic)
    }
    pub fn bold(self) -> Self {
        self.font_weight(FontWeight::Bold)
    }

    pub fn line_height(mut self, h: LineHeight) -> Self {
        self.line_height = h;
        self
    }

    pub fn letter_spacing(mut self, d: impl Into<Dimension>) -> Self {
        self.letter_spacing = Some(d.into());
        self
    }

    pub fn text_align(mut self, a: TextAlign) -> Self {
        self.text_align = a;
        self
    }

    /// Shortcut for `text_align(Center)`.
    pub fn center(self) -> Self {
        self.text_align(TextAlign::Center)
    }

    pub fn text_decoration(mut self, d: TextDecoration) -> Self {
        self.text_decoration = d;
        self
    }
    pub fn underline(mut self) -> Self {
        self.text_decoration.line |= TextDecorationLine::UNDERLINE;
        self
    }
    pub fn strikethrough(mut self) -> Self {
        self.text_decoration.line |= TextDecorationLine::LINE_THROUGH;
        self
    }

    pub fn text_transform(mut self, t: TextTransform) -> Self {
        self.text_transform = t;
        self
    }
    pub fn uppercase(self) -> Self {
        self.text_transform(TextTransform::Uppercase)
    }
    pub fn lowercase(self) -> Self {
        self.text_transform(TextTransform::Lowercase)
    }
    pub fn capitalize(self) -> Self {
        self.text_transform(TextTransform::Capitalize)
    }

    pub fn white_space(mut self, w: WhiteSpace) -> Self {
        self.white_space = w;
        self
    }
    pub fn nowrap(self) -> Self {
        self.white_space(WhiteSpace::NoWrap)
    }
    pub fn pre(self) -> Self {
        self.white_space(WhiteSpace::Pre)
    }

    /// Single-line truncated text with ellipsis. Sets
    /// `white-space: nowrap`, `overflow_x: Hidden` and
    /// `text-overflow: ellipsis` together.
    pub fn truncate(mut self) -> Self {
        self.white_space = WhiteSpace::NoWrap;
        self.overflow_x = OverflowAxis::Hidden;
        self.text_overflow = TextOverflow::Ellipsis;
        self
    }

    // ── Effects ────────────────────────────────────────────────────────

    pub fn shadow(mut self, s: BoxShadow) -> Self {
        self.box_shadow.push(s);
        self
    }

    pub fn text_shadow(mut self, s: TextShadow) -> Self {
        self.text_shadow.push(s);
        self
    }

    pub fn blur(mut self, d: impl Into<Dimension>) -> Self {
        self.filter.push(FilterFunction::Blur(d.into()));
        self
    }

    pub fn brightness(mut self, v: f32) -> Self {
        self.filter.push(FilterFunction::Brightness(v));
        self
    }

    pub fn filter(mut self, f: FilterFunction) -> Self {
        self.filter.push(f);
        self
    }

    // ── Transforms ─────────────────────────────────────────────────────

    pub fn translate(mut self, x: impl Into<Dimension>, y: impl Into<Dimension>) -> Self {
        self.transform
            .push(TransformFunction::Translate(x.into(), y.into()));
        self
    }

    pub fn rotate(mut self, a: Angle) -> Self {
        self.transform.push(TransformFunction::Rotate(a));
        self
    }

    pub fn scale(mut self, v: f32) -> Self {
        self.transform.push(TransformFunction::Scale(v, v));
        self
    }

    pub fn transform(mut self, t: TransformFunction) -> Self {
        self.transform.push(t);
        self
    }

    // ── Transitions ────────────────────────────────────────────────────

    pub fn transition(mut self, t: Transition) -> Self {
        self.transition.push(t);
        self
    }

    pub fn transition_all(mut self, duration: Time) -> Self {
        self.transition.push(Transition {
            property: TransitionProperty::All,
            duration,
            ..Default::default()
        });
        self
    }

    // ── Cursor / interaction ───────────────────────────────────────────

    pub fn cursor(mut self, c: Cursor) -> Self {
        self.cursor = Some(c);
        self
    }

    pub fn pointer(self) -> Self {
        self.cursor(Cursor::Pointer)
    }

    pub fn pointer_events(mut self, p: PointerEventsMode) -> Self {
        self.pointer_events = p;
        self
    }

    pub fn user_select(mut self, u: UserSelect) -> Self {
        self.user_select = u;
        self
    }

    pub fn no_select(self) -> Self {
        self.user_select(UserSelect::None)
    }

    // ── Overflow ───────────────────────────────────────────────────────

    /// Set both `overflow` axes to the same value. Also writes the
    /// legacy `overflow` field so older renderers / hit-tests that
    /// still read it keep working.
    pub fn overflow(mut self, value: Overflow) -> Self {
        self.overflow = value;
        let axis: OverflowAxis = value.into();
        self.overflow_x = axis;
        self.overflow_y = axis;
        self
    }

    pub fn overflow_x(mut self, value: OverflowAxis) -> Self {
        self.overflow_x = value;
        self
    }
    pub fn overflow_y(mut self, value: OverflowAxis) -> Self {
        self.overflow_y = value;
        self
    }
    pub fn overflow_hidden(self) -> Self {
        self.overflow(Overflow::Hidden)
    }
    pub fn overflow_scroll(self) -> Self {
        self.overflow(Overflow::Scroll)
    }
    pub fn overflow_auto(mut self) -> Self {
        self.overflow_x = OverflowAxis::Auto;
        self.overflow_y = OverflowAxis::Auto;
        self
    }
    pub fn scroll_smooth(mut self) -> Self {
        self.scroll_behavior = crate::enums::ScrollBehavior::Smooth;
        self
    }

    pub fn scroll_x(mut self, value: f32) -> Self {
        self.scroll_x = value;
        self
    }

    pub fn scroll_y(mut self, value: f32) -> Self {
        self.scroll_y = value;
        self
    }

    // ── Custom properties / raw escape hatch ──────────────────────────

    pub fn var(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.custom_properties.insert(name, value.into());
        self
    }

    /// Stash an arbitrary CSS-style override under `--raw-<prop>`.
    /// Renderers that understand the property pull it out by key.
    pub fn raw(mut self, prop: &'static str, value: impl Into<String>) -> Self {
        self.custom_properties.insert(prop, value.into());
        self
    }
}
