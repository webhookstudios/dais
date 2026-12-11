//! Recording a slide show: the presenter's camera and voice, one clip per slide. The show runs as
//! in Rehearse Timings; each time the slide changes the host's [`Recorder`] closes the clip for
//! the slide just left and starts the next. When the show ends the finished clips go onto their
//! slides through `show.addRecording` (all in one undo step), each set to play by itself and to
//! advance its slide when it ends.
//!
//! Capture and encoding are the host's: the desktop app reads the camera and the microphone and
//! writes each clip on its own threads ([`dais_media::record::ClipWriter`]). Hosts without one
//! (the web build, tests) leave Record off and say why.

use std::collections::BTreeSet;

use serde_json::json;

use crate::SlideApp;

/// A recorded clip: its file (MP4, or M4A for sound alone) and its length.
pub struct Clip {
    pub bytes: Vec<u8>,
    pub duration_ms: u64,
}

/// The host's camera and microphone.
pub trait Recorder {
    /// Start recording: the camera when `camera`, the microphone when `microphone`. An error
    /// says what couldn't start (no camera, no microphone, access refused).
    fn start(&mut self, camera: bool, microphone: bool) -> Result<(), String>;
    /// Close the clip being recorded as slide `slide`'s and start the next one.
    fn cut(&mut self, slide: usize);
    /// Close the last clip as slide `slide`'s and stop the camera and microphone.
    fn stop(&mut self, slide: usize);
    /// Clips finished since the last call, by slide.
    fn poll(&mut self) -> Vec<(usize, Result<Clip, String>)>;
    /// The newest camera picture since the last call, for the preview over the show.
    fn preview(&mut self) -> Option<egui::ColorImage>;
    /// Repaint `ctx` whenever a new camera picture arrives, so the preview moves at the camera's
    /// pace rather than a timer's. Called on every frame of a recorded show.
    fn wake_with(&mut self, _ctx: &egui::Context) {}
}

/// The app's side of a recording.
#[derive(Default)]
pub struct Recording {
    /// Slides whose clips are still being written.
    waiting: BTreeSet<usize>,
    /// Clips finished, waiting for the rest before they go onto the slides together.
    done: Vec<(usize, Clip)>,
    errors: Vec<String>,
    /// The show is over: once nothing is `waiting`, the clips go onto the slides.
    ended: bool,
    /// The camera preview shown over the show.
    pub(crate) preview: Option<egui::TextureHandle>,
}

impl SlideApp {
    /// Whether this host can record (a camera and microphone service).
    pub fn can_record(&self) -> bool {
        self.services.recorder.is_some()
    }

    /// Record the slide show from slide `from`, with the camera and microphone the Record tab has on.
    pub fn start_recording(&mut self, from: usize) -> Result<(), String> {
        let (camera, microphone) = (self.ui.record_camera, self.ui.record_microphone);
        if !camera && !microphone {
            return Err("turn on the camera or the microphone first".into());
        }
        if self.sedge.recording.ended {
            return Err("the last recording is still being saved".into());
        }
        let Some(rec) = self.services.recorder.as_mut() else {
            return Err("recording needs the desktop app".into());
        };
        rec.start(camera, microphone)?;
        self.sedge.recording = Recording::default();
        self.start_show(from, false);
        match self.show.as_mut() {
            Some(s) => {
                s.rehearse = true;
                s.recording = true;
            }
            None => {
                if let Some(rec) = self.services.recorder.as_mut() {
                    rec.stop(from);
                }
                return Err("open a presentation first".into());
            }
        }
        Ok(())
    }

    /// During a recorded show: close the clips of the slides the show left, and keep the
    /// camera preview current.
    pub(crate) fn recording_frame(&mut self, show: &mut crate::show::Show, ctx: &egui::Context) {
        if !show.recording {
            return;
        }
        let Some(rec) = self.services.recorder.as_mut() else { return };
        rec.wake_with(ctx);
        while show.recorded < show.timings.len() {
            let slide = show.timings[show.recorded].0;
            rec.cut(slide);
            self.sedge.recording.waiting.insert(slide);
            show.recorded += 1;
        }
        if let Some(img) = rec.preview() {
            match &mut self.sedge.recording.preview {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.sedge.recording.preview = Some(ctx.load_texture("dais-camera-preview", img, egui::TextureOptions::LINEAR)),
            }
        }
        // The camera wakes the window for each new picture ([`Recorder::wake_with`]); this is
        // only the fallback for the timer.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// The recorded show ended on slide `slide`.
    pub(crate) fn recording_ended(&mut self, slide: usize) {
        if let Some(rec) = self.services.recorder.as_mut() {
            rec.stop(slide);
            self.sedge.recording.waiting.insert(slide);
        }
        self.sedge.recording.ended = true;
        self.sedge.recording.preview = None;
        self.set_status("Saving the recording…");
    }
}

/// Collect finished clips; once every slide's is in, put them onto the slides.
pub(crate) fn tick(app: &mut SlideApp, ctx: &egui::Context) {
    let Some(rec) = app.services.recorder.as_mut() else { return };
    for (slide, r) in rec.poll() {
        app.sedge.recording.waiting.remove(&slide);
        match r {
            Ok(clip) => {
                // A slide recorded twice (the show went back to it) keeps its last clip.
                app.sedge.recording.done.retain(|(s, _)| *s != slide);
                app.sedge.recording.done.push((slide, clip));
            }
            Err(e) => app.sedge.recording.errors.push(format!("slide {}: {e}", slide + 1)),
        }
    }
    let r = &app.sedge.recording;
    if !r.waiting.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        return;
    }
    if !r.ended {
        return;
    }
    app.sedge.recording.ended = false;
    let done = std::mem::take(&mut app.sedge.recording.done);
    let mut errors = std::mem::take(&mut app.sedge.recording.errors);
    let back = app.session.active().map(|d| d.selection.slide);
    let mark = app.session.undo_mark();
    let mut added = 0;
    for (slide, clip) in &done {
        let data = dais_engine::cmd::base64_encode(&clip.bytes);
        match app.run("show.addRecording", json!({"index": slide, "data": data, "name": format!("Recording, slide {}.mp4", slide + 1)})) {
            Ok(_) => added += 1,
            Err(e) => errors.push(format!("slide {}: {e}", slide + 1)),
        }
    }
    if let Some(m) = mark {
        app.session.merge_undo_since(m, "Record Slide Show");
    }
    if let Some(i) = back {
        let _ = app.run("slide.go", json!({"index": i}));
    }
    let what = if added == 1 { "1 slide".to_string() } else { format!("{added} slides") };
    if errors.is_empty() {
        app.set_status(format!("Recording added to {what}."));
    } else {
        app.set_status(format!("Recording added to {what}. Some clips couldn't be saved ({}).", errors.join("; ")));
        log::warn!("recording: {}", errors.join("; "));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use std::sync::{Arc, Mutex};

    use egui::vec2;

    use super::*;

    /// What the fake camera and microphone were asked to do.
    #[derive(Default)]
    struct Log {
        started: Option<(bool, bool)>,
        closed: Vec<usize>,
        unsent: Vec<usize>,
        stopped: bool,
    }

    /// A recorder that hands back a short clip of sound for every slide it closes.
    struct Fake(Arc<Mutex<Log>>);

    impl Recorder for Fake {
        fn start(&mut self, camera: bool, microphone: bool) -> Result<(), String> {
            self.0.lock().unwrap().started = Some((camera, microphone));
            Ok(())
        }
        fn cut(&mut self, slide: usize) {
            let mut l = self.0.lock().unwrap();
            l.closed.push(slide);
            l.unsent.push(slide);
        }
        fn stop(&mut self, slide: usize) {
            let mut l = self.0.lock().unwrap();
            l.closed.push(slide);
            l.unsent.push(slide);
            l.stopped = true;
        }
        fn poll(&mut self) -> Vec<(usize, Result<Clip, String>)> {
            let unsent = std::mem::take(&mut self.0.lock().unwrap().unsent);
            unsent
                .into_iter()
                .map(|slide| {
                    let mut w =
                        dais_media::record::ClipWriter::new(None, Some(dais_media::record::AudioSpec { sample_rate: 48_000, channels: 1 })).unwrap();
                    w.push_audio(&vec![0.05; 48_000]);
                    let (bytes, duration_ms) = w.finish().unwrap();
                    (slide, Ok(Clip { bytes, duration_ms }))
                })
                .collect()
        }
        fn preview(&mut self) -> Option<egui::ColorImage> {
            Some(egui::ColorImage::new([4, 3], vec![egui::Color32::GRAY; 12]))
        }
    }

    #[test]
    fn a_recorded_show_puts_each_slides_clip_on_it_in_one_undo_step() {
        let mut session = dais_engine::Session::with_new();
        session.execute("slide.new", &serde_json::json!({})).unwrap();
        session.execute("slide.go", &serde_json::json!({"index": 0})).unwrap();
        let log = Arc::new(Mutex::new(Log::default()));
        let services = crate::Services { recorder: Some(Box::new(Fake(log.clone()))), ..Default::default() };
        let mut app = SlideApp::new(session, services);
        app.ui.presenter_view = false;
        app.ui.record_camera = false;
        let undo_before = app.session.active().unwrap().history.undo.len();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1000.0, 700.0)).with_step_dt(0.25).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        h.state_mut().run("app.record", serde_json::json!({"from": "beginning"})).unwrap();
        h.run_steps(3);
        assert_eq!(log.lock().unwrap().started, Some((false, true)), "the microphone alone, as the Record tab says");
        assert!(h.state().show.as_ref().is_some_and(|s| s.recording));
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(3);
        h.key_press(egui::Key::Escape);
        h.run_steps(6);
        assert!(h.state().show.is_none(), "the show ended");
        let l = log.lock().unwrap();
        assert_eq!(l.closed, vec![0, 1], "a clip for each slide, closed as the show left it");
        assert!(l.stopped);
        drop(l);
        let doc = &h.state().session.active().unwrap().doc;
        for (i, slide) in doc.slides.iter().enumerate() {
            assert_eq!(slide.shapes.iter().filter(|s| s.name == dais_engine::cmd::media::RECORDING).count(), 1, "slide {i} has its recording");
        }
        let labels: Vec<String> = h.state().session.active().unwrap().history.undo.iter().map(|e| e.label.clone()).collect();
        assert_eq!(h.state().session.active().unwrap().history.undo.len(), undo_before + 1, "the whole recording is one undo step: {labels:?}");
    }

    #[test]
    fn record_needs_a_recorder_and_something_to_record() {
        let mut app = SlideApp::new(dais_engine::Session::with_new(), crate::Services::default());
        assert!(!app.can_record());
        assert!(app.start_recording(0).is_err());
        app.services.recorder = Some(Box::new(Fake(Arc::default())));
        app.ui.record_camera = false;
        app.ui.record_microphone = false;
        assert!(app.start_recording(0).is_err(), "with the camera and microphone both off there's nothing to record");
        assert!(app.show.is_none());
    }
}
