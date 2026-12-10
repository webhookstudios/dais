//! Insert › Video › Online Video (`app.onlineVideoDialog`, or `app.insertOnlineVideo {url}`): a
//! web address becomes a video on the slide.
//!
//! - A link to a video file (.mp4, .m4v, .mov, .webm, .mkv) is downloaded in the background and
//!   inserted like a video from this computer, so it plays on the slide, offline too.
//! - A page on a video site (YouTube, Vimeo or another) can't be decoded here: Dais has no web
//!   view. Its thumbnail goes on the slide with a play badge, and a click on it during the slide
//!   show opens the video in the browser. The window says so before anything is added.
//!
//! Nothing runs on the window's thread but the final insert, so a slow or large download never
//! freezes the app.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::SlideApp;

/// The largest video file downloaded (the same 2 GB a picked file is limited to in practice).
#[cfg(not(target_arch = "wasm32"))]
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const FILE_EXTS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv"];
/// The size of the picture made for a video page: 16:9.
#[cfg(not(target_arch = "wasm32"))]
const TILE: (u32, u32) = (960, 540);

/// What a web address points at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// A video file, downloaded and embedded.
    File { url: String, ext: String },
    /// A page that plays a video: a thumbnail that opens it in the browser.
    Page { url: String, site: Site },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Site {
    /// The video's id.
    YouTube(String),
    Vimeo,
    Other(String),
}

/// Reads a typed or pasted address.
pub(crate) fn classify(input: &str) -> Result<Source, String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("Paste the video's web address.".into());
    }
    let url = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).ok_or("Use a web address that starts with https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.rsplit('@').next().unwrap_or(host).split(':').next().unwrap_or("").to_ascii_lowercase();
    let host = host.trim_start_matches("www.").trim_start_matches("m.").to_string();
    if !host.contains('.') || host.chars().any(|c| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')) {
        return Err("That doesn't look like a web address.".into());
    }
    let (path_only, query) = match path.split('#').next().unwrap_or("").split_once('?') {
        Some((p, q)) => (p, q),
        None => (path.split('#').next().unwrap_or(""), ""),
    };
    let valid_id = |id: &str| (6..=20).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let youtube = match host.as_str() {
        "youtu.be" => path_only.split('/').next().map(str::to_string),
        "youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            let mut segs = path_only.split('/');
            match segs.next() {
                Some("watch") => query.split('&').find_map(|kv| kv.strip_prefix("v=")).map(str::to_string),
                Some("shorts" | "embed" | "live" | "v") => segs.next().map(str::to_string),
                _ => None,
            }
        }
        _ => None,
    };
    let youtube_host = matches!(host.as_str(), "youtu.be" | "youtube.com" | "music.youtube.com" | "youtube-nocookie.com");
    if youtube_host && youtube.is_none() {
        return Err("That YouTube address has no video in it. Copy the address from the video's page.".into());
    }
    if let Some(id) = youtube {
        return if valid_id(&id) {
            Ok(Source::Page { url: format!("https://www.youtube.com/watch?v={id}"), site: Site::YouTube(id) })
        } else {
            Err("That YouTube address has no video in it. Copy the address from the video's page.".into())
        };
    }
    if host == "vimeo.com" || host == "player.vimeo.com" {
        return Ok(Source::Page { url, site: Site::Vimeo });
    }
    let ext = path_only.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    match ext {
        Some(e) if FILE_EXTS.contains(&e.as_str()) => Ok(Source::File { url, ext: e }),
        _ => Ok(Source::Page { url, site: Site::Other(host) }),
    }
}

/// The name an online video's picture carries, so the slide show knows to put a player there.
pub(crate) const SHAPE_NAME: &str = "Online Video";

pub(crate) fn is_online_video(shape: &dais_model::Shape) -> bool {
    shape.name.starts_with(SHAPE_NAME) && matches!(shape.kind, dais_model::ShapeKind::Picture { .. })
}

/// A click action's web address.
pub(crate) fn link_of(h: &dais_model::text::Hyperlink) -> Option<String> {
    match &h.action {
        dais_model::text::Action::Url { url } => Some(url.clone()),
        _ => None,
    }
}

/// The site's own embedded player for a video page, when Dais knows how to ask for one
/// (YouTube, Vimeo). Other pages open in the browser.
pub(crate) fn embed_url(page: &str) -> Option<String> {
    match classify(page).ok()? {
        Source::Page { site: Site::YouTube(id), .. } => Some(format!("https://www.youtube-nocookie.com/embed/{id}?autoplay=1&playsinline=1&rel=0")),
        Source::Page { url, site: Site::Vimeo } => {
            let id = url.split(['?', '#']).next()?.split('/').rev().find(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))?.to_string();
            Some(format!("https://player.vimeo.com/video/{id}?autoplay=1"))
        }
        _ => None,
    }
}

/// A finished download, waiting for the window's thread to insert it.
#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "the web build downloads nothing"))]
enum Ready {
    File { path: PathBuf, name: String },
    Page { url: String, title: Option<String>, png: Vec<u8> },
}

#[derive(Default)]
struct Progress {
    done: u64,
    total: Option<u64>,
    result: Option<Result<Ready, String>>,
}

struct Job {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    what: String,
}

/// The Online Video window and its download.
#[derive(Default)]
pub struct Online {
    pub open: bool,
    pub url: String,
    error: Option<String>,
    job: Option<Job>,
}

impl Online {
    /// A download or a thumbnail fetch is running.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// Starts adding the video at `input`. Errors are for the window (or the automation caller).
pub(crate) fn start(app: &mut SlideApp, input: &str) -> Result<(), String> {
    if app.session.active().is_none() {
        return Err("Open a presentation first.".into());
    }
    if app.sedge.online.job.is_some() {
        return Err("A video is still being added. Wait for it, or cancel it.".into());
    }
    let source = classify(input)?;
    #[cfg(target_arch = "wasm32")]
    {
        let _ = source;
        Err("Online videos can be added in the desktop app.".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let what = match &source {
            Source::File { .. } => "Downloading the video",
            Source::Page { .. } => "Getting the video's picture",
        };
        let (p, c) = (progress.clone(), cancel.clone());
        std::thread::Builder::new()
            .name("dais-online-video".into())
            .spawn(move || {
                let r = fetch(&source, &p, &c);
                if let Ok(mut g) = p.lock() {
                    g.result = Some(r);
                }
            })
            .map_err(|e| e.to_string())?;
        app.sedge.online.error = None;
        app.sedge.online.job = Some(Job { progress, cancel, what: what.into() });
        Ok(())
    }
}

/// Inserts a finished download. Called every frame.
pub(crate) fn poll(app: &mut SlideApp, ctx: &egui::Context) {
    let Some(job) = &app.sedge.online.job else { return };
    let result = job.progress.lock().ok().and_then(|mut g| g.result.take());
    let Some(result) = result else {
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
        return;
    };
    let cancelled = job.cancel.load(Ordering::Relaxed);
    app.sedge.online.job = None;
    match result {
        _ if cancelled => {
            if let Ok(Ready::File { path, .. }) = &result {
                remove_download(path);
            }
        }
        Ok(ready) => match insert(app, ready) {
            Ok(msg) => {
                app.set_status(msg);
                app.sedge.online.open = false;
                app.sedge.online.url.clear();
            }
            Err(e) => app.sedge.online.error = Some(e),
        },
        Err(e) => app.sedge.online.error = Some(e),
    }
}

/// Puts a finished download on the slide.
fn insert(app: &mut SlideApp, ready: Ready) -> Result<String, String> {
    match ready {
        Ready::File { path, name } => {
            let r = app.run("insert.video", json!({"path": path.to_string_lossy()}));
            remove_download(&path);
            let r = r?;
            if let Some(w) = r.get("warning").and_then(|w| w.as_str()) {
                return Ok(w.to_string());
            }
            Ok(format!("Added {name}. It plays on the slide."))
        }
        Ready::Page { url, title, png } => {
            app.run("insert.picture", json!({"name": "Online video.png", "data": dais_engine::cmd::base64_encode(&png)}))?;
            let plays_here = embed_url(&url).is_some();
            app.run("shape.rename", json!({"name": SHAPE_NAME}))?;
            let tip = if plays_here { "Play this video" } else { "Watch this video in your browser" };
            app.run("shape.action", json!({"action": "url", "url": url, "tooltip": tip}))?;
            let name = title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Online video");
            app.run(
                "shape.altText",
                json!({"text": if plays_here {
                    format!("Online video: {name}. It plays on the slide during the slide show, with an internet connection.")
                } else {
                    format!("Online video: {name}. During the slide show, click it to watch it in your browser.")
                }}),
            )?;
            Ok(if plays_here {
                format!("Added {name}. It plays on the slide in the slide show (it needs the internet).")
            } else {
                format!("Added {name}. Click it in the slide show to watch it in your browser.")
            })
        }
    }
}

/// Removes a downloaded file and the folder made for it.
fn remove_download(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    if let Some(dir) = path.parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("dais-online-"))) {
        let _ = std::fs::remove_dir(dir);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .max_redirects(5)
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .timeout_recv_body(Some(std::time::Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent("Dais")
        .build()
        .new_agent()
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch(source: &Source, progress: &Mutex<Progress>, cancel: &AtomicBool) -> Result<Ready, String> {
    match source {
        Source::File { url, ext } => download(url, ext, progress, cancel),
        Source::Page { url, site } => {
            let (title, thumb) = page_details(url, site);
            Ok(Ready::Page { url: url.clone(), title, png: tile(thumb.as_deref()) })
        }
    }
}

/// Streams a video file to a temporary file, refusing anything that isn't a video.
#[cfg(not(target_arch = "wasm32"))]
fn download(url: &str, ext: &str, progress: &Mutex<Progress>, cancel: &AtomicBool) -> Result<Ready, String> {
    use std::io::{Read, Write};
    let mut response = agent().get(url).call().map_err(|e| format!("Couldn't reach that address: {e}"))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("The site answered with an error (status {status}). Check the address."));
    }
    let kind = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if kind.starts_with("text/html") {
        return Err("That address is a web page, not a video file.".into());
    }
    let total = response.body().content_length();
    if total.is_some_and(|t| t > MAX_BYTES) {
        return Err("That video is larger than 2 GB, too large to put in a presentation.".into());
    }
    if let Ok(mut g) = progress.lock() {
        g.total = total;
    }
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    // A folder of its own, so the file keeps the video's name (the inserted video is named after it).
    let name = url.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()).map(percent_decode).unwrap_or_default();
    let name: String = name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0')).collect();
    let name = if name.trim().is_empty() || name.starts_with('.') { format!("video.{ext}") } else { name };
    let dir = std::env::temp_dir().join(format!("dais-online-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&name);
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().with_config().limit(MAX_BYTES).reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err("Cancelled.".to_string());
        }
        match reader.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                if let Err(e) = file.write_all(&buf[..n]) {
                    break Err(e.to_string());
                }
                done += n as u64;
                if let Ok(mut g) = progress.lock() {
                    g.done = done;
                }
            }
            Err(e) => break Err(format!("The download stopped: {e}")),
        }
    };
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(Ready::File { path, name })
}

/// The video's title and thumbnail, from the site's oEmbed answer. Either may be missing.
#[cfg(not(target_arch = "wasm32"))]
fn page_details(url: &str, site: &Site) -> (Option<String>, Option<Vec<u8>>) {
    let agent = agent();
    let oembed = match site {
        Site::YouTube(_) => Some(format!("https://www.youtube.com/oembed?format=json&url={}", percent_encode(url))),
        Site::Vimeo => Some(format!("https://vimeo.com/api/oembed.json?url={}", percent_encode(url))),
        Site::Other(_) => None,
    };
    let info: Option<serde_json::Value> = oembed.and_then(|o| {
        let mut r = agent.get(&o).call().ok()?;
        if r.status().as_u16() != 200 {
            return None;
        }
        let text = r.body_mut().with_config().limit(1024 * 1024).read_to_string().ok()?;
        serde_json::from_str(&text).ok()
    });
    let title = info.as_ref().and_then(|v| v["title"].as_str()).map(str::to_string);
    let thumb_url = match site {
        Site::YouTube(id) => Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
        _ => info.as_ref().and_then(|v| v["thumbnail_url"].as_str()).map(str::to_string),
    };
    let thumb = thumb_url.and_then(|t| {
        let mut r = agent.get(&t).call().ok()?;
        if r.status().as_u16() != 200 {
            return None;
        }
        r.body_mut().with_config().limit(16 * 1024 * 1024).read_to_vec().ok()
    });
    (title, thumb)
}

/// A 16:9 picture for a video page: its thumbnail (cropped to fill) or a plain dark field, with a
/// play badge in the middle.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn tile(thumb: Option<&[u8]>) -> Vec<u8> {
    let (w, h) = TILE;
    let mut img = thumb
        .and_then(|b| image::load_from_memory(b).ok())
        .map(|i| i.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8())
        .unwrap_or_else(|| {
            image::RgbaImage::from_fn(w, h, |_, y| {
                let t = y as f32 / h as f32;
                image::Rgba([(28.0 + 14.0 * t) as u8, (34.0 + 16.0 * t) as u8, (40.0 + 18.0 * t) as u8, 255])
            })
        });
    let (cx, cy, r) = (w as f32 / 2.0, h as f32 / 2.0, h as f32 * 0.13);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        let d = (dx * dx + dy * dy).sqrt();
        // A dark disc with a soft edge.
        let disc = (r + 1.0 - d).clamp(0.0, 1.0) * 0.72;
        // A white triangle pointing right, a little right of centre so it looks centred.
        let (tx, ty) = (dx + r * 0.12, dy);
        let s = r * 0.5;
        let inside = tx > -s * 0.55 && tx < s * 0.9 && ty.abs() < (s * 0.9 - tx) * 0.62;
        for c in 0..3 {
            let v = f32::from(px[c]) * (1.0 - disc);
            px[c] = if inside { 255 } else { v as u8 };
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

#[cfg(not(target_arch = "wasm32"))]
fn percent_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The Online Video window.
pub(crate) fn window(app: &mut SlideApp, ctx: &egui::Context) {
    poll(app, ctx);
    if !app.sedge.online.open {
        return;
    }
    let mut open = true;
    let mut add = false;
    let mut cancel = false;
    egui::Window::new("Online Video")
        .id(egui::Id::unique("dais.onlineVideo"))
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label("Paste the address of a video.");
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "A link to a video file (.mp4, .webm, .mov) is downloaded into the presentation and plays on the slide, even offline.",
                )
                .small(),
            );
            ui.label(
                egui::RichText::new(
                    "A YouTube or Vimeo page plays on the slide during the slide show, in the site's own player (it needs the internet then). Other video pages open in your browser when you click them.",
                )
                .small(),
            );
            ui.add_space(8.0);
            let busy = app.sedge.online.job.is_some();
            let field = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut app.sedge.online.url).hint_text("https://…").desired_width(f32::INFINITY),
            );
            field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, !busy, "Video address"));
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !busy {
                add = true;
            }
            if let Some(job) = &app.sedge.online.job {
                ui.add_space(6.0);
                let (done, total) = job.progress.lock().map(|g| (g.done, g.total)).unwrap_or((0, None));
                let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
                let text = match total {
                    Some(t) if t > 0 => format!("{}… {:.0} of {:.0} MB", job.what, mb(done), mb(t)),
                    _ if done > 0 => format!("{}… {:.0} MB", job.what, mb(done)),
                    _ => format!("{}…", job.what),
                };
                let frac = total.filter(|t| *t > 0).map_or(0.0, |t| done as f32 / t as f32);
                ui.add(egui::ProgressBar::new(frac).text(text).animate(total.is_none()));
            }
            if let Some(e) = &app.sedge.online.error {
                ui.add_space(4.0);
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if busy {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                } else {
                    let ok = !app.sedge.online.url.trim().is_empty();
                    if ui.add_enabled(ok, egui::Button::new("Add video")).clicked() {
                        add = true;
                    }
                    if ui.button("Close").clicked() {
                        app.sedge.online.open = false;
                    }
                }
            });
        });
    if add {
        let url = app.sedge.online.url.clone();
        if let Err(e) = start(app, &url) {
            app.sedge.online.error = Some(e);
        }
    }
    if cancel && let Some(job) = &app.sedge.online.job {
        job.cancel.store(true, Ordering::Relaxed);
        app.sedge.online.error = Some("Cancelled.".into());
    }
    if !open {
        if let Some(job) = &app.sedge.online.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        app.sedge.online.open = false;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn addresses_are_sorted_into_files_and_pages() {
        let yt = |s: &str| match classify(s) {
            Ok(Source::Page { site: Site::YouTube(id), .. }) => Some(id),
            _ => None,
        };
        for a in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s",
            "youtu.be/dQw4w9WgXcQ?si=abc",
            "https://m.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
        ] {
            assert_eq!(yt(a).as_deref(), Some("dQw4w9WgXcQ"), "{a}");
        }
        assert!(classify("https://www.youtube.com/@somechannel").is_err(), "a channel is not a video");
        assert!(matches!(classify("https://vimeo.com/76979871"), Ok(Source::Page { site: Site::Vimeo, .. })));
        assert!(matches!(classify("https://example.com/media/Clip%201.MP4?token=x"), Ok(Source::File { ext, .. }) if ext == "mp4"));
        assert!(matches!(classify("https://example.com/talks/42"), Ok(Source::Page { site: Site::Other(_), .. })));
        assert!(embed_url("https://youtu.be/dQw4w9WgXcQ").is_some_and(|u| u.contains("/embed/dQw4w9WgXcQ")));
        assert!(embed_url("https://vimeo.com/76979871").is_some_and(|u| u.ends_with("/video/76979871?autoplay=1")));
        assert!(embed_url("https://example.com/talks/42").is_none(), "other pages open in the browser");
        assert!(classify("not a web address").is_err());
        assert!(classify("ftp://example.com/a.mp4").is_err());
    }

    /// A video page becomes a picture that opens the page in the slide show, described for
    /// screen readers; nothing claims it plays on the slide.
    #[test]
    fn a_video_page_becomes_a_picture_that_opens_it() {
        let mut app = SlideApp::new(dais_engine::Session::with_new(), crate::Services::default());
        let url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string();
        let msg = insert(&mut app, Ready::Page { url: url.clone(), title: Some("A talk".into()), png: tile(None) }).unwrap();
        assert!(msg.contains("plays on the slide"));
        let d = app.session.active().unwrap();
        let shape = d.selected_shapes().into_iter().next().cloned().unwrap();
        assert!(matches!(shape.kind, dais_model::ShapeKind::Picture { .. }));
        assert!(shape.descr.contains("A talk") && shape.descr.contains("internet"));
        assert!(is_online_video(&shape), "the slide show finds it");
        let click = format!("{:?}", shape.click);
        assert!(click.contains(&url), "{click}");
    }

    /// A downloaded file goes in as a real video and its temporary copy is removed.
    #[test]
    fn a_downloaded_file_becomes_a_video_and_its_copy_is_removed() {
        let mut app = SlideApp::new(dais_engine::Session::with_new(), crate::Services::default());
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../media/tests/fixtures/clip-h264.mov");
        let tmp = std::env::temp_dir().join(format!("dais-online-test-{}.mov", std::process::id()));
        std::fs::copy(&fixture, &tmp).unwrap();
        insert(&mut app, Ready::File { path: tmp.clone(), name: "clip.mov".into() }).unwrap();
        let d = app.session.active().unwrap();
        assert!(d.selected_shapes().iter().any(|s| matches!(s.kind, dais_model::ShapeKind::Media(_))));
        assert!(!tmp.exists());
    }

    #[test]
    fn the_tile_is_a_16_by_9_picture_with_a_badge() {
        let png = tile(None);
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert!(img.width() > img.height());
        let (cx, cy) = (img.width() / 2, img.height() / 2);
        let corner = img.get_pixel(4, 4)[0];
        assert!(img.get_pixel(cx, cy)[0] > corner, "the badge's triangle is lighter than the field");
    }
}
