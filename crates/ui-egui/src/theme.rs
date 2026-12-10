//! Design tokens (the 12 Sedge palettes, each light and dark) and fonts for the UI: Public Sans
//! for the interface, Young Serif for display headings.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    #[default]
    Light,
    Dark,
}

/// Every colour the chrome uses.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    /// Window background (title bar, tab row, side panes).
    pub chrome: Color32,
    /// The ribbon card and popovers.
    pub card: Color32,
    pub card_border: Color32,
    /// Text fields. They have no outline, so the fill alone must set them apart from the card.
    pub text_field: Color32,
    /// Canvas around the slide.
    pub canvas: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// Dais's accent (tabs underline, selected thumbnail, primary buttons).
    pub accent: Color32,
    pub accent_text: Color32,
    pub contextual: Color32,
    pub selection: Color32,
    pub handle_fill: Color32,
    pub handle_stroke: Color32,
    pub guide: Color32,
    pub caret: Color32,
    pub text_selection: Color32,
    pub field_bg: Color32,
    /// Unchecked checkbox and radio boxes and slider rails, drawn without an outline, so they
    /// must stand apart from the card and the chrome.
    pub control: Color32,
    /// [`Tokens::control`] under the pointer and pressed: a step darker each in light mode.
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub shadow: Color32,
}

/// The 12 Sedge family palettes: `(id, label, embedded JSON)`. Ids are saved in `ui.json`.
pub const SEDGE_THEMES: &[(&str, &str, &[u8])] = &[
    ("sedge", "Sedge", include_bytes!("../../../assets/themes/sedge.json")),
    ("birch", "Birch", include_bytes!("../../../assets/themes/birch.json")),
    ("blossom", "Blossom", include_bytes!("../../../assets/themes/blossom.json")),
    ("driftwood", "Driftwood", include_bytes!("../../../assets/themes/driftwood.json")),
    ("dusk", "Dusk", include_bytes!("../../../assets/themes/dusk.json")),
    ("ember", "Ember", include_bytes!("../../../assets/themes/ember.json")),
    ("lantern", "Lantern", include_bytes!("../../../assets/themes/lantern.json")),
    ("meadow", "Meadow", include_bytes!("../../../assets/themes/meadow.json")),
    ("midnight", "Midnight", include_bytes!("../../../assets/themes/midnight.json")),
    ("moss", "Moss", include_bytes!("../../../assets/themes/moss.json")),
    ("sky", "Sky", include_bytes!("../../../assets/themes/sky.json")),
    ("slate", "Slate", include_bytes!("../../../assets/themes/slate.json")),
];

/// One mode (light or dark) of a Sedge palette file; missing keys fall back to Sedge.
#[derive(Clone, Copy, Debug, Default)]
struct ModeColors {
    chrome: Option<Color32>,
    panel: Option<Color32>,
    canvas: Option<Color32>,
    sunken: Option<Color32>,
    border: Option<Color32>,
    divider: Option<Color32>,
    text: Option<Color32>,
    text_muted: Option<Color32>,
    accent: Option<Color32>,
    on_accent: Option<Color32>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Palette {
    light: ModeColors,
    dark: ModeColors,
}

fn hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

fn parse_palette(bytes: &[u8]) -> Option<Palette> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let mode = |key: &str| {
        let Some(o) = v.get(key).and_then(serde_json::Value::as_object) else { return ModeColors::default() };
        let c = |k: &str| o.get(k).and_then(serde_json::Value::as_str).and_then(hex);
        ModeColors {
            chrome: c("surface.chrome"),
            panel: c("surface.panel"),
            canvas: c("surface.canvas"),
            sunken: c("surface.sunken"),
            border: c("line.border"),
            divider: c("line.divider"),
            text: c("text.normal"),
            text_muted: c("text.muted"),
            accent: c("accent.solid"),
            on_accent: c("text.on_accent"),
        }
    };
    Some(Palette { light: mode("light"), dark: mode("dark") })
}

static PALETTES: std::sync::LazyLock<std::collections::HashMap<&'static str, Palette>> =
    std::sync::LazyLock::new(|| SEDGE_THEMES.iter().filter_map(|(id, _, b)| Some((*id, parse_palette(b)?))).collect());

/// `SEDGE_THEME_FILE=<palette.json>` replaces the chosen palette (colour work without rebuilding).
static ENV_PALETTE: std::sync::LazyLock<Option<Palette>> =
    std::sync::LazyLock::new(|| parse_palette(&std::fs::read(std::env::var_os("SEDGE_THEME_FILE")?).ok()?));

/// The palette the chrome is drawn in (set by [`set_palette`]). The app has one window thread;
/// tests run many apps at once, each on its own thread, so there each thread keeps its own.
#[cfg(not(test))]
static CURRENT: std::sync::RwLock<&'static str> = std::sync::RwLock::new("sedge");
#[cfg(test)]
thread_local! {
    static CURRENT_TEST: std::cell::Cell<&'static str> = const { std::cell::Cell::new("sedge") };
}

/// The canonical id for `id` (`sedge` when unknown).
pub fn palette_id(id: &str) -> &'static str {
    SEDGE_THEMES.iter().find(|(k, ..)| k.eq_ignore_ascii_case(id.trim())).map_or("sedge", |(k, ..)| *k)
}

/// Choose the palette every later [`Tokens`] is built from.
pub fn set_palette(id: &str) {
    #[cfg(test)]
    CURRENT_TEST.with(|c| c.set(palette_id(id)));
    #[cfg(not(test))]
    if let Ok(mut c) = CURRENT.write() {
        *c = palette_id(id);
    }
}

/// The palette in use.
pub fn current_palette() -> &'static str {
    #[cfg(test)]
    return CURRENT_TEST.with(std::cell::Cell::get);
    #[cfg(not(test))]
    CURRENT.read().map_or("sedge", |c| *c)
}

/// A palette's display name.
pub fn palette_label(id: &str) -> &'static str {
    SEDGE_THEMES.iter().find(|(k, ..)| *k == palette_id(id)).map_or("Sedge", |(_, l, _)| *l)
}

/// A palette's accent, for swatches.
pub fn palette_swatch(id: &str, dark: bool) -> Color32 {
    Tokens::for_palette(id, dark).accent
}

fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// WCAG contrast ratio of two colours.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `fg`, stepped towards `target` until it reads at `min` against every one of `bgs`.
fn readable(fg: Color32, target: Color32, bgs: &[Color32], min: f32) -> Color32 {
    (0..=20).map(|i| fg.lerp_to_gamma(target, i as f32 / 20.0)).find(|c| bgs.iter().all(|bg| contrast(*c, *bg) >= min)).unwrap_or(target)
}

impl Tokens {
    /// Light chrome in the current Sedge palette.
    pub fn light() -> Self {
        Self::cached(false)
    }
    /// Dark chrome in the current Sedge palette.
    pub fn dark() -> Self {
        Self::cached(true)
    }

    /// [`Tokens::for_palette`] for the current palette, built once per palette and mode: the
    /// chrome asks for its tokens many times a frame.
    fn cached(dark: bool) -> Self {
        static CACHE: std::sync::Mutex<[Option<(&'static str, Tokens)>; 2]> = std::sync::Mutex::new([None, None]);
        let id = current_palette();
        let Ok(mut cache) = CACHE.lock() else { return Self::for_palette(id, dark) };
        let slot = &mut cache[usize::from(dark)];
        match slot {
            Some((k, t)) if *k == id => *t,
            _ => {
                let t = Self::for_palette(id, dark);
                *slot = Some((id, t));
                t
            }
        }
    }
    pub fn for_brightness(b: Brightness) -> Self {
        match b {
            Brightness::Light => Self::light(),
            Brightness::Dark => Self::dark(),
        }
    }
    pub fn get(ctx: &egui::Context) -> Self {
        if ctx.global_style().visuals.dark_mode { Self::dark() } else { Self::light() }
    }

    /// The chrome in Sedge palette `id` (`SEDGE_THEME_FILE` overrides it).
    pub fn for_palette(id: &str, dark: bool) -> Self {
        let sedge = PALETTES.get("sedge").copied().unwrap_or_default();
        let pal = (*ENV_PALETTE).or_else(|| PALETTES.get(palette_id(id)).copied()).unwrap_or(sedge);
        let (m, d) = if dark { (pal.dark, sedge.dark) } else { (pal.light, sedge.light) };
        let pick = |a: Option<Color32>, b: Option<Color32>, c: Color32| a.or(b).unwrap_or(c);
        let chrome = pick(m.chrome, d.chrome, Color32::from_rgb(0xE5, 0xEA, 0xE2));
        let panel = pick(m.panel, d.panel, Color32::from_rgb(0xF8, 0xF9, 0xF5));
        let canvas = pick(m.canvas, d.canvas, Color32::from_rgb(0xD6, 0xDA, 0xD4));
        let sunken = pick(m.sunken, d.sunken, panel);
        let border = pick(m.border, d.border, Color32::from_rgb(0xC9, 0xD4, 0xCC));
        let divider = pick(m.divider, d.divider, border);
        let text = pick(m.text, d.text, Color32::from_rgb(0x1E, 0x2B, 0x26));
        let accent = pick(m.accent, d.accent, Color32::from_rgb(0x24, 0x72, 0x68));
        let on_accent = readable(pick(m.on_accent, d.on_accent, Color32::WHITE), if dark { Color32::BLACK } else { Color32::WHITE }, &[accent], 4.5);
        let card = if dark { sunken } else { panel };
        let surfaces = [chrome, card, panel];
        let text_dim = readable(pick(m.text_muted, d.text_muted, text), text, &surfaces, 4.6);
        let text_faint = readable(text_dim.lerp_to_gamma(card, 0.25), text, &surfaces, 3.0);
        let mix = |a: Color32, b: Color32, t: f32| a.lerp_to_gamma(b, t);
        let field = if dark { mix(panel, canvas, 0.45) } else { mix(panel, text, 0.09) };
        // Unchecked boxes and slider rails have no outline: keep them a clear step from the
        // card and the chrome (light mode darkens a step each on hover and press).
        let control = if dark { mix(card, canvas, 0.55) } else { mix(chrome, text, 0.14) };
        Tokens {
            dark,
            chrome,
            card,
            card_border: border,
            text_field: field,
            canvas,
            text,
            text_dim,
            text_faint,
            border,
            separator: divider,
            hover: mix(card, text, if dark { 0.08 } else { 0.06 }),
            pressed: mix(card, text, if dark { 0.14 } else { 0.11 }),
            selected: mix(card, accent, if dark { 0.30 } else { 0.18 }),
            accent,
            accent_text: on_accent,
            contextual: mix(accent, text, 0.18),
            selection: if dark { Color32::from_rgb(0xAA, 0xAA, 0xAA) } else { Color32::from_rgb(0x7A, 0x7A, 0x7A) },
            handle_fill: Color32::WHITE,
            handle_stroke: Color32::from_rgb(0x6E, 0x6E, 0x6E),
            guide: if dark { mix(accent, Color32::WHITE, 0.25) } else { accent },
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90),
            field_bg: if dark { field } else { mix(panel, Color32::WHITE, 0.6) },
            control,
            control_hover: if dark { mix(control, text, 0.10) } else { mix(control, text, 0.08) },
            control_pressed: if dark { mix(control, text, 0.18) } else { mix(control, text, 0.16) },
            shadow: Color32::from_black_alpha(if dark { 90 } else { 28 }),
        }
    }
}

/// Apply tokens to egui's style.
pub fn apply(ctx: &egui::Context, t: &Tokens) {
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.chrome;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field_bg;
    v.text_edit_bg_color = Some(t.text_field);
    v.faint_bg_color = t.hover;
    v.window_stroke = Stroke::new(1.0, t.card_border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    // A soft accent tint, so selected buttons and selected text keep the normal (dark or light) text.
    v.selection.bg_fill = t.selected;
    v.selection.stroke = Stroke::new(1.0, t.text);
    v.hyperlink_color = t.accent;
    v.override_text_color = Some(t.text);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(6);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.separator);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = t.control;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = t.pressed;
    v.widgets.active.bg_fill = t.control_pressed;
    v.widgets.open.weak_bg_fill = t.pressed;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: t.shadow };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: t.shadow };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    });
}

/// UI fonts: Public Sans (bundled), then Inter (from craft-fonts) when embedded, a Japanese UI face for CJK, then egui's.
pub fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, &[]);
}

/// [`install_fonts`], with `extra` faces from the font database after every interface font: the
/// installed or embedded faces that draw text the interface faces lack (Hangul, Simplified
/// Chinese, Devanagari…, #101). See [`crate::uifonts`].
pub fn install_fonts_with(ctx: &egui::Context, extra: &[std::sync::Arc<dais_fonts::FontFace>]) {
    ctx.set_fonts(font_definitions(extra));
}

/// The interface font definitions; see [`install_fonts_with`].
pub fn font_definitions(extra: &[std::sync::Arc<dais_fonts::FontFace>]) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut names = vec![];
    for (i, f) in dais_fonts::CRAFT_FONTS.iter().enumerate() {
        let wanted = (f.family == "Inter" && (f.style == "Regular" || f.style == "SemiBold" || f.style == "Bold"))
            || (f.family == "BIZ UDPGothic" && f.style == "Regular")
            // Exact craft-fonts family names: the Korean face is "NanumGothic" (no space), and
            // the symbol faces are "Noto Sans Symbols" / "Noto Sans Symbols 2". A near-miss here
            // would leave Hangul and the ◉ laser toggle without a glyph. Hebrew backs the
            // Language dialog's native "עברית" label where no system font supplies it.
            || matches!(f.family, "Noto Sans Arabic" | "Noto Sans Hebrew" | "NanumGothic" | "Noto Sans Symbols" | "Noto Sans Symbols 2")
            // This opt-in native face follows the existing families. Keep per-character
            // fallback and Latin metrics; no Chinese payload enters the wasm allowlist.
            || (cfg!(not(target_arch = "wasm32")) && f.family == "LXGW WenKai Lite" && f.style == "Regular");
        if !wanted {
            continue;
        }
        let name = format!("craft-{i}-{}-{}", f.family, f.style);
        defs.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_static(f.bytes)));
        names.push((f.family, f.style, name));
    }
    // The Sedge faces: Public Sans for the interface, Young Serif for display headings.
    for (name, bytes) in SEDGE_FONTS {
        defs.font_data.insert((*name).to_owned(), std::sync::Arc::new(FontData::from_static(bytes)));
    }
    let mut regular: Vec<String> = vec!["PublicSans".into()];
    regular.extend(names.iter().filter(|(fam, st, _)| !(*fam == "Inter" && *st != "Regular")).map(|(_, _, n)| n.clone()));
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        for (k, n) in regular.iter().enumerate() {
            list.insert(k, n.clone());
        }
    }
    // A bold family for headings and selected tabs.
    let mut bold: Vec<String> = vec!["PublicSans-SemiBold".into()];
    bold.extend(names.iter().filter(|(fam, st, _)| *fam == "Inter" && *st == "SemiBold").map(|(_, _, n)| n.clone()));
    bold.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    defs.families.insert(FontFamily::Name("bold".into()), bold.clone());
    let mut medium: Vec<String> = vec!["PublicSans-Medium".into()];
    medium.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    defs.families.insert(FontFamily::Name("medium".into()), medium);
    let mut display: Vec<String> = vec!["YoungSerif".into()];
    display.extend(bold);
    defs.families.insert(FontFamily::Name("display".into()), display);
    // Hack is already bundled for Monospace and covers the interface's arrows and triangles.
    // Keep it after every proportional face so ordinary text metrics stay unchanged.
    if defs.font_data.contains_key("Hack") {
        for chain in defs.families.values_mut() {
            if !chain.iter().any(|name| name == "Hack") {
                chain.push("Hack".into());
            }
        }
    }
    add_fallback_faces(&mut defs, extra);
    // The Japanese interface face (the first one when Inter isn't embedded) hints its en and em
    // dashes, bars thinner than a pixel, down to nothing, so they drew as gaps in interface text;
    // unhinted, they draw.
    for (name, d) in defs.font_data.iter_mut() {
        if name.contains("BIZ UDPGothic") {
            let mut data = (**d).clone();
            data.tweak.hinting = Some(false);
            *d = std::sync::Arc::new(data);
        }
    }
    defs
}

/// Add `faces` after every other font of each interface family (the last fallbacks).
pub fn add_fallback_faces(defs: &mut FontDefinitions, faces: &[std::sync::Arc<dais_fonts::FontFace>]) {
    for f in faces {
        let name = format!("fallback {} {} {}", f.family, f.style, f.id());
        if defs.font_data.contains_key(&name) {
            continue;
        }
        let mut data = FontData::from_owned(f.data().to_vec());
        data.index = f.index();
        defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
        for list in defs.families.values_mut() {
            list.push(name.clone());
        }
    }
}

/// The bundled Sedge interface faces (SIL Open Font License 1.1; see `assets/fonts`).
const SEDGE_FONTS: &[(&str, &[u8])] = &[
    ("PublicSans", include_bytes!("../../../assets/fonts/PublicSans-Regular.ttf")),
    ("PublicSans-Medium", include_bytes!("../../../assets/fonts/PublicSans-Medium.ttf")),
    ("PublicSans-SemiBold", include_bytes!("../../../assets/fonts/PublicSans-SemiBold.ttf")),
    ("YoungSerif", include_bytes!("../../../assets/fonts/YoungSerif-Regular.ttf")),
];

/// Young Serif, for the start screen's title and other display headings.
pub fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("display".into()))
}

/// Public Sans Medium.
pub fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn to_color32(c: dais_color::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each character of `text` laid out in the interface fonts at interface sizes, and whether it
    /// has ink (a glyph image).
    fn drawn(text: &str) -> Vec<(char, f32, bool)> {
        let ctx = egui::Context::default();
        // A replacement glyph also gets a nonempty atlas rectangle. Fail before layout when no
        // font can draw a character, so `uv_rect` cannot mistake tofu for real ink.
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(super::font_definitions(&[]));
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        let mut out = vec![];
        ctx.fonts_mut(|f| {
            for size in [11.0, 12.0, 13.0, 16.0] {
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Name("bold".into())] {
                    let font = egui::FontId::new(size, family);
                    for c in text.chars() {
                        assert!(f.has_glyph(&font, c), "no font supplies {c:?} at {size} px in {font:?}");
                    }
                    let g = f.layout_no_wrap(text.to_string(), font, egui::Color32::WHITE);
                    for gl in g.rows.iter().flat_map(|r| &r.glyphs) {
                        out.push((gl.chr, size, gl.uv_rect.size.x > 0.0 && gl.uv_rect.size.y > 0.0));
                    }
                }
            }
        });
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        out
    }

    /// The UI font library supplies default text fonts and an explicit monochrome emoji face,
    /// independent of kittest defaults.
    #[test]
    fn the_ui_library_has_default_fonts_and_explicit_monochrome_emoji_for_tests() {
        // `egui`'s `default_fonts` is no longer a default feature and kittest's own dev
        // dependencies do not propagate. This library enables it (and the test build enables
        // `monochrome_emoji_fonts`) explicitly.
        let defs = FontDefinitions::default();
        assert!(defs.font_data.contains_key("Hack"), "default_fonts must be enabled by dais-ui-egui itself");
        assert!(defs.font_data.contains_key("Ubuntu-Light"));
        assert!(defs.font_data.contains_key("NotoEmoji-Regular"), "monochrome_emoji_fonts is an explicit test feature");
        assert!(defs.families.contains_key(&FontFamily::Proportional));
        // The production font policy still owns the UI families: craft faces first, then egui's.
        let ours = super::font_definitions(&[]);
        assert!(ours.families.contains_key(&FontFamily::Name("bold".into())));
        assert!(ours.font_data.contains_key("Hack"));
    }

    /// When the Chinese face is present (required builds guarantee it), exactly one LXGW WenKai
    /// Lite Regular is embedded, and Chinese labels have glyph coverage and ink; builds without the
    /// optional face skip this test.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_chinese_fallback_draws_initial_document_labels() {
        let faces: Vec<_> = dais_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "LXGW WenKai Lite").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include the reviewed Chinese fallback");
            eprintln!("optional Chinese input absent: bundled Chinese coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 13_949_472);
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        use skrifa::MetadataProvider as _;
        assert!(face.charmap().map('简').is_some(), "the approved fallback supplies the original missing glyph");
        let defs = font_definitions(&[]);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            let chain = &defs.families[&family];
            let chinese = chain.iter().position(|name| name.contains("LXGW WenKai Lite")).unwrap();
            let japanese = chain.iter().position(|name| name.contains("BIZ UDPGothic")).unwrap();
            assert!(japanese < chinese, "retain existing glyph selection and Latin metrics");
            assert_eq!(chain.iter().filter(|name| name.contains("LXGW WenKai Lite")).count(), 1);
        }
        let text = "简体中文演示文稿";
        let ctx = egui::Context::default();
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in text.chars() {
                    assert!(fonts.has_glyph(&font, c), "the embedded fallback does not supply {c:?} in {font:?}");
                }
            }
        });
        let ink = drawn(text);
        assert_eq!(ink.len(), text.chars().count() * 4 * 2);
        for (c, size, visible) in ink {
            assert!(visible, "Chinese label {c:?} has no ink at {size} px");
        }
    }

    /// When the face is present (required builds guarantee it), the native Hebrew fallback is exactly
    /// one static Regular Noto Sans Hebrew face with glyph coverage and ink for language labels.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_is_one_regular_face_and_draws_language_labels() {
        let faces: Vec<_> = dais_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "Noto Sans Hebrew").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include Noto Sans Hebrew Regular");
            eprintln!("optional font input absent: native Hebrew coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1, "one static face, without variable named instances");
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 66_156, "use the approved full static Regular face");
        use skrifa::raw::{ReadError, TableProvider};
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        assert_eq!(face.os2().unwrap().us_weight_class(), 400, "the embedded bytes must be Regular, not a renamed Thin face");
        assert!(matches!(face.fvar(), Err(ReadError::TableIsMissing(_))), "embed one static face, not variable named instances");
        let defs = super::font_definitions(&[]);
        let names: Vec<_> = defs.font_data.keys().filter(|name| name.contains("Noto Sans Hebrew")).collect();
        assert_eq!(names.len(), 1);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            assert_eq!(defs.families[&family].iter().filter(|name| *name == names[0]).count(), 1);
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in "עבריתשלוםdeck42".chars() {
                    assert!(fonts.has_glyph(&font, c), "missing language-label glyph {c:?}");
                }
            }
        });
        // This checks ink and coverage only, not bidi ordering or GPOS mark positioning.
        for (c, size, ink) in drawn("עבריתשלוםdeck42") {
            assert!(ink, "{c:?} has no ink at {size} px");
        }
    }

    /// Hebrew fallback preserves logical-order editing in mixed-direction text.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_keeps_mixed_text_editing_in_logical_order() {
        if !dais_fonts::CRAFT_FONTS.iter().any(|f| f.family == "Noto Sans Hebrew") {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native Hebrew face is absent");
            return;
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(super::font_definitions(&[]));
        let id = egui::Id::unique("mixed-hebrew-label-edit");
        let mut text = "deck שלום 42".to_owned();
        let frame = |text: &mut String, events: Vec<egui::Event>| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 100.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.add(egui::TextEdit::singleline(text).id(id));
                },
            );
            output.drop_without_applying_deltas();
        };
        frame(&mut text, vec![]);
        // Character offsets remain logical even though the Hebrew glyphs are drawn right-to-left.
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(7))));
        egui::TextEdit::store_state(&ctx, id, state);
        frame(&mut text, vec![egui::Event::Text("א".into())]);
        assert_eq!(text, "deck שלאום 42");
        let state = egui::TextEdit::load_state(&ctx, id).unwrap();
        assert_eq!(state.cursor.char_range().unwrap().primary.index.0, 8);
        frame(
            &mut text,
            vec![egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert_eq!(text, "deck שלום 42");
        ctx.fonts_mut(|fonts| {
            let galley = fonts.layout_no_wrap(text.clone(), egui::FontId::proportional(13.0), egui::Color32::WHITE);
            let row = &galley.rows[0];
            let x = |c| row.glyphs.iter().find(|g| g.chr == c).unwrap().pos.x;
            assert!(x('ש') > x('ל') && x('ל') > x('ו') && x('ו') > x('ם'), "Hebrew paints in visual RTL order");
            assert!(x('4') < x('2'), "the adjacent number keeps its LTR order");
        });
        frame(&mut text, vec![]); // consume the atlas updates from the explicit layout above
    }

    #[test]
    fn light_checkboxes_and_slider_rails_stand_out_from_their_background() {
        // An unchecked checkbox and a slider rail are filled with the inactive widget fill and
        // have no outline, so in light mode they vanished into the white dialog (#766).
        let ctx = egui::Context::default();
        super::apply(&ctx, &super::Tokens::light());
        let v = ctx.global_style().visuals.clone();
        assert_eq!(v.widgets.inactive.bg_stroke, egui::Stroke::NONE, "the test assumes no outline");
        let fill = v.widgets.inactive.bg_fill;
        for (name, bg) in [("dialog", v.window_fill), ("panel", v.panel_fill)] {
            let diff = [fill.r().abs_diff(bg.r()), fill.g().abs_diff(bg.g()), fill.b().abs_diff(bg.b())];
            assert!(diff.iter().all(|d| *d >= 24), "control fill {fill:?} is too close to the {name} background {bg:?}");
        }
        // Hovering and pressing darken the control a step each, as they do buttons.
        let (hovered, active) = (v.widgets.hovered.bg_fill, v.widgets.active.bg_fill);
        assert!(fill.r() > hovered.r() && hovered.r() > active.r(), "idle {fill:?}, hovered {hovered:?}, active {active:?} don't darken in turn");
    }

    #[test]
    fn thin_punctuation_is_drawn_in_interface_text() {
        // En and em dashes (thin bars) were hinted down to nothing in the Japanese interface face,
        // so notes and the outline showed gaps where they were.
        for (c, size, ink) in drawn("\u{2013}\u{2014}-_\u{2026}\u{2022}\u{00b7}\u{2018}\u{2019}\u{201c}\u{201d}=~") {
            assert!(ink, "{c:?} ({:04X}) draws nothing at {size} px", c as u32);
        }
    }
}
