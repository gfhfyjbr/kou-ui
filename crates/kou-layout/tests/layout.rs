//! Regression tests for the `kou_style::Style` → `taffy::Style`
//! conversion: grid mapping, gap overrides, dimension fallbacks and
//! border widths.

use kou_layout::{to_taffy, AvailableSpace, Size, TaffyTree};
use kou_style::{Dimension, GridLine, Style, TrackList, TrackSize};

fn compute(
    parent: Style,
    children: Vec<Style>,
    width: f32,
    height: f32,
) -> (TaffyTree<()>, Vec<kou_layout::TaffyNodeId>) {
    let mut tree: TaffyTree<()> = TaffyTree::new();
    let child_ids: Vec<_> = children
        .iter()
        .map(|c| tree.new_leaf(to_taffy(c)).unwrap())
        .collect();
    let root = tree.new_with_children(to_taffy(&parent), &child_ids).unwrap();
    tree.compute_layout(
        root,
        Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::Definite(height),
        },
    )
    .unwrap();
    (tree, child_ids)
}

// ── Grid mapping ──────────────────────────────────────────────────────

/// Three `1fr` columns: children must land in 3 columns on one row.
#[test]
fn grid_three_columns_one_row() {
    let parent = Style::default()
        .grid()
        .grid_cols(TrackList::new(vec![
            TrackSize::Single(Dimension::Fr(1.0)),
            TrackSize::Single(Dimension::Fr(1.0)),
            TrackSize::Single(Dimension::Fr(1.0)),
        ]))
        .width(90)
        .height(30);
    let (tree, kids) = compute(parent, vec![Style::default(); 3], 90.0, 30.0);

    let layouts: Vec<_> = kids.iter().map(|id| *tree.layout(*id).unwrap()).collect();
    assert_eq!(layouts[0].location.x, 0.0);
    assert_eq!(layouts[1].location.x, 30.0);
    assert_eq!(layouts[2].location.x, 60.0);
    for l in &layouts {
        assert_eq!(l.location.y, 0.0, "all children on the first row");
        assert_eq!(l.size.width, 30.0);
    }
}

/// `repeat(3, 1fr)` behaves like three explicit `1fr` tracks.
#[test]
fn grid_repeat_template() {
    let parent = Style::default()
        .grid()
        .grid_cols(TrackList::new(vec![TrackSize::Repeat(
            3,
            vec![TrackSize::Single(Dimension::Fr(1.0))],
        )]))
        .width(90)
        .height(30);
    let (tree, kids) = compute(parent, vec![Style::default(); 3], 90.0, 30.0);
    assert_eq!(tree.layout(kids[2]).unwrap().location.x, 60.0);
    assert_eq!(tree.layout(kids[2]).unwrap().location.y, 0.0);
}

/// `minmax(10px, 1fr)` + fixed tracks resolve through the minmax path.
#[test]
fn grid_minmax_track() {
    let parent = Style::default()
        .grid()
        .grid_cols(TrackList::new(vec![
            TrackSize::Single(Dimension::Length(20.0)),
            TrackSize::MinMax(Dimension::Length(10.0), Dimension::Fr(1.0)),
        ]))
        .width(100)
        .height(30);
    let (tree, kids) = compute(parent, vec![Style::default(); 2], 100.0, 30.0);
    assert_eq!(tree.layout(kids[0]).unwrap().size.width, 20.0);
    assert_eq!(tree.layout(kids[1]).unwrap().size.width, 80.0);
}

/// Explicit placement: `grid_col(Line(2))` / `grid_col(Span(2))`.
#[test]
fn grid_explicit_placement_and_span() {
    let tracks = || {
        TrackList::new(vec![
            TrackSize::Single(Dimension::Fr(1.0)),
            TrackSize::Single(Dimension::Fr(1.0)),
            TrackSize::Single(Dimension::Fr(1.0)),
        ])
    };

    let parent = Style::default().grid().grid_cols(tracks()).width(90).height(30);
    let placed = Style::default().grid_col(GridLine::Line(2));
    let (tree, kids) = compute(parent, vec![placed], 90.0, 30.0);
    assert_eq!(tree.layout(kids[0]).unwrap().location.x, 30.0);

    let parent = Style::default().grid().grid_cols(tracks()).width(90).height(30);
    let spanned = Style::default().grid_col(GridLine::Span(2));
    let (tree, kids) = compute(parent, vec![spanned], 90.0, 30.0);
    assert_eq!(tree.layout(kids[0]).unwrap().size.width, 60.0);
}

/// `grid_auto_flow: Column` fills columns first.
#[test]
fn grid_auto_flow_column() {
    let mut parent = Style::default()
        .grid()
        .grid_rows(TrackList::new(vec![
            TrackSize::Single(Dimension::Fr(1.0)),
            TrackSize::Single(Dimension::Fr(1.0)),
        ]))
        .width(60)
        .height(40);
    parent.grid_auto_flow = kou_style::GridAutoFlow::Column;
    parent.grid_auto_columns = TrackList::new(vec![TrackSize::Single(Dimension::Length(30.0))]);

    let (tree, kids) = compute(parent, vec![Style::default(); 3], 60.0, 40.0);
    // Items 0 and 1 fill the first (implicit, 30-wide) column; item 2
    // starts the next column.
    assert_eq!(tree.layout(kids[0]).unwrap().location.y, 0.0);
    assert_eq!(tree.layout(kids[1]).unwrap().location.y, 20.0);
    assert_eq!(tree.layout(kids[2]).unwrap().location.x, 30.0);
}

// ── Gap overrides ─────────────────────────────────────────────────────

/// The `Option<Dimension>` `column_gap` / `row_gap` fields must
/// override the legacy f32 `GapSize`.
#[test]
fn column_and_row_gap_dimensions_apply() {
    let parent = Style::flex_row().column_gap(5.0).width(100).height(20);
    let child = Style::default().width(10).height(10);
    let (tree, kids) = compute(parent, vec![child.clone(), child.clone()], 100.0, 20.0);
    assert_eq!(tree.layout(kids[1]).unwrap().location.x, 15.0);

    let parent = Style::flex_col().row_gap(4.0).width(20).height(100);
    let (tree, kids) = compute(parent, vec![child.clone(), child], 20.0, 100.0);
    assert_eq!(tree.layout(kids[1]).unwrap().location.y, 14.0);
}

// ── Dimension fallbacks ───────────────────────────────────────────────

/// Unsupported units must fall back to `auto`, not collapse to a
/// zero-size box.
#[test]
fn unresolvable_units_fall_back_to_auto() {
    let style = Style::default().width(Dimension::Em(2.0));
    assert_eq!(to_taffy(&style).size.width, taffy::Dimension::auto());

    let style = Style::default().min_width(Dimension::Vw(50.0));
    assert_eq!(to_taffy(&style).min_size.width, taffy::Dimension::auto());
}

/// `calc()` over absolute px operands is evaluated at conversion time.
#[test]
fn calc_with_px_operands_evaluates() {
    let style = Style::default().width(Dimension::min(
        Dimension::Length(50.0),
        Dimension::Length(80.0),
    ));
    assert_eq!(to_taffy(&style).size.width, taffy::Dimension::length(50.0));

    let style = Style::default().width(Dimension::clamp(
        Dimension::Length(10.0),
        Dimension::Length(120.0),
        Dimension::Length(60.0),
    ));
    assert_eq!(to_taffy(&style).size.width, taffy::Dimension::length(60.0));

    // A percentage operand needs a resolution context → auto.
    let style = Style::default().width(Dimension::min(
        Dimension::Length(50.0),
        Dimension::Percent(80.0),
    ));
    assert_eq!(to_taffy(&style).size.width, taffy::Dimension::auto());
}

// ── Borders ───────────────────────────────────────────────────────────

/// `BorderStyle::None` / `Hidden` sides compute a used width of 0.
#[test]
fn border_none_and_hidden_take_no_layout_space() {
    let mut style = Style::default().border(2.0);
    style.border.top.style = kou_style::BorderStyle::None;
    style.border.left.style = kou_style::BorderStyle::Hidden;

    let border = to_taffy(&style).border;
    assert_eq!(border.top, taffy::LengthPercentage::length(0.0));
    assert_eq!(border.left, taffy::LengthPercentage::length(0.0));
    // Solid sides still reserve their width.
    assert_eq!(border.right, taffy::LengthPercentage::length(2.0));
    assert_eq!(border.bottom, taffy::LengthPercentage::length(2.0));
}
