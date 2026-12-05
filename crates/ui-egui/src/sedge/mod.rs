//! Dais's Sedge pieces: the family's header bar, icon rail, theme picker, start screen parts,
//! templates folder, first-run setup and help. They sit around the upstream canvas, panes and
//! toolbar groups and act only through registered commands ([`SlideApp::run`]).

pub mod appearance;
pub mod header;
pub mod help;
pub mod rail;
pub mod setup;
pub mod templates;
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
}

impl Default for State {
    fn default() -> Self {
        State {
            shell: !cfg!(test) && std::env::var_os("DAIS_CLASSIC_UI").is_none(),
            templates: templates::Templates::default(),
            help: help::Help::default(),
            setup_open: false,
        }
    }
}

/// The Sedge windows drawn over everything: Add a template, Help and Setup.
pub fn windows(app: &mut crate::SlideApp, ctx: &egui::Context) {
    templates::add_window(app, ctx);
    help::window(app, ctx);
    setup::window(app, ctx);
}
