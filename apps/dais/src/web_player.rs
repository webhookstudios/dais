//! The slide show's player for online video pages (YouTube, Vimeo): the site's own embedded player in
//! a web view placed over the video's picture, made when the slide shows and dropped (stopping the
//! video) when it leaves. The slide show asks for it through `SlideApp::web_player` each frame.
//!
//! Linux uses WebKitGTK as a child of the X11 window (Dais's default where an X server is up). A
//! window on native Wayland can't hold one, so there the picture stays and a click opens the page in
//! the browser, as on any system where the web view can't start.

use dais_ui_egui::WebPlayer;

/// Sent with the player's first request: video sites refuse an embedded player with no referring
/// site ("player configuration error").
const REFERER: &str = "https://github.com/webhookstudios/dais";

pub struct Host {
    enabled: bool,
    view: Option<(wry::WebView, String, egui::Rect)>,
    /// The web view couldn't be made once: don't try again on every frame.
    failed: bool,
}

impl Host {
    /// `x11`: the window is an X11 one (on Linux the only kind a web view can sit inside).
    pub fn new(x11: bool) -> Host {
        let _ = x11;
        #[cfg(target_os = "linux")]
        let enabled = x11 && {
            // GDK must use X11 too, whatever WAYLAND_DISPLAY says, to nest in the X11 window.
            gtk::gdk::set_allowed_backends("x11");
            match gtk::init() {
                Ok(()) => true,
                Err(e) => {
                    log::warn!("online video player: GTK didn't start ({e}); video pages open in the browser");
                    false
                }
            }
        };
        #[cfg(not(target_os = "linux"))]
        let enabled = true;
        Host { enabled, view: None, failed: false }
    }

    /// Shows, moves or removes the player to match what the slide show wants this frame.
    pub fn sync(&mut self, want: Option<&WebPlayer>, frame: &eframe::Frame, ppp: f32) {
        if !self.enabled {
            return;
        }
        #[cfg(target_os = "linux")]
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        let Some(want) = want else {
            // Dropping the view ends the video.
            self.view = None;
            self.failed = false;
            return;
        };
        let bounds = rect(want.rect, ppp);
        if let Some((view, url, at)) = &mut self.view
            && *url == want.url
        {
            if *at != want.rect {
                if let Err(e) = view.set_bounds(bounds) {
                    log::warn!("online video player: {e}");
                }
                *at = want.rect;
            }
            return;
        }
        self.view = None;
        if self.failed {
            return;
        }
        let mut headers = wry::http::HeaderMap::new();
        if let Ok(v) = wry::http::HeaderValue::from_str(REFERER) {
            headers.insert(wry::http::header::REFERER, v);
        }
        let built = wry::WebViewBuilder::new()
            .with_url(&want.url)
            .with_headers(headers)
            .with_bounds(bounds)
            .with_autoplay(true)
            .with_focused(false)
            .with_background_color((0, 0, 0, 255))
            .build_as_child(frame);
        match built {
            Ok(view) => self.view = Some((view, want.url.clone(), want.rect)),
            Err(e) => {
                log::warn!("online video player: {e}; the video's picture stays");
                self.failed = true;
            }
        }
    }
}

/// An egui rect (points) as the web view's bounds in the window's physical pixels.
fn rect(r: egui::Rect, ppp: f32) -> wry::Rect {
    let px = |v: f32| (v * ppp).round().max(0.0);
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(px(r.min.x) as i32, px(r.min.y) as i32).into(),
        size: wry::dpi::PhysicalSize::new(px(r.width()).max(1.0) as u32, px(r.height()).max(1.0) as u32).into(),
    }
}
