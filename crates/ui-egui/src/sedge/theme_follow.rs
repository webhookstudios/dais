//! Dais's side of the shared theme (`super::shared`): it follows `webhookstudios/theme.json` while
//! "Apply to all apps" is on, and a theme picked here becomes the shared one.
//!
//! The desktop app turns it on after loading the settings ([`SlideApp::start_shared_theme`]), so
//! tests never touch the real config folder. Dais has light and dark but no "follow the system" of
//! its own: a shared "system" is shown as the system's current answer. It has no accent either: the
//! shared accent is carried along unchanged.

use super::shared::{self, Follower};
use crate::SlideApp;
use crate::theme::Brightness;

/// The id other apps and Grove know Dais by.
pub const SHARED_ID: &str = "io.github.webhookstudios.Dais";

/// The follower, the shared scheme and accent Dais can't show as they are, and what Dais last
/// showed, so a pick made here can be told from one made elsewhere.
#[derive(Default)]
pub struct ThemeFollow {
    start: Option<bool>,
    pub follower: Option<Follower>,
    scheme: String,
    accent: String,
    shown: (String, Brightness),
}

fn code(b: Brightness) -> &'static str {
    if b == Brightness::Dark { "dark" } else { "light" }
}

impl SlideApp {
    /// Turns the shared theme on, for the desktop app once its settings are loaded.
    /// `existing_user`: there was a saved `ui.json` (an update, not a new install).
    pub fn start_shared_theme(&mut self, existing_user: bool) {
        self.theme_follow.start = Some(existing_user);
    }

    /// One frame: starts the follower, takes in changes other apps made, and passes on a theme or
    /// mode picked here.
    pub(crate) fn shared_theme_step(&mut self, ctx: &egui::Context) {
        // The web build has no config folder to share, and no clock thread to watch it with.
        if cfg!(target_arch = "wasm32") {
            return;
        }
        if self.theme_follow.follower.is_none() {
            let Some(existing_user) = self.theme_follow.start else { return };
            let (mut theme, mut scheme, mut accent) = (self.ui.palette.clone(), code(self.ui.brightness).to_string(), String::new());
            let mut f = Follower::new(SHARED_ID, "Dais", &mut theme, &mut scheme, &mut accent, existing_user);
            // Dais's own first-run window, which offers the themes, is its "Pick a look".
            if f.modal.take().is_some() {
                shared::mark_welcome(SHARED_ID);
            }
            if std::mem::take(&mut f.greet) {
                self.toast = Some(crate::toast::Toast {
                    text: format!("Using your {} theme · change it with the theme button", shared::theme_label(&theme)),
                    at: crate::now_ms(),
                });
            }
            self.theme_follow.accent = accent;
            self.theme_follow.follower = Some(f);
            self.take_shared_look(ctx, theme, scheme);
        }
        let mine = (self.ui.palette.clone(), self.ui.brightness);
        if mine != self.theme_follow.shown {
            // Picked here (theme menu, setup window, a script).
            self.theme_follow.scheme = code(mine.1).to_string();
            if let Some(f) = &self.theme_follow.follower {
                f.picked(&mine.0, code(mine.1), &self.theme_follow.accent);
            }
            self.theme_follow.shown = mine;
            return;
        }
        let (mut theme, mut scheme, mut accent) = (self.ui.palette.clone(), self.theme_follow.scheme.clone(), self.theme_follow.accent.clone());
        let Some(f) = self.theme_follow.follower.as_mut() else { return };
        if f.poll(ctx, &mut theme, &mut scheme, &mut accent) {
            self.theme_follow.accent = accent;
            self.take_shared_look(ctx, theme, scheme);
        } else if self.theme_follow.scheme == "system" && f.follow {
            // The system changed between light and dark.
            let b = Self::system_brightness(ctx);
            if b != self.ui.brightness {
                self.ui.brightness = b;
                self.theme_follow.shown.1 = b;
                self.restyle = true;
            }
        }
    }

    fn system_brightness(ctx: &egui::Context) -> Brightness {
        if ctx.system_theme() == Some(egui::Theme::Dark) { Brightness::Dark } else { Brightness::Light }
    }

    fn take_shared_look(&mut self, ctx: &egui::Context, theme: String, scheme: String) {
        self.ui.palette = crate::theme::palette_id(&theme).to_string();
        self.ui.brightness = match scheme.as_str() {
            "dark" => Brightness::Dark,
            "light" => Brightness::Light,
            _ => Self::system_brightness(ctx),
        };
        self.theme_follow.scheme = scheme;
        self.theme_follow.shown = (self.ui.palette.clone(), self.ui.brightness);
        self.restyle = true;
    }

    /// "Apply to all apps": on makes Dais's look the shared one; off keeps the look as Dais's own.
    pub(crate) fn set_follow_shared(&mut self, on: bool) {
        let (theme, accent) = (self.ui.palette.clone(), self.theme_follow.accent.clone());
        let scheme = code(self.ui.brightness);
        if on {
            self.theme_follow.scheme = scheme.to_string();
        }
        if let Some(f) = self.theme_follow.follower.as_mut() {
            f.set_follow(on, &theme, scheme, &accent);
        }
    }

    /// Whether Dais follows the shared look, how many apps do, and whether Grove can be opened.
    pub(crate) fn follow_state(&self) -> Option<(bool, usize, bool)> {
        self.theme_follow.follower.as_ref().map(|f| (f.follow, f.following, f.grove))
    }
}
