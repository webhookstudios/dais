//! Dais's Sedge pieces: the family's header bar, icon rail, theme picker, start screen parts,
//! templates folder, first-run setup and help. They sit around the upstream canvas, panes and
//! toolbar groups and act only through registered commands ([`SlideApp::run`]).

pub mod appearance;
pub mod assistant;
mod assistant_tools;
pub mod cards;
pub mod chart_data;
pub mod header;
pub mod help;
pub mod local_models;
pub mod online_video;
pub mod rail;
pub mod setup;
/// The shared theme (copied from sedge-design/rust/shared.rs).
pub(crate) mod shared;
pub mod templates;
pub mod theme_follow;
pub mod theme_preview;

/// Sedge UI state (never saved; preferences live in [`crate::UiState`]).
pub struct State {
    /// Draw the Sedge header and rail. Off under `DAIS_CLASSIC_UI=1`, and in the upstream UI
    /// tests, which drive the classic tab row.
    pub shell: bool,
    pub templates: templates::Templates,
    pub help: help::Help,
    /// The Setup / Change defaults window is open.
    pub setup_open: bool,
    /// The per-user settings folder, where the Assistant keeps API keys (none in tests).
    pub settings_dir: Option<std::path::PathBuf>,
    /// Insert › Video › Online Video: its window and download.
    pub online: online_video::Online,
    /// A slide show recording being saved ([`crate::record`]).
    pub recording: crate::record::Recording,
    /// Chart from a Spreadsheet: the file whose cells are being picked.
    pub sheet_pick: Option<chart_data::SheetPick>,
}

impl Default for State {
    fn default() -> Self {
        State {
            shell: !cfg!(test) && std::env::var_os("DAIS_CLASSIC_UI").is_none(),
            templates: templates::Templates::default(),
            help: help::Help::default(),
            setup_open: false,
            settings_dir: if cfg!(test) { None } else { assistant::settings_dir() },
            online: online_video::Online::default(),
            sheet_pick: None,
            recording: crate::record::Recording::default(),
        }
    }
}

/// The Sedge windows drawn over everything: Add a template, Help and Setup.
pub fn windows(app: &mut crate::SlideApp, ctx: &egui::Context) {
    templates::add_window(app, ctx);
    help::window(app, ctx);
    setup::window(app, ctx);
    online_video::window(app, ctx);
    chart_data::picker_window(app, ctx);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    use crate::{Services, SlideApp};

    fn harness() -> Harness<'static, SlideApp> {
        let mut app = SlideApp::new(dais_engine::Session::with_new(), Services::default());
        app.sedge.shell = true;
        app.ui.setup_done = true;
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }

    #[test]
    fn the_rail_picks_the_toolbar_and_a_second_click_folds_it() {
        let mut h = harness();
        h.get_by_label("Insert").click();
        h.run_steps(2);
        assert_eq!(h.state().ui.tab, "Insert");
        assert!(!h.state().ui.ribbon_collapsed);
        h.get_by_label("Insert").click();
        h.run_steps(2);
        assert!(h.state().ui.ribbon_collapsed, "clicking the open toolbar's button hides the toolbar");
    }

    #[test]
    fn the_header_shows_the_save_state_and_the_palette_persists_in_ui_state() {
        let mut h = harness();
        assert!(h.query_by_label("Not saved").is_some(), "a new deck has no file yet");
        h.state_mut().run("view.palette", json!({"palette": "dusk"})).unwrap();
        h.run_steps(2);
        assert_eq!(h.state().ui.palette, "dusk");
        let dusk = crate::theme::Tokens::for_palette("dusk", false).accent;
        assert_eq!(crate::theme::Tokens::light().accent, dusk, "the chrome draws in the chosen palette");
        h.state_mut().run("view.palette", json!({"palette": "no-such-theme"})).unwrap();
        assert_eq!(h.state().ui.palette, "sedge", "an unknown palette falls back to Sedge");
    }

    #[test]
    fn every_palette_reads_in_both_modes() {
        for (id, ..) in crate::theme::SEDGE_THEMES {
            for dark in [false, true] {
                let t = crate::theme::Tokens::for_palette(id, dark);
                for (name, bg) in [("chrome", t.chrome), ("card", t.card)] {
                    assert!(crate::theme::contrast(t.text, bg) >= 4.5, "{id} dark={dark}: text on {name}");
                    assert!(crate::theme::contrast(t.text_dim, bg) >= 4.5, "{id} dark={dark}: dim text on {name}");
                }
                assert!(crate::theme::contrast(t.accent_text, t.accent) >= 4.5, "{id} dark={dark}: text on the accent");
            }
        }
    }
}
