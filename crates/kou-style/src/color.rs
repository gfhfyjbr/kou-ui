//! `Color` — every CSS Color Module Level 4 colour space we care about,
//! plus a string parser covering the common surface area.

/// A colour value. The enum carries the original colour-space so that
/// renderers (or theme tooling) can later round-trip without forcing
/// an early conversion to sRGB.
///
/// For day-to-day work prefer the [`Color::rgb`] / [`Color::rgba`]
/// constructors and the named-colour constants (`Color::RED`, …).
#[derive(Copy, Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Color {
    /// 8-bit sRGB. Always-on, the workhorse variant.
    Srgb {
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    },
    /// `hsl(h, s%, l%, a)` — `h` in degrees, `s/l` in `0..=1`, `a` in `0..=1`.
    Hsl {
        h: f32,
        s: f32,
        l: f32,
        a: f32,
    },
    /// `hwb(h, w%, b%, a)`.
    Hwb {
        h: f32,
        w: f32,
        b: f32,
        a: f32,
    },
    /// `oklch(L, C, H, a)` — `L` in `0..=1`, `C` typically `0..=0.4`, `H` in degrees.
    Oklch {
        l: f32,
        c: f32,
        h: f32,
        a: f32,
    },
    /// `oklab(L, a, b, alpha)`.
    Oklab {
        l: f32,
        a_axis: f32,
        b_axis: f32,
        alpha: f32,
    },

    /// Keyword: inherits the cascaded `color`.
    CurrentColor,
    /// Keyword: full transparency, same as `Srgb { 0, 0, 0, 0 }`.
    Transparent,

    // ── System colours (CSS Color Level 4) ──
    Canvas,
    CanvasText,
    LinkText,
    VisitedText,
    ActiveText,
    ButtonFace,
    ButtonText,
    Field,
    FieldText,
    Highlight,
    HighlightText,
}

impl Color {
    // ── Constructors ───────────────────────────────────────────────────

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::Srgb { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::Srgb { r, g, b, a }
    }

    pub fn hsl(h: f32, s: f32, l: f32) -> Self {
        Self::Hsl { h, s, l, a: 1.0 }
    }

    pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Self {
        Self::Hsl { h, s, l, a }
    }

    pub fn hwb(h: f32, w: f32, b: f32) -> Self {
        Self::Hwb { h, w, b, a: 1.0 }
    }

    pub fn oklch(l: f32, c: f32, h: f32) -> Self {
        Self::Oklch { l, c, h, a: 1.0 }
    }

    pub fn oklab(l: f32, a_axis: f32, b_axis: f32) -> Self {
        Self::Oklab {
            l,
            a_axis,
            b_axis,
            alpha: 1.0,
        }
    }

    // ── Accessors / conversions ────────────────────────────────────────

    /// Project this colour onto the 8-bit sRGB cube as `[R, G, B, A]`.
    ///
    /// `Srgb` is identity; HSL is converted analytically; non-sRGB
    /// spaces and `CurrentColor` / system colours currently fall back
    /// to opaque white. A later phase will plug in proper conversions.
    pub fn to_srgb_u8(self) -> [u8; 4] {
        match self {
            Self::Srgb { r, g, b, a } => [r, g, b, a],
            Self::Transparent => [0, 0, 0, 0],
            Self::Hsl { h, s, l, a } => {
                let (r, g, b) = hsl_to_rgb(h, s, l);
                [
                    (r * 255.0).round().clamp(0.0, 255.0) as u8,
                    (g * 255.0).round().clamp(0.0, 255.0) as u8,
                    (b * 255.0).round().clamp(0.0, 255.0) as u8,
                    (a * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            }
            // Other spaces / system colours: fall back to opaque white
            // until a real conversion pipeline lands.
            _ => [255, 255, 255, 255],
        }
    }

    pub fn red(&self) -> u8 {
        self.to_srgb_u8()[0]
    }
    pub fn green(&self) -> u8 {
        self.to_srgb_u8()[1]
    }
    pub fn blue(&self) -> u8 {
        self.to_srgb_u8()[2]
    }
    pub fn alpha(&self) -> u8 {
        self.to_srgb_u8()[3]
    }

    /// Override the alpha channel. Argument `a` is in `0..=1` and
    /// scaled to the variant's native alpha encoding (u8 for sRGB,
    /// f32 elsewhere).
    pub fn with_alpha(self, a: f32) -> Self {
        let clamped = a.clamp(0.0, 1.0);
        match self {
            Self::Srgb { r, g, b, .. } => Self::Srgb {
                r,
                g,
                b,
                a: (clamped * 255.0).round() as u8,
            },
            Self::Hsl { h, s, l, .. } => Self::Hsl {
                h,
                s,
                l,
                a: clamped,
            },
            Self::Hwb { h, w, b, .. } => Self::Hwb {
                h,
                w,
                b,
                a: clamped,
            },
            Self::Oklch { l, c, h, .. } => Self::Oklch {
                l,
                c,
                h,
                a: clamped,
            },
            Self::Oklab {
                l, a_axis, b_axis, ..
            } => Self::Oklab {
                l,
                a_axis,
                b_axis,
                alpha: clamped,
            },
            Self::Transparent => Self::Srgb {
                r: 0,
                g: 0,
                b: 0,
                a: (clamped * 255.0).round() as u8,
            },
            other => other,
        }
    }

    /// Approximate the colour in Oklch. Currently a placeholder that
    /// returns `self` unchanged — real sRGB→Oklch math is deferred.
    pub fn to_oklch(self) -> Self {
        self
    }

    /// Increase perceptual lightness by `amount` (`0..=1`). Cheap
    /// approximation in sRGB until a proper Oklch pipeline lands:
    /// scales every channel toward white.
    pub fn lighten(self, amount: f32) -> Self {
        let [r, g, b, a] = self.to_srgb_u8();
        let mix = amount.clamp(0.0, 1.0);
        let r = (r as f32 + (255.0 - r as f32) * mix).round() as u8;
        let g = (g as f32 + (255.0 - g as f32) * mix).round() as u8;
        let b = (b as f32 + (255.0 - b as f32) * mix).round() as u8;
        Self::Srgb { r, g, b, a }
    }

    /// Inverse of [`Color::lighten`]: drag every channel toward black.
    pub fn darken(self, amount: f32) -> Self {
        let [r, g, b, a] = self.to_srgb_u8();
        let mix = (1.0 - amount.clamp(0.0, 1.0)).max(0.0);
        let r = (r as f32 * mix).round() as u8;
        let g = (g as f32 * mix).round() as u8;
        let b = (b as f32 * mix).round() as u8;
        Self::Srgb { r, g, b, a }
    }
}

/// Parse a CSS colour string — the same subset `parse_color` supports.
/// Enables `"tomato".parse::<Color>()`.
impl std::str::FromStr for Color {
    type Err = ParseColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_color(s)
    }
}

impl Color {
    // ── Core constants (the original surface area) ─────────────────────
    pub const TRANSPARENT: Self = Self::Transparent;
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const GREEN: Self = Self::rgb(0, 128, 0);
    pub const BLUE: Self = Self::rgb(0, 0, 255);

    // ── CSS Color Module Level 4 — named colours ───────────────────────
    pub const ALICE_BLUE: Self = Self::rgb(240, 248, 255);
    pub const ANTIQUE_WHITE: Self = Self::rgb(250, 235, 215);
    pub const AQUA: Self = Self::rgb(0, 255, 255);
    pub const AQUAMARINE: Self = Self::rgb(127, 255, 212);
    pub const AZURE: Self = Self::rgb(240, 255, 255);
    pub const BEIGE: Self = Self::rgb(245, 245, 220);
    pub const BISQUE: Self = Self::rgb(255, 228, 196);
    pub const BLANCHED_ALMOND: Self = Self::rgb(255, 235, 205);
    pub const BLUE_VIOLET: Self = Self::rgb(138, 43, 226);
    pub const BROWN: Self = Self::rgb(165, 42, 42);
    pub const BURLY_WOOD: Self = Self::rgb(222, 184, 135);
    pub const CADET_BLUE: Self = Self::rgb(95, 158, 160);
    pub const CHARTREUSE: Self = Self::rgb(127, 255, 0);
    pub const CHOCOLATE: Self = Self::rgb(210, 105, 30);
    pub const CORAL: Self = Self::rgb(255, 127, 80);
    pub const CORNFLOWER_BLUE: Self = Self::rgb(100, 149, 237);
    pub const CORNSILK: Self = Self::rgb(255, 248, 220);
    pub const CRIMSON: Self = Self::rgb(220, 20, 60);
    pub const CYAN: Self = Self::rgb(0, 255, 255);
    pub const DARK_BLUE: Self = Self::rgb(0, 0, 139);
    pub const DARK_CYAN: Self = Self::rgb(0, 139, 139);
    pub const DARK_GOLDENROD: Self = Self::rgb(184, 134, 11);
    pub const DARK_GRAY: Self = Self::rgb(169, 169, 169);
    pub const DARK_GREY: Self = Self::DARK_GRAY;
    pub const DARK_GREEN: Self = Self::rgb(0, 100, 0);
    pub const DARK_KHAKI: Self = Self::rgb(189, 183, 107);
    pub const DARK_MAGENTA: Self = Self::rgb(139, 0, 139);
    pub const DARK_OLIVE_GREEN: Self = Self::rgb(85, 107, 47);
    pub const DARK_ORANGE: Self = Self::rgb(255, 140, 0);
    pub const DARK_ORCHID: Self = Self::rgb(153, 50, 204);
    pub const DARK_RED: Self = Self::rgb(139, 0, 0);
    pub const DARK_SALMON: Self = Self::rgb(233, 150, 122);
    pub const DARK_SEA_GREEN: Self = Self::rgb(143, 188, 143);
    pub const DARK_SLATE_BLUE: Self = Self::rgb(72, 61, 139);
    pub const DARK_SLATE_GRAY: Self = Self::rgb(47, 79, 79);
    pub const DARK_SLATE_GREY: Self = Self::DARK_SLATE_GRAY;
    pub const DARK_TURQUOISE: Self = Self::rgb(0, 206, 209);
    pub const DARK_VIOLET: Self = Self::rgb(148, 0, 211);
    pub const DEEP_PINK: Self = Self::rgb(255, 20, 147);
    pub const DEEP_SKY_BLUE: Self = Self::rgb(0, 191, 255);
    pub const DIM_GRAY: Self = Self::rgb(105, 105, 105);
    pub const DIM_GREY: Self = Self::DIM_GRAY;
    pub const DODGER_BLUE: Self = Self::rgb(30, 144, 255);
    pub const FIREBRICK: Self = Self::rgb(178, 34, 34);
    pub const FLORAL_WHITE: Self = Self::rgb(255, 250, 240);
    pub const FOREST_GREEN: Self = Self::rgb(34, 139, 34);
    pub const FUCHSIA: Self = Self::rgb(255, 0, 255);
    pub const GAINSBORO: Self = Self::rgb(220, 220, 220);
    pub const GHOST_WHITE: Self = Self::rgb(248, 248, 255);
    pub const GOLD: Self = Self::rgb(255, 215, 0);
    pub const GOLDENROD: Self = Self::rgb(218, 165, 32);
    pub const GRAY: Self = Self::rgb(128, 128, 128);
    pub const GREY: Self = Self::GRAY;
    pub const GREEN_YELLOW: Self = Self::rgb(173, 255, 47);
    pub const HONEYDEW: Self = Self::rgb(240, 255, 240);
    pub const HOT_PINK: Self = Self::rgb(255, 105, 180);
    pub const INDIAN_RED: Self = Self::rgb(205, 92, 92);
    pub const INDIGO: Self = Self::rgb(75, 0, 130);
    pub const IVORY: Self = Self::rgb(255, 255, 240);
    pub const KHAKI: Self = Self::rgb(240, 230, 140);
    pub const LAVENDER: Self = Self::rgb(230, 230, 250);
    pub const LAVENDER_BLUSH: Self = Self::rgb(255, 240, 245);
    pub const LAWN_GREEN: Self = Self::rgb(124, 252, 0);
    pub const LEMON_CHIFFON: Self = Self::rgb(255, 250, 205);
    pub const LIGHT_BLUE: Self = Self::rgb(173, 216, 230);
    pub const LIGHT_CORAL: Self = Self::rgb(240, 128, 128);
    pub const LIGHT_CYAN: Self = Self::rgb(224, 255, 255);
    pub const LIGHT_GOLDENROD_YELLOW: Self = Self::rgb(250, 250, 210);
    pub const LIGHT_GRAY: Self = Self::rgb(211, 211, 211);
    pub const LIGHT_GREY: Self = Self::LIGHT_GRAY;
    pub const LIGHT_GREEN: Self = Self::rgb(144, 238, 144);
    pub const LIGHT_PINK: Self = Self::rgb(255, 182, 193);
    pub const LIGHT_SALMON: Self = Self::rgb(255, 160, 122);
    pub const LIGHT_SEA_GREEN: Self = Self::rgb(32, 178, 170);
    pub const LIGHT_SKY_BLUE: Self = Self::rgb(135, 206, 250);
    pub const LIGHT_SLATE_GRAY: Self = Self::rgb(119, 136, 153);
    pub const LIGHT_SLATE_GREY: Self = Self::LIGHT_SLATE_GRAY;
    pub const LIGHT_STEEL_BLUE: Self = Self::rgb(176, 196, 222);
    pub const LIGHT_YELLOW: Self = Self::rgb(255, 255, 224);
    pub const LIME: Self = Self::rgb(0, 255, 0);
    pub const LIME_GREEN: Self = Self::rgb(50, 205, 50);
    pub const LINEN: Self = Self::rgb(250, 240, 230);
    pub const MAGENTA: Self = Self::rgb(255, 0, 255);
    pub const MAROON: Self = Self::rgb(128, 0, 0);
    pub const MEDIUM_AQUAMARINE: Self = Self::rgb(102, 205, 170);
    pub const MEDIUM_BLUE: Self = Self::rgb(0, 0, 205);
    pub const MEDIUM_ORCHID: Self = Self::rgb(186, 85, 211);
    pub const MEDIUM_PURPLE: Self = Self::rgb(147, 112, 219);
    pub const MEDIUM_SEA_GREEN: Self = Self::rgb(60, 179, 113);
    pub const MEDIUM_SLATE_BLUE: Self = Self::rgb(123, 104, 238);
    pub const MEDIUM_SPRING_GREEN: Self = Self::rgb(0, 250, 154);
    pub const MEDIUM_TURQUOISE: Self = Self::rgb(72, 209, 204);
    pub const MEDIUM_VIOLET_RED: Self = Self::rgb(199, 21, 133);
    pub const MIDNIGHT_BLUE: Self = Self::rgb(25, 25, 112);
    pub const MINT_CREAM: Self = Self::rgb(245, 255, 250);
    pub const MISTY_ROSE: Self = Self::rgb(255, 228, 225);
    pub const MOCCASIN: Self = Self::rgb(255, 228, 181);
    pub const NAVAJO_WHITE: Self = Self::rgb(255, 222, 173);
    pub const NAVY: Self = Self::rgb(0, 0, 128);
    pub const OLD_LACE: Self = Self::rgb(253, 245, 230);
    pub const OLIVE: Self = Self::rgb(128, 128, 0);
    pub const OLIVE_DRAB: Self = Self::rgb(107, 142, 35);
    pub const ORANGE: Self = Self::rgb(255, 165, 0);
    pub const ORANGE_RED: Self = Self::rgb(255, 69, 0);
    pub const ORCHID: Self = Self::rgb(218, 112, 214);
    pub const PALE_GOLDENROD: Self = Self::rgb(238, 232, 170);
    pub const PALE_GREEN: Self = Self::rgb(152, 251, 152);
    pub const PALE_TURQUOISE: Self = Self::rgb(175, 238, 238);
    pub const PALE_VIOLET_RED: Self = Self::rgb(219, 112, 147);
    pub const PAPAYA_WHIP: Self = Self::rgb(255, 239, 213);
    pub const PEACH_PUFF: Self = Self::rgb(255, 218, 185);
    pub const PERU: Self = Self::rgb(205, 133, 63);
    pub const PINK: Self = Self::rgb(255, 192, 203);
    pub const PLUM: Self = Self::rgb(221, 160, 221);
    pub const POWDER_BLUE: Self = Self::rgb(176, 224, 230);
    pub const PURPLE: Self = Self::rgb(128, 0, 128);
    pub const REBECCA_PURPLE: Self = Self::rgb(102, 51, 153);
    pub const ROSY_BROWN: Self = Self::rgb(188, 143, 143);
    pub const ROYAL_BLUE: Self = Self::rgb(65, 105, 225);
    pub const SADDLE_BROWN: Self = Self::rgb(139, 69, 19);
    pub const SALMON: Self = Self::rgb(250, 128, 114);
    pub const SANDY_BROWN: Self = Self::rgb(244, 164, 96);
    pub const SEA_GREEN: Self = Self::rgb(46, 139, 87);
    pub const SEASHELL: Self = Self::rgb(255, 245, 238);
    pub const SIENNA: Self = Self::rgb(160, 82, 45);
    pub const SILVER: Self = Self::rgb(192, 192, 192);
    pub const SKY_BLUE: Self = Self::rgb(135, 206, 235);
    pub const SLATE_BLUE: Self = Self::rgb(106, 90, 205);
    pub const SLATE_GRAY: Self = Self::rgb(112, 128, 144);
    pub const SLATE_GREY: Self = Self::SLATE_GRAY;
    pub const SNOW: Self = Self::rgb(255, 250, 250);
    pub const SPRING_GREEN: Self = Self::rgb(0, 255, 127);
    pub const STEEL_BLUE: Self = Self::rgb(70, 130, 180);
    pub const TAN: Self = Self::rgb(210, 180, 140);
    pub const TEAL: Self = Self::rgb(0, 128, 128);
    pub const THISTLE: Self = Self::rgb(216, 191, 216);
    pub const TOMATO: Self = Self::rgb(255, 99, 71);
    pub const TURQUOISE: Self = Self::rgb(64, 224, 208);
    pub const VIOLET: Self = Self::rgb(238, 130, 238);
    pub const WHEAT: Self = Self::rgb(245, 222, 179);
    pub const WHITE_SMOKE: Self = Self::rgb(245, 245, 245);
    pub const YELLOW: Self = Self::rgb(255, 255, 0);
    pub const YELLOW_GREEN: Self = Self::rgb(154, 205, 50);
}

// ── HSL → sRGB ────────────────────────────────────────────────────────

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    (
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    )
}

fn hue_to_rgb(p: f32, q: f32, t: f32) -> f32 {
    // Callers pass t in [-1/3, 4/3), but wrap with rem_euclid so an
    // out-of-range hue can't silently skip the normalisation.
    let t = t.rem_euclid(1.0);
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

// ── Parser ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ParseColorError {
    pub message: String,
}

impl std::fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "parse color: {}", self.message)
    }
}

impl std::error::Error for ParseColorError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ParseColorError> {
    Err(ParseColorError {
        message: msg.into(),
    })
}

fn parse_color(input: &str) -> Result<Color, ParseColorError> {
    let s = input.trim();
    if s.is_empty() {
        return err("empty input");
    }
    if let Some(rest) = s.strip_prefix('#') {
        return parse_hex(rest);
    }
    if s.eq_ignore_ascii_case("transparent") {
        return Ok(Color::Transparent);
    }
    if s.eq_ignore_ascii_case("currentcolor") {
        return Ok(Color::CurrentColor);
    }
    // Functional notations are case-insensitive in CSS.
    let lower = s.to_ascii_lowercase();
    if let Some(args) = strip_func(&lower, "rgb").or_else(|| strip_func(&lower, "rgba")) {
        return parse_rgb_args(&args);
    }
    if let Some(args) = strip_func(&lower, "hsl").or_else(|| strip_func(&lower, "hsla")) {
        return parse_hsl_args(&args);
    }
    if let Some(args) = strip_func(&lower, "hwb") {
        return parse_hwb_args(&args);
    }
    if let Some(args) = strip_func(&lower, "oklch") {
        return parse_oklch_args(&args);
    }
    if let Some(args) = strip_func(&lower, "oklab") {
        return parse_oklab_args(&args);
    }
    if let Some(c) = named(&lower) {
        return Ok(c);
    }
    err(format!("unrecognised colour `{input}`"))
}

fn strip_func(s: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}(");
    let rest = s.strip_prefix(&prefix)?;
    let inner = rest.strip_suffix(')')?;
    Some(inner.to_string())
}

fn parse_hex(rest: &str) -> Result<Color, ParseColorError> {
    // `u8::from_str_radix` happily accepts a leading `+`, so e.g.
    // `#+1+2+3` would sneak through the pair parser — reject anything
    // that isn't a plain hex digit up front.
    if !rest.chars().all(|c| c.is_ascii_hexdigit()) {
        return err(format!("invalid hex digit in `#{rest}`"));
    }
    let chars: Vec<char> = rest.chars().collect();
    let pair = |a: char, b: char| -> Result<u8, ParseColorError> {
        u8::from_str_radix(&format!("{a}{b}"), 16).map_err(|_| ParseColorError {
            message: format!("bad hex pair `{a}{b}`"),
        })
    };
    let dup = |c: char| -> Result<u8, ParseColorError> { pair(c, c) };
    match chars.len() {
        3 => Ok(Color::Srgb {
            r: dup(chars[0])?,
            g: dup(chars[1])?,
            b: dup(chars[2])?,
            a: 255,
        }),
        4 => Ok(Color::Srgb {
            r: dup(chars[0])?,
            g: dup(chars[1])?,
            b: dup(chars[2])?,
            a: dup(chars[3])?,
        }),
        6 => Ok(Color::Srgb {
            r: pair(chars[0], chars[1])?,
            g: pair(chars[2], chars[3])?,
            b: pair(chars[4], chars[5])?,
            a: 255,
        }),
        8 => Ok(Color::Srgb {
            r: pair(chars[0], chars[1])?,
            g: pair(chars[2], chars[3])?,
            b: pair(chars[4], chars[5])?,
            a: pair(chars[6], chars[7])?,
        }),
        n => err(format!("hex colour must be 3/4/6/8 digits, got {n}")),
    }
}

/// Split a function-arg list on whitespace / commas, handling the
/// `r g b / a` slash-alpha shorthand.
fn split_args(args: &str) -> (Vec<String>, Option<String>) {
    let mut alpha = None;
    let body = if let Some((head, tail)) = args.split_once('/') {
        alpha = Some(tail.trim().to_string());
        head
    } else {
        args
    };
    let pieces = body
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    (pieces, alpha)
}

fn parse_number(s: &str) -> Result<f32, ParseColorError> {
    s.trim().parse::<f32>().map_err(|_| ParseColorError {
        message: format!("bad number `{s}`"),
    })
}

fn parse_percent_or_byte(s: &str, scale: f32) -> Result<f32, ParseColorError> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        Ok(parse_number(p)? / 100.0 * scale)
    } else {
        parse_number(s)
    }
}

fn parse_alpha(s: &str) -> Result<f32, ParseColorError> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        Ok(parse_number(p)? / 100.0)
    } else {
        parse_number(s)
    }
}

fn parse_rgb_args(args: &str) -> Result<Color, ParseColorError> {
    let (pieces, slash_alpha) = split_args(args);
    if pieces.len() != 3 && pieces.len() != 4 {
        return err(format!("rgb expects 3 or 4 args, got {}", pieces.len()));
    }
    let r = parse_percent_or_byte(&pieces[0], 255.0)?;
    let g = parse_percent_or_byte(&pieces[1], 255.0)?;
    let b = parse_percent_or_byte(&pieces[2], 255.0)?;
    let a = if let Some(s) = slash_alpha {
        parse_alpha(&s)?
    } else if pieces.len() == 4 {
        parse_alpha(&pieces[3])?
    } else {
        1.0
    };
    Ok(Color::Srgb {
        r: r.round().clamp(0.0, 255.0) as u8,
        g: g.round().clamp(0.0, 255.0) as u8,
        b: b.round().clamp(0.0, 255.0) as u8,
        a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    })
}

fn parse_angle(s: &str) -> Result<f32, ParseColorError> {
    let s = s.trim();
    let strip = |suffix: &str| s.strip_suffix(suffix);
    if let Some(v) = strip("deg") {
        parse_number(v)
    // `grad` must be tried before `rad`: "133grad" also ends in "rad"
    // and would otherwise be misparsed as the number "133g".
    } else if let Some(v) = strip("grad") {
        Ok(parse_number(v)? * 360.0 / 400.0)
    } else if let Some(v) = strip("rad") {
        Ok(parse_number(v)?.to_degrees())
    } else if let Some(v) = strip("turn") {
        Ok(parse_number(v)? * 360.0)
    } else {
        parse_number(s)
    }
}

/// Parse a percentage component that lands in `0..=1` — with or
/// without the `%` sign. Modern CSS allows `hsl(120 50 50)` where the
/// unitless `50` still means 50%, so both spellings scale by 1/100.
fn parse_percent_unit(s: &str) -> Result<f32, ParseColorError> {
    let s = s.trim();
    let v = match s.strip_suffix('%') {
        Some(p) => parse_number(p)?,
        None => parse_number(s)?,
    };
    Ok((v / 100.0).clamp(0.0, 1.0))
}

fn parse_hsl_args(args: &str) -> Result<Color, ParseColorError> {
    let (pieces, slash_alpha) = split_args(args);
    if pieces.len() != 3 && pieces.len() != 4 {
        return err(format!("hsl expects 3 or 4 args, got {}", pieces.len()));
    }
    let h = parse_angle(&pieces[0])?;
    let s = parse_percent_unit(&pieces[1])?;
    let l = parse_percent_unit(&pieces[2])?;
    let a = if let Some(s) = slash_alpha {
        parse_alpha(&s)?
    } else if pieces.len() == 4 {
        parse_alpha(&pieces[3])?
    } else {
        1.0
    };
    Ok(Color::Hsl { h, s, l, a })
}

fn parse_hwb_args(args: &str) -> Result<Color, ParseColorError> {
    let (pieces, slash_alpha) = split_args(args);
    if pieces.len() != 3 && pieces.len() != 4 {
        return err(format!("hwb expects 3 or 4 args, got {}", pieces.len()));
    }
    let h = parse_angle(&pieces[0])?;
    let w = parse_percent_unit(&pieces[1])?;
    let b = parse_percent_unit(&pieces[2])?;
    let a = if let Some(s) = slash_alpha {
        parse_alpha(&s)?
    } else if pieces.len() == 4 {
        parse_alpha(&pieces[3])?
    } else {
        1.0
    };
    Ok(Color::Hwb { h, w, b, a })
}

fn parse_oklch_args(args: &str) -> Result<Color, ParseColorError> {
    let (pieces, slash_alpha) = split_args(args);
    if pieces.len() != 3 && pieces.len() != 4 {
        return err(format!("oklch expects 3 or 4 args, got {}", pieces.len()));
    }
    let l = parse_percent_or_byte(&pieces[0], 1.0)?;
    let c = parse_number(&pieces[1])?;
    let h = parse_angle(&pieces[2])?;
    let a = if let Some(s) = slash_alpha {
        parse_alpha(&s)?
    } else if pieces.len() == 4 {
        parse_alpha(&pieces[3])?
    } else {
        1.0
    };
    Ok(Color::Oklch { l, c, h, a })
}

fn parse_oklab_args(args: &str) -> Result<Color, ParseColorError> {
    let (pieces, slash_alpha) = split_args(args);
    if pieces.len() != 3 && pieces.len() != 4 {
        return err(format!("oklab expects 3 or 4 args, got {}", pieces.len()));
    }
    let l = parse_percent_or_byte(&pieces[0], 1.0)?;
    let a_axis = parse_number(&pieces[1])?;
    let b_axis = parse_number(&pieces[2])?;
    let alpha = if let Some(s) = slash_alpha {
        parse_alpha(&s)?
    } else if pieces.len() == 4 {
        parse_alpha(&pieces[3])?
    } else {
        1.0
    };
    Ok(Color::Oklab {
        l,
        a_axis,
        b_axis,
        alpha,
    })
}

fn named(name: &str) -> Option<Color> {
    // CSS named colours — comparing against the lowercased input. The
    // constants on `Color` use Rust-style `SNAKE_CASE` for readability;
    // this table is the wire-style spelling.
    Some(match name {
        "aliceblue" => Color::ALICE_BLUE,
        "antiquewhite" => Color::ANTIQUE_WHITE,
        "aqua" => Color::AQUA,
        "aquamarine" => Color::AQUAMARINE,
        "azure" => Color::AZURE,
        "beige" => Color::BEIGE,
        "bisque" => Color::BISQUE,
        "black" => Color::BLACK,
        "blanchedalmond" => Color::BLANCHED_ALMOND,
        "blue" => Color::BLUE,
        "blueviolet" => Color::BLUE_VIOLET,
        "brown" => Color::BROWN,
        "burlywood" => Color::BURLY_WOOD,
        "cadetblue" => Color::CADET_BLUE,
        "chartreuse" => Color::CHARTREUSE,
        "chocolate" => Color::CHOCOLATE,
        "coral" => Color::CORAL,
        "cornflowerblue" => Color::CORNFLOWER_BLUE,
        "cornsilk" => Color::CORNSILK,
        "crimson" => Color::CRIMSON,
        "cyan" => Color::CYAN,
        "darkblue" => Color::DARK_BLUE,
        "darkcyan" => Color::DARK_CYAN,
        "darkgoldenrod" => Color::DARK_GOLDENROD,
        "darkgray" | "darkgrey" => Color::DARK_GRAY,
        "darkgreen" => Color::DARK_GREEN,
        "darkkhaki" => Color::DARK_KHAKI,
        "darkmagenta" => Color::DARK_MAGENTA,
        "darkolivegreen" => Color::DARK_OLIVE_GREEN,
        "darkorange" => Color::DARK_ORANGE,
        "darkorchid" => Color::DARK_ORCHID,
        "darkred" => Color::DARK_RED,
        "darksalmon" => Color::DARK_SALMON,
        "darkseagreen" => Color::DARK_SEA_GREEN,
        "darkslateblue" => Color::DARK_SLATE_BLUE,
        "darkslategray" | "darkslategrey" => Color::DARK_SLATE_GRAY,
        "darkturquoise" => Color::DARK_TURQUOISE,
        "darkviolet" => Color::DARK_VIOLET,
        "deeppink" => Color::DEEP_PINK,
        "deepskyblue" => Color::DEEP_SKY_BLUE,
        "dimgray" | "dimgrey" => Color::DIM_GRAY,
        "dodgerblue" => Color::DODGER_BLUE,
        "firebrick" => Color::FIREBRICK,
        "floralwhite" => Color::FLORAL_WHITE,
        "forestgreen" => Color::FOREST_GREEN,
        "fuchsia" => Color::FUCHSIA,
        "gainsboro" => Color::GAINSBORO,
        "ghostwhite" => Color::GHOST_WHITE,
        "gold" => Color::GOLD,
        "goldenrod" => Color::GOLDENROD,
        "gray" | "grey" => Color::GRAY,
        "green" => Color::GREEN,
        "greenyellow" => Color::GREEN_YELLOW,
        "honeydew" => Color::HONEYDEW,
        "hotpink" => Color::HOT_PINK,
        "indianred" => Color::INDIAN_RED,
        "indigo" => Color::INDIGO,
        "ivory" => Color::IVORY,
        "khaki" => Color::KHAKI,
        "lavender" => Color::LAVENDER,
        "lavenderblush" => Color::LAVENDER_BLUSH,
        "lawngreen" => Color::LAWN_GREEN,
        "lemonchiffon" => Color::LEMON_CHIFFON,
        "lightblue" => Color::LIGHT_BLUE,
        "lightcoral" => Color::LIGHT_CORAL,
        "lightcyan" => Color::LIGHT_CYAN,
        "lightgoldenrodyellow" => Color::LIGHT_GOLDENROD_YELLOW,
        "lightgray" | "lightgrey" => Color::LIGHT_GRAY,
        "lightgreen" => Color::LIGHT_GREEN,
        "lightpink" => Color::LIGHT_PINK,
        "lightsalmon" => Color::LIGHT_SALMON,
        "lightseagreen" => Color::LIGHT_SEA_GREEN,
        "lightskyblue" => Color::LIGHT_SKY_BLUE,
        "lightslategray" | "lightslategrey" => Color::LIGHT_SLATE_GRAY,
        "lightsteelblue" => Color::LIGHT_STEEL_BLUE,
        "lightyellow" => Color::LIGHT_YELLOW,
        "lime" => Color::LIME,
        "limegreen" => Color::LIME_GREEN,
        "linen" => Color::LINEN,
        "magenta" => Color::MAGENTA,
        "maroon" => Color::MAROON,
        "mediumaquamarine" => Color::MEDIUM_AQUAMARINE,
        "mediumblue" => Color::MEDIUM_BLUE,
        "mediumorchid" => Color::MEDIUM_ORCHID,
        "mediumpurple" => Color::MEDIUM_PURPLE,
        "mediumseagreen" => Color::MEDIUM_SEA_GREEN,
        "mediumslateblue" => Color::MEDIUM_SLATE_BLUE,
        "mediumspringgreen" => Color::MEDIUM_SPRING_GREEN,
        "mediumturquoise" => Color::MEDIUM_TURQUOISE,
        "mediumvioletred" => Color::MEDIUM_VIOLET_RED,
        "midnightblue" => Color::MIDNIGHT_BLUE,
        "mintcream" => Color::MINT_CREAM,
        "mistyrose" => Color::MISTY_ROSE,
        "moccasin" => Color::MOCCASIN,
        "navajowhite" => Color::NAVAJO_WHITE,
        "navy" => Color::NAVY,
        "oldlace" => Color::OLD_LACE,
        "olive" => Color::OLIVE,
        "olivedrab" => Color::OLIVE_DRAB,
        "orange" => Color::ORANGE,
        "orangered" => Color::ORANGE_RED,
        "orchid" => Color::ORCHID,
        "palegoldenrod" => Color::PALE_GOLDENROD,
        "palegreen" => Color::PALE_GREEN,
        "paleturquoise" => Color::PALE_TURQUOISE,
        "palevioletred" => Color::PALE_VIOLET_RED,
        "papayawhip" => Color::PAPAYA_WHIP,
        "peachpuff" => Color::PEACH_PUFF,
        "peru" => Color::PERU,
        "pink" => Color::PINK,
        "plum" => Color::PLUM,
        "powderblue" => Color::POWDER_BLUE,
        "purple" => Color::PURPLE,
        "rebeccapurple" => Color::REBECCA_PURPLE,
        "red" => Color::RED,
        "rosybrown" => Color::ROSY_BROWN,
        "royalblue" => Color::ROYAL_BLUE,
        "saddlebrown" => Color::SADDLE_BROWN,
        "salmon" => Color::SALMON,
        "sandybrown" => Color::SANDY_BROWN,
        "seagreen" => Color::SEA_GREEN,
        "seashell" => Color::SEASHELL,
        "sienna" => Color::SIENNA,
        "silver" => Color::SILVER,
        "skyblue" => Color::SKY_BLUE,
        "slateblue" => Color::SLATE_BLUE,
        "slategray" | "slategrey" => Color::SLATE_GRAY,
        "snow" => Color::SNOW,
        "springgreen" => Color::SPRING_GREEN,
        "steelblue" => Color::STEEL_BLUE,
        "tan" => Color::TAN,
        "teal" => Color::TEAL,
        "thistle" => Color::THISTLE,
        "tomato" => Color::TOMATO,
        "turquoise" => Color::TURQUOISE,
        "violet" => Color::VIOLET,
        "wheat" => Color::WHEAT,
        "white" => Color::WHITE,
        "whitesmoke" => Color::WHITE_SMOKE,
        "yellow" => Color::YELLOW,
        "yellowgreen" => Color::YELLOW_GREEN,
        _ => return None,
    })
}
