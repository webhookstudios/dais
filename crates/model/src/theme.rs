//! Themes: colour scheme, font scheme and format scheme (the fill/line/effect "style matrix").

use dais_color::{ColorScheme, ColorTransform, Rgba, SchemeSlot};
use serde::{Deserialize, Serialize};

use crate::style::{ColorRef, Effects, Fill, Glow, Gradient, GradientShape, GradientStop, Line, Shadow};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FontSet {
    pub latin: String,
    pub ea: String,
    pub cs: String,
    /// Per-script typefaces (`a:font script="Arab" typeface="…"`), in document order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<ScriptFont>,
}

/// A theme font for one script (ISO 15924 tag, e.g. `Arab`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScriptFont {
    pub script: String,
    pub typeface: String,
}

impl FontSet {
    /// The typeface the theme gives `script` (`"Arab"`), if any.
    pub fn script(&self, script: &str) -> Option<&str> {
        self.scripts.iter().find(|f| f.script.eq_ignore_ascii_case(script) && !f.typeface.is_empty()).map(|f| f.typeface.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FontScheme {
    pub name: String,
    /// Headings.
    pub major: FontSet,
    /// Body.
    pub minor: FontSet,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FormatScheme {
    pub name: String,
    /// Subtle, moderate, intense (style index 1–3).
    pub fills: Vec<Fill>,
    pub lines: Vec<Line>,
    pub effects: Vec<Effects>,
    /// Background fills (index 1001–1003).
    pub bg_fills: Vec<Fill>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Theme {
    pub name: String,
    pub colors: ColorScheme,
    pub fonts: FontScheme,
    pub format: FormatScheme,
    /// Raw theme XML extras kept for round-trip (object defaults, extra colour lists).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_extra: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        builtin_themes().into_iter().next().unwrap_or_else(|| Theme {
            name: "Plain".into(),
            colors: ColorScheme::new("Plain", [Rgba::BLACK; 12]),
            fonts: FontScheme::default(),
            format: FormatScheme::default(),
            raw_extra: None,
        })
    }
}

impl Theme {
    /// Resolve a theme font reference (`+mj-lt`, `+mn-ea`…) to a family name.
    pub fn font(&self, name: &str) -> String {
        match name {
            "+mj-lt" => self.fonts.major.latin.clone(),
            "+mn-lt" => self.fonts.minor.latin.clone(),
            "+mj-ea" => self.fonts.major.ea.clone(),
            "+mn-ea" => self.fonts.minor.ea.clone(),
            "+mj-cs" => self.fonts.major.cs.clone(),
            "+mn-cs" => self.fonts.minor.cs.clone(),
            other => other.to_string(),
        }
    }
}

fn hex(s: &str) -> Rgba {
    Rgba::from_hex(s).unwrap_or(Rgba::BLACK)
}

fn scheme(name: &str, c: [&str; 12]) -> ColorScheme {
    ColorScheme::new(name, c.map(hex))
}

fn ph() -> ColorRef {
    ColorRef::scheme(SchemeSlot::PhClr)
}

/// Our default format scheme: flat solid fills, a soft gradient, and a gentle shadow for "intense".
pub fn default_format() -> FormatScheme {
    let grad = |a: i32, b: i32| {
        Fill::Gradient(Gradient {
            tile: [0.0; 4],
            stops: vec![
                GradientStop { pos: 0.0, color: ph().with(ColorTransform::LumMod(a)).with(ColorTransform::SatMod(103000)) },
                GradientStop { pos: 1.0, color: ph().with(ColorTransform::LumMod(b)) },
            ],
            shape: GradientShape::Linear { angle: 90.0, scaled: false },
            rotate_with_shape: true,
            flip: None,
        })
    };
    FormatScheme {
        name: "Standard".into(),
        fills: vec![Fill::solid(ph()), grad(110000, 92000), grad(105000, 80000)],
        lines: vec![Line::solid(ph(), 0.75), Line::solid(ph(), 1.0), Line::solid(ph(), 1.5)],
        effects: vec![
            Effects::default(),
            Effects::default(),
            Effects {
                outer_shadow: Some(Shadow {
                    color: ColorRef::rgb(Rgba::BLACK).with(ColorTransform::Alpha(40000)),
                    blur: 6.0,
                    dist: 3.0,
                    dir: 90.0,
                    inner: false,
                    sx: 1.0,
                    sy: 1.0,
                    kx: 0.0,
                    ky: 0.0,
                    align: "t".into(),
                    rotate_with_shape: false,
                }),
                ..Default::default()
            },
        ],
        bg_fills: vec![
            Fill::solid(ph()),
            Fill::solid(ph().with(ColorTransform::Tint(95000)).with(ColorTransform::SatMod(170000))),
            grad(102000, 85000),
        ],
    }
}

/// Design ▸ Variants: four colour variations of `t`, built from its built-in colours when it is
/// a built-in theme (so picking one variant after another doesn't drift), else from its own.
/// 1: as designed; 2 and 3: the accents rotated; 4: dark (light and dark colours swapped).
pub fn theme_variants(t: &Theme) -> Vec<ColorScheme> {
    let base = builtin_themes().into_iter().find(|b| b.name == t.name).map_or_else(|| t.colors.clone(), |b| b.colors);
    let rotate = |by: usize| {
        let mut c = base.clone();
        let accents: Vec<_> = base.colors.get(4..10).map(<[_]>::to_vec).unwrap_or_default();
        for (i, slot) in c.colors.iter_mut().skip(4).take(6).enumerate() {
            if let Some(a) = accents.get((i + by) % accents.len().max(1)) {
                *slot = *a;
            }
        }
        c
    };
    let mut dark = base.clone();
    dark.colors.swap(0, 1);
    dark.colors.swap(2, 3);
    let mut out = vec![base.clone(), rotate(1), rotate(3), dark];
    for (i, c) in out.iter_mut().enumerate().skip(1) {
        c.name = format!("{} {}", base.name, i + 1);
    }
    out
}

/// Our original built-in themes (shown in Design ▸ Themes). Colours and names are our own.
pub fn builtin_themes() -> Vec<Theme> {
    let t = |name: &str, colors: ColorScheme, major: &str, minor: &str| Theme {
        name: name.into(),
        colors,
        fonts: FontScheme {
            name: name.into(),
            major: FontSet { latin: major.into(), ..Default::default() },
            minor: FontSet { latin: minor.into(), ..Default::default() },
        },
        format: default_format(),
        raw_extra: None,
    };
    // Dais's own designs (see `designs.rs` for their art): business, education and creative.
    // A dark design swaps its dark and light colours, so text stays `tx1` on a `bg1` background.
    vec![
        // Blank presentations: white slides, no art.
        t(
            "Plain",
            scheme("Plain", ["000000", "FFFFFF", "1E2B3C", "EDEBE7", "2E6FD8", "F26B1D", "2EA36F", "8A5CD8", "D83F6B", "E3B21C", "2E6FD8", "7A5BA6"]),
            "Inter",
            "Inter",
        ),
        t(
            "Sedge",
            scheme("Sedge", ["1E2B26", "FFFFFF", "1D4A43", "F4F2EA", "247268", "C9A23A", "4C8A4A", "8FA88E", "B5603A", "5B7D9A", "247268", "6B5B95"]),
            "Young Serif",
            "Public Sans",
        ),
        t(
            "Boardroom",
            scheme(
                "Boardroom",
                ["1B2333", "FFFFFF", "14213D", "EEF1F6", "2F6FDE", "E09F3E", "3BA17C", "9B6BCC", "D1495B", "5C7A99", "2F6FDE", "9B6BCC"],
            ),
            "Montserrat",
            "Open Sans",
        ),
        t(
            "Ledger",
            scheme(
                "Ledger",
                ["2B2B2B", "FFFFFF", "3A3A3A", "F2EEE4", "2E8B57", "C9A227", "4C6A92", "B4654A", "7A7A7A", "6B8F71", "2E8B57", "4C6A92"],
            ),
            "Merriweather",
            "Lato",
        ),
        t(
            "Archive",
            scheme(
                "Archive",
                ["2B2A28", "F5EFE3", "4A3F35", "E8DFCF", "8C5A3C", "3F5E5A", "A0823C", "6E4A6B", "5C6F8A", "9A3B3B", "8C5A3C", "6E4A6B"],
            ),
            "Playfair Display",
            "Lato",
        ),
        t(
            "Summit",
            scheme(
                "Summit",
                ["F4F7FB", "0E1726", "1C2B45", "E3E9F2", "3D8BFF", "22D3EE", "A3E635", "F59E0B", "F43F5E", "8B5CF6", "7CB4FF", "B9A3FF"],
            ),
            "Inter",
            "Inter",
        ),
        t(
            "Chalkboard",
            scheme(
                "Chalkboard",
                ["F5F3EA", "21392E", "E8E4D4", "2C4A3C", "F7D774", "F28D8D", "8FD3F4", "B7E4A2", "F6B26B", "C7A6F2", "8FD3F4", "C7A6F2"],
            ),
            "Nunito Sans",
            "Nunito Sans",
        ),
        t(
            "Easel",
            scheme("Easel", ["2B3440", "FFFFFF", "1F5F8B", "EEF2F6", "2A8FBD", "E8655A", "3FA27A", "F2B43C", "7A6FC4", "5B6B7D", "2A8FBD", "7A6FC4"]),
            "Poppins",
            "Lato",
        ),
        t(
            "Homeroom",
            scheme(
                "Homeroom",
                ["1E2547", "FFFFFF", "34437E", "F3F4F9", "F06A8A", "4CC38A", "F4C542", "4FC3E0", "9B7BE0", "F28C38", "4F6BD8", "9B7BE0"],
            ),
            "Poppins",
            "Nunito Sans",
        ),
        t(
            "Crayon Box",
            scheme(
                "Crayon Box",
                ["253046", "FFFFFF", "2E3A59", "FFF7E8", "FF6B6B", "FFD166", "06D6A0", "4D96FF", "9B5DE5", "F15BB5", "4D96FF", "9B5DE5"],
            ),
            "Poppins",
            "Nunito Sans",
        ),
        t(
            "Prism",
            scheme("Prism", ["F6F2FF", "120F24", "231E40", "E9E3FF", "FF4FA3", "32D6FF", "8A5CFF", "FFC24B", "4BE3A0", "FF7A59", "32D6FF", "8A5CFF"]),
            "Montserrat",
            "Inter",
        ),
        t(
            "Petal",
            scheme("Petal", ["2E3A4F", "FFFFFF", "5D7393", "F5F8FC", "C77B7B", "6F8FB8", "E8AFAE", "3F5A7A", "A3B9D6", "D9A15B", "3F5A7A", "C77B7B"]),
            "Nunito Sans",
            "Lato",
        ),
        t(
            "Nebula",
            scheme(
                "Nebula",
                ["F7F2FF", "1A0B3A", "E9DDFF", "2A1458", "FF3FB4", "9A3CFF", "5B7CFF", "3DDBF0", "FFC14D", "FF7A90", "FF8FD6", "B88CFF"],
            ),
            "Montserrat",
            "Inter",
        ),
        t(
            "Violet",
            scheme(
                "Violet",
                ["F4F0FF", "160C33", "DCD0FF", "24154F", "9B7BFF", "C9B6FF", "6E4BFF", "4FD1C5", "FFB86B", "FF6F91", "B9A3FF", "C9B6FF"],
            ),
            "Montserrat",
            "Lato",
        ),
    ]
}

/// Named colour schemes for Design ▸ Variants ▸ Colors.
pub fn builtin_color_schemes() -> Vec<ColorScheme> {
    let mut v: Vec<ColorScheme> = builtin_themes().into_iter().map(|t| t.colors).collect();
    v.push(scheme(
        "Grayscale",
        ["000000", "FFFFFF", "000000", "F8F8F8", "DDDDDD", "B2B2B2", "969696", "808080", "5F5F5F", "4D4D4D", "5F5F5F", "919191"],
    ));
    v.push(scheme("Ocean", ["000000", "FFFFFF", "13293D", "E8F1F2", "006494", "247BA0", "1B98E0", "6CC1E8", "13293D", "0B3954", "1B98E0", "6CC1E8"]));
    v.push(scheme(
        "Sunset",
        ["2B2118", "FFFFFF", "6F1A07", "FFF3E6", "FF9F1C", "FFBF69", "CB997E", "E76F51", "F4A261", "2A9D8F", "E76F51", "2A9D8F"],
    ));
    v.push(scheme(
        "Forest",
        ["1B1B1B", "FFFFFF", "283618", "FEFAE0", "606C38", "DDA15E", "BC6C25", "283618", "8A9A5B", "4F772D", "606C38", "BC6C25"],
    ));
    v.push(scheme("Berry", ["1F0A1D", "FFFFFF", "4A1942", "F7E8F3", "893168", "C6426E", "EB6A8F", "4A1942", "7D7ABC", "56A3A6", "893168", "56A3A6"]));
    v
}

/// Named font pairs for Design ▸ Variants ▸ Fonts.
pub fn builtin_font_schemes() -> Vec<FontScheme> {
    let f = |name: &str, major: &str, minor: &str| FontScheme {
        name: name.into(),
        major: FontSet { latin: major.into(), ..Default::default() },
        minor: FontSet { latin: minor.into(), ..Default::default() },
    };
    vec![
        f("Inter", "Inter", "Inter"),
        f("Classic", "Merriweather", "Open Sans"),
        f("Geometric", "Montserrat", "Lato"),
        f("Editorial", "Playfair Display", "Lato"),
        f("Humanist", "Merriweather", "Open Sans"),
        f("Friendly", "Poppins", "Nunito Sans"),
        f("Neutral", "Roboto", "Roboto"),
        f("Office Compatible", "Carlito", "Carlito"),
        f("Times / Arial", "Liberation Serif", "Liberation Sans"),
    ]
}

fn shadow(blur: f64, dist: f64, alpha: i32) -> Effects {
    Effects {
        outer_shadow: Some(Shadow {
            color: ColorRef::rgb(Rgba::BLACK).with(ColorTransform::Alpha(alpha)),
            blur,
            dist,
            dir: 90.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: "b".into(),
            rotate_with_shape: false,
        }),
        ..Default::default()
    }
}

fn glow(radius: f64) -> Effects {
    Effects { glow: Some(Glow { color: ph().with(ColorTransform::Alpha(60_000)), radius }), ..Default::default() }
}

/// Named effect schemes for Design ▸ Effects. Each one replaces the theme's format scheme
/// (subtle, moderate and intense fills, lines and effects) and leaves the colour and font schemes.
pub fn builtin_format_schemes() -> Vec<FormatScheme> {
    let mut soft = default_format();
    soft.name = "Soft".into();
    soft.lines = vec![Line::solid(ph(), 0.5), Line::solid(ph(), 0.75), Line::solid(ph(), 1.0)];
    soft.effects = vec![shadow(16.0, 1.0, 18_000), shadow(12.0, 2.0, 22_000), shadow(10.0, 3.0, 28_000)];

    let mut crisp = default_format();
    crisp.name = "Crisp".into();
    crisp.fills = vec![Fill::solid(ph()), Fill::solid(ph()), Fill::solid(ph())];
    crisp.lines = vec![Line::solid(ph(), 1.0), Line::solid(ph(), 1.5), Line::solid(ph(), 2.25)];
    crisp.effects = vec![Effects::default(), Effects::default(), shadow(0.0, 2.0, 55_000)];

    let mut lift = default_format();
    lift.name = "Lift".into();
    lift.effects = vec![Effects::default(), shadow(8.0, 6.0, 28_000), shadow(12.0, 10.0, 35_000)];

    let mut glow_scheme = default_format();
    glow_scheme.name = "Glow".into();
    glow_scheme.effects = vec![Effects::default(), glow(6.0), glow(12.0)];

    let mut plain = default_format();
    plain.name = "Plain".into();
    plain.fills = vec![Fill::solid(ph()), Fill::solid(ph()), Fill::solid(ph())];
    plain.lines = vec![Line::solid(ph(), 0.75), Line::solid(ph(), 0.75), Line::solid(ph(), 0.75)];
    plain.effects = vec![Effects::default(), Effects::default(), Effects::default()];

    vec![default_format(), soft, crisp, lift, glow_scheme, plain]
}
