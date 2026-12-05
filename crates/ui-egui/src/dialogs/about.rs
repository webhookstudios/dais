use super::{Color32, CornerRadius, Rect, Sense, SlideApp, Stroke, Tokens, Ui, pos2, theme, vec2};

/// Room the About credits need for their table; the About tab keeps its compact size.
pub(super) const CREDITS_SIZE: egui::Vec2 = vec2(820.0, 380.0);

/// The Contributors / Models body in a block of its own fixed size, below the tab row. Sizing the
/// dialog's `ui` instead (`set_min_size` / `set_max_height`) squeezed the tab row and the first
/// credits row together, so the text was garbled and the tabs stopped answering (#843).
pub(super) fn credits_block(ui: &mut Ui, models: bool) -> Rect {
    ui.allocate_ui(CREDITS_SIZE, |ui| {
        ui.set_min_size(CREDITS_SIZE);
        if models { crate::credits::models_ui(ui) } else { crate::credits::contributors_ui(ui) }
    })
    .response
    .rect
}

pub fn about(_app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
        paint_logo(ui.painter(), r);
        ui.label(egui::RichText::new("Dais").font(theme::display(26.0)));
        ui.label(egui::RichText::new(version_line()).color(t.text_dim));
        ui.add_space(6.0);
        ui.label("Presentations and slide shows, by Webhook Studios.");
        ui.label("Built on DeckCraft by the ArtCraft Team (MIT OR Apache-2.0). Not affiliated with Microsoft.");
        ui.add_space(6.0);
        ui.hyperlink_to("Webhook Studios apps", deckcraft_engine::links::APP_PAGE);
        ui.hyperlink_to("Source on GitHub", deckcraft_engine::links::GITHUB);
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("MIT OR Apache-2.0 · © 2026 Webhook Studios · DeckCraft © 2026 ArtCraft Team and contributors")
                .size(11.0)
                .color(t.text_faint),
        );
    });
}

/// "Version X.Y.Z" plus, for release builds, the short commit and build date. The version comes
/// from `[workspace.package] version` (the single source of truth, `cargo xtask version`); the
/// release workflow sets `DECKCRAFT_BUILD_SHA` / `DECKCRAFT_BUILD_DATE` at build time.
pub fn version_line() -> String {
    let mut s = format!("Version {}", env!("CARGO_PKG_VERSION"));
    let sha = option_env!("DECKCRAFT_BUILD_SHA").map(|s| s.get(..9).unwrap_or(s)).filter(|s| !s.is_empty());
    let date = option_env!("DECKCRAFT_BUILD_DATE").filter(|s| !s.is_empty());
    match (sha, date) {
        (Some(sha), Some(date)) => s.push_str(&format!(" ({sha}, {date})")),
        (Some(x), None) | (None, Some(x)) => s.push_str(&format!(" ({x})")),
        (None, None) => {}
    }
    s
}

/// Dais's mark, drawn in code after the app icon: a teal tile with a presentation screen on a
/// stand, its chart's tallest bar lit by a gold spot.
pub fn paint_logo(p: &egui::Painter, r: Rect) {
    let u = r.width() / 1024.0;
    let at = |x: f32, y: f32| pos2(r.left() + x * u, r.top() + y * u);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    let round = |v: f32| CornerRadius::same((v * u).round().clamp(0.0, 255.0) as u8);
    let teal = Color32::from_rgb(0x26, 0x73, 0x6A);
    let deep = Color32::from_rgb(0x21, 0x6A, 0x61);
    let cream = Color32::from_rgb(0xF7, 0xF7, 0xF3);
    p.rect_filled(rect(24.0, 24.0, 1000.0, 1000.0), round(230.0), teal);
    p.rect_filled(rect(188.0, 187.0, 836.0, 241.0), round(27.0), cream);
    p.rect_filled(rect(227.0, 241.0, 797.0, 651.0), CornerRadius::ZERO, cream);
    p.rect_filled(rect(227.0, 629.0, 797.0, 651.0), CornerRadius::ZERO, Color32::from_rgb(0xB8, 0xCF, 0xC9));
    p.rect_filled(rect(292.0, 499.0, 368.0, 597.0), round(10.0), Color32::from_rgb(0x98, 0xB9, 0xB3));
    p.rect_filled(rect(401.0, 423.0, 477.0, 597.0), round(10.0), Color32::from_rgb(0x5F, 0x92, 0x8A));
    p.rect_filled(rect(510.0, 336.0, 586.0, 597.0), round(10.0), deep);
    p.circle_filled(at(548.0, 313.0), 24.0 * u, Color32::from_rgb(0xF2, 0xC4, 0x6D));
    for (x1, y) in [(750.0, 346.0), (728.0, 411.0), (750.0, 477.0)] {
        p.rect_filled(rect(618.0, y - 11.0, x1, y + 11.0), round(11.0), Color32::from_rgb(0xA1, 0xC0, 0xBA));
    }
    let leg = Stroke::new((26.0 * u).max(1.0), cream);
    p.line_segment([at(512.0, 652.0), at(512.0, 826.0)], leg);
    p.line_segment([at(512.0, 718.0), at(390.0, 836.0)], leg);
    p.line_segment([at(512.0, 718.0), at(634.0, 836.0)], leg);
}

#[cfg(test)]
mod about_credits_tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::{CREDITS_SIZE, credits_block};
    use crate::dialogs::Dialog;
    use crate::{Services, SlideApp};

    fn tab_of(h: &Harness<'_, SlideApp>) -> String {
        let d = h.state().dialog.as_ref().expect("the About dialog is open");
        d.fields.get("tab").cloned().unwrap_or_else(|| "about".into())
    }

    /// The reported symptom (#843): in the real dialog the tabs stopped answering once Contributors
    /// or Models was open. Click through Contributors, Models and back to About.
    #[test]
    fn about_dialog_tabs_keep_responding() {
        let mut app = SlideApp::new(deckcraft_engine::Session::with_new(), Services::default());
        app.dialog = Some(Dialog::new("about"));
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        assert_eq!(tab_of(&h), "about");
        for label in ["Contributors", "Models", "About", "Models", "Contributors"] {
            h.get_by_label(label).click();
            h.run_steps(3);
            assert_eq!(tab_of(&h), label.to_lowercase(), "clicking {label} switches the tab");
        }
    }

    #[test]
    fn credits_get_their_own_block_below_the_tab_row() {
        for models in [false, true] {
            let ctx = egui::Context::default();
            let mut tabs = egui::Rect::NOTHING;
            let mut block = egui::Rect::NOTHING;
            let mut whole = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                tabs = ui.label("About").rect;
                block = credits_block(ui, models);
                whole = ui.min_rect();
            });
            out.textures_delta.clear();
            assert_eq!(block.size(), CREDITS_SIZE, "models={models}");
            assert!(block.min.y >= tabs.max.y, "the credits start below the tab row (models={models})");
            assert!(whole.max.y >= block.max.y, "the dialog grows to hold the block (models={models})");
            assert!(whole.height() > CREDITS_SIZE.y, "the tab row is not squeezed into the credits height (models={models})");
        }
    }
}
