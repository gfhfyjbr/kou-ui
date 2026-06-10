//! Regression tests for the colour parser and `Edges` helpers.

use kou_style::{Color, Dimension, DimensionAuto, Edges};

// ── hsl() ─────────────────────────────────────────────────────────────

/// Modern unitless syntax: `hsl(120 50 50)` means s=50%, l=50% — the
/// parser must scale into the `0..=1` contract of `Color::Hsl`, not
/// store raw 50.0 (which clamped to white).
#[test]
fn hsl_unitless_saturation_lightness_scaled() {
    let c: Color = "hsl(120 50 50)".parse().unwrap();
    assert_eq!(c.to_srgb_u8(), [64, 191, 64, 255]);
}

#[test]
fn hsl_unitless_matches_percent_form() {
    let unitless: Color = "hsl(120 50 50)".parse().unwrap();
    let percent: Color = "hsl(120 50% 50%)".parse().unwrap();
    assert_eq!(unitless, percent);
}

#[test]
fn hsl_unitless_clamped_to_unit_range() {
    let c: Color = "hsl(0 250 150)".parse().unwrap();
    match c {
        Color::Hsl { s, l, .. } => {
            assert_eq!(s, 1.0);
            assert_eq!(l, 1.0);
        }
        other => panic!("expected Hsl, got {other:?}"),
    }
}

// ── angles ────────────────────────────────────────────────────────────

/// `grad` must be matched before `rad`: "133grad" also ends in "rad"
/// and used to fail as the bad number "133g".
#[test]
fn angle_grad_suffix_parses() {
    let c: Color = "hsl(133grad 100% 50%)".parse().unwrap();
    match c {
        Color::Hsl { h, .. } => assert!((h - 119.7).abs() < 1e-3, "h = {h}"),
        other => panic!("expected Hsl, got {other:?}"),
    }
}

#[test]
fn angle_rad_and_turn_still_parse() {
    let rad: Color = "hsl(3.14159265rad 100% 50%)".parse().unwrap();
    match rad {
        Color::Hsl { h, .. } => assert!((h - 180.0).abs() < 1e-3, "h = {h}"),
        other => panic!("expected Hsl, got {other:?}"),
    }
    let turn: Color = "hsl(0.5turn 100% 50%)".parse().unwrap();
    match turn {
        Color::Hsl { h, .. } => assert!((h - 180.0).abs() < 1e-3, "h = {h}"),
        other => panic!("expected Hsl, got {other:?}"),
    }
}

// ── hex ───────────────────────────────────────────────────────────────

/// `u8::from_str_radix` accepts a leading `+`; the hex parser must not.
#[test]
fn hex_rejects_plus_signs() {
    assert!("#+1+2+3".parse::<Color>().is_err());
    assert!("#+12345".parse::<Color>().is_err());
}

#[test]
fn hex_still_parses_valid_forms() {
    assert_eq!("#abc".parse::<Color>().unwrap(), Color::rgb(170, 187, 204));
    assert_eq!(
        "#102030".parse::<Color>().unwrap(),
        Color::rgb(16, 32, 48)
    );
    assert_eq!(
        "#10203040".parse::<Color>().unwrap(),
        Color::rgba(16, 32, 48, 64)
    );
}

// ── hwb() ─────────────────────────────────────────────────────────────

#[test]
fn hwb_parses_percent_and_unitless() {
    let percent: Color = "hwb(120 30% 20%)".parse().unwrap();
    match percent {
        Color::Hwb { h, w, b, a } => {
            assert_eq!(h, 120.0);
            assert!((w - 0.3).abs() < 1e-6);
            assert!((b - 0.2).abs() < 1e-6);
            assert_eq!(a, 1.0);
        }
        other => panic!("expected Hwb, got {other:?}"),
    }
    let unitless: Color = "hwb(120 30 20)".parse().unwrap();
    assert_eq!(unitless, percent);
}

#[test]
fn hwb_slash_alpha() {
    let c: Color = "hwb(0 0% 0% / 50%)".parse().unwrap();
    match c {
        Color::Hwb { a, .. } => assert!((a - 0.5).abs() < 1e-6),
        other => panic!("expected Hwb, got {other:?}"),
    }
}

// ── Edges::horizontal / Edges::vertical ──────────────────────────────

/// Unset sides must be zero, not `T::default()` (= `Auto`), which for
/// margins silently auto-centered the untouched axis.
#[test]
fn edges_horizontal_fills_vertical_with_zero() {
    let e = Edges::<DimensionAuto>::horizontal(DimensionAuto::Value(Dimension::Length(5.0)));
    assert_eq!(e.left, DimensionAuto::Value(Dimension::Length(5.0)));
    assert_eq!(e.right, DimensionAuto::Value(Dimension::Length(5.0)));
    assert_eq!(e.top, DimensionAuto::Value(Dimension::Length(0.0)));
    assert_eq!(e.bottom, DimensionAuto::Value(Dimension::Length(0.0)));
}

#[test]
fn edges_vertical_fills_horizontal_with_zero() {
    let e = Edges::<Dimension>::vertical(Dimension::Length(3.0));
    assert_eq!(e.top, Dimension::Length(3.0));
    assert_eq!(e.bottom, Dimension::Length(3.0));
    assert_eq!(e.left, Dimension::Length(0.0));
    assert_eq!(e.right, Dimension::Length(0.0));
}
