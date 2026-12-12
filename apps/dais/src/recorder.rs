//! The camera and microphone for recording slide shows ([`dais_ui_egui::record::Recorder`]).
//!
//! Three threads per recording: the camera's (nokhwa: V4L2 on Linux, Media Foundation on Windows,
//! AVFoundation on macOS) reads pictures, cpal's calls back with microphone sound, and the writer
//! encodes both into the current slide's clip ([`dais_media::record::ClipWriter`]) as they arrive,
//! so closing a clip at a slide change only writes the file. A picture the writer can't keep up
//! with is dropped (the previous one lasts longer); sound is never dropped.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dais_media::record::{AudioSpec, ClipWriter, VideoSpec};
use dais_ui_egui::record::{Clip, Recorder};

/// The recorded picture: 16:9, small enough to encode live, big enough for a corner of a slide.
const VIDEO: VideoSpec = VideoSpec { width: 640, height: 360, fps: 30 };
/// Pictures waiting for the writer beyond which new ones are dropped.
const MAX_QUEUED_FRAMES: usize = 4;

enum Msg {
    Frame { rgb: Vec<u8>, w: usize, h: usize, at: Instant },
    Audio(Vec<f32>),
    Cut(usize),
    Stop(usize),
}

type Finished = (usize, Result<Clip, String>);

struct Live {
    to_writer: Sender<Msg>,
    stop_camera: Arc<AtomicBool>,
    camera: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
    /// Kept alive while recording; dropping it stops the microphone.
    microphone: Option<cpal::Stream>,
}

pub struct DeviceRecorder {
    live: Option<Live>,
    finished_tx: Sender<Finished>,
    finished_rx: Receiver<Finished>,
}

impl Default for DeviceRecorder {
    fn default() -> Self {
        let (finished_tx, finished_rx) = channel();
        DeviceRecorder { live: None, finished_tx, finished_rx }
    }
}

impl Recorder for DeviceRecorder {
    fn start(&mut self, camera: bool, microphone: bool) -> Result<(), String> {
        if let Some(old) = self.live.take() {
            finish(old, None);
        }
        let (to_writer, from_devices) = channel::<Msg>();
        let queued = Arc::new(AtomicUsize::new(0));
        // The microphone first: its sample rate and channels are the clip's.
        let (mic, audio) = if microphone {
            let (stream, spec) = open_microphone(to_writer.clone())?;
            (Some(stream), Some(spec))
        } else {
            (None, None)
        };
        let stop_camera = Arc::new(AtomicBool::new(false));
        let camera_thread = if camera { Some(open_camera(to_writer.clone(), queued.clone(), stop_camera.clone())?) } else { None };
        let video = camera.then_some(VIDEO);
        let finished = self.finished_tx.clone();
        let writer = std::thread::Builder::new()
            .name("dais-record-writer".into())
            .spawn(move || write_clips(from_devices, video, audio, queued, finished))
            .map_err(|e| format!("couldn't start recording ({e})"))?;
        if let Some(s) = &mic {
            s.play().map_err(|e| format!("the microphone didn't start ({e})"))?;
        }
        self.live = Some(Live { to_writer, stop_camera, camera: camera_thread, writer: Some(writer), microphone: mic });
        Ok(())
    }

    fn cut(&mut self, slide: usize) {
        if let Some(l) = &self.live {
            let _ = l.to_writer.send(Msg::Cut(slide));
        }
    }

    fn stop(&mut self, slide: usize) {
        if let Some(l) = self.live.take() {
            finish(l, Some(slide));
        }
    }

    fn poll(&mut self) -> Vec<(usize, Result<Clip, String>)> {
        self.finished_rx.try_iter().collect()
    }
}

/// Stop the devices, then let the writer close the last clip (as `slide`'s; none: thrown away).
/// The writer thread is left to finish on its own; its clip arrives through `poll`.
fn finish(mut l: Live, slide: Option<usize>) {
    drop(l.microphone.take());
    l.stop_camera.store(true, Ordering::Relaxed);
    if let Some(c) = l.camera.take() {
        let _ = c.join();
    }
    let _ = l.to_writer.send(match slide {
        Some(s) => Msg::Stop(s),
        None => Msg::Stop(usize::MAX),
    });
    drop(l.writer.take());
}

fn write_clips(rx: Receiver<Msg>, video: Option<VideoSpec>, audio: Option<AudioSpec>, queued: Arc<AtomicUsize>, finished: Sender<Finished>) {
    let new = || ClipWriter::new(video, audio);
    let mut clip = new();
    let mut start = Instant::now();
    let mut failed: Option<String> = None;
    for msg in rx {
        match msg {
            Msg::Frame { rgb, w, h, at } => {
                queued.fetch_sub(1, Ordering::Relaxed);
                if let Ok(c) = clip.as_mut() {
                    let ms = at.saturating_duration_since(start).as_millis() as i64;
                    if let Err(e) = c.push_rgb(&rgb, w, h, ms) {
                        failed.get_or_insert(e);
                    }
                }
            }
            Msg::Audio(samples) => {
                if let Ok(c) = clip.as_mut() {
                    c.push_audio(&samples);
                }
            }
            Msg::Cut(slide) | Msg::Stop(slide) => {
                let stop = matches!(msg, Msg::Stop(_));
                let done = std::mem::replace(&mut clip, if stop { Err(String::new()) } else { new() });
                start = Instant::now();
                let result = match (done, failed.take()) {
                    (_, Some(e)) => Err(e),
                    (Ok(c), None) => c.finish().map(|(bytes, duration_ms)| Clip { bytes, duration_ms }),
                    (Err(e), None) => Err(e),
                };
                if slide != usize::MAX {
                    let _ = finished.send((slide, result));
                }
                if stop {
                    return;
                }
            }
        }
    }
}

fn open_microphone(to_writer: Sender<Msg>) -> Result<(cpal::Stream, AudioSpec), String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("no microphone was found")?;
    let config = device.default_input_config().map_err(|e| format!("the microphone can't be used ({e})"))?;
    let spec = AudioSpec { sample_rate: config.sample_rate().0, channels: usize::from(config.channels()) };
    let err = |e: cpal::StreamError| log::warn!("microphone: {e}");
    let stream_config: cpal::StreamConfig = config.clone().into();
    macro_rules! input {
        ($t:ty, $to_f32:expr) => {{
            let tx = to_writer.clone();
            device.build_input_stream(
                &stream_config,
                move |data: &[$t], _: &cpal::InputCallbackInfo| {
                    let _ = tx.send(Msg::Audio(data.iter().map($to_f32).collect()));
                },
                err,
                None,
            )
        }};
    }
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => input!(f32, |s: &f32| *s),
        cpal::SampleFormat::I16 => input!(i16, |s: &i16| f32::from(*s) / 32_768.0),
        cpal::SampleFormat::U16 => input!(u16, |s: &u16| (f32::from(*s) - 32_768.0) / 32_768.0),
        cpal::SampleFormat::I32 => input!(i32, |s: &i32| *s as f32 / 2_147_483_648.0),
        other => return Err(format!("the microphone's sample format ({other}) isn't supported")),
    }
    .map_err(|e| format!("the microphone can't be used ({e})"))?;
    Ok((stream, spec))
}

/// Open the first camera and start its thread. Errors (no camera, access refused) come back here.
fn open_camera(to_writer: Sender<Msg>, queued: Arc<AtomicUsize>, stop: Arc<AtomicBool>) -> Result<JoinHandle<()>, String> {
    let (ready_tx, ready_rx) = channel::<Result<(), String>>();
    let handle = std::thread::Builder::new()
        .name("dais-record-camera".into())
        .spawn(move || {
            let mut cam = match camera() {
                Ok(c) => {
                    let _ = ready_tx.send(Ok(()));
                    c
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            while !stop.load(Ordering::Relaxed) {
                let Ok(frame) = cam.frame() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let at = Instant::now();
                // A camera waking up can hand over pictures that are still empty, or only partly
                // filled: zero bytes, which decode to a flat green. Leave those out.
                if has_empty_patch(frame.buffer()) {
                    continue;
                }
                let Ok(img) = frame.decode_image::<nokhwa::pixel_format::RgbFormat>() else { continue };
                let (w, h) = (img.width() as usize, img.height() as usize);
                let rgb = img.into_raw();
                if queued.load(Ordering::Relaxed) < MAX_QUEUED_FRAMES {
                    queued.fetch_add(1, Ordering::Relaxed);
                    if to_writer.send(Msg::Frame { rgb, w, h, at }).is_err() {
                        break;
                    }
                }
            }
            let _ = cam.stop_stream();
        })
        .map_err(|e| format!("couldn't start the camera ({e})"))?;
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(())) => Ok(handle),
        Ok(Err(e)) => {
            let _ = handle.join();
            Err(e)
        }
        Err(_) => Err("the camera didn't answer".into()),
    }
}

/// The first camera, streaming at about 640 × 360 (uncompressed where the camera offers it: some
/// cameras send compressed pictures slowly or not at all at this size).
fn camera() -> Result<nokhwa::Camera, String> {
    use nokhwa::utils::{CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType, Resolution};
    // macOS asks the person for camera access the first time (Info.plist says why).
    #[cfg(target_os = "macos")]
    nokhwa::nokhwa_initialize(|granted| log::info!("camera access granted: {granted}"));
    let first = nokhwa::query(nokhwa::utils::ApiBackend::Auto)
        .map_err(|e| format!("cameras can't be listed ({e})"))?
        .into_iter()
        .map(|c| c.index().clone())
        .min_by_key(|i| match i {
            CameraIndex::Index(n) => *n,
            CameraIndex::String(_) => u32::MAX,
        })
        .ok_or("no camera was found")?;
    let mut last = String::new();
    for format in [FrameFormat::YUYV, FrameFormat::NV12, FrameFormat::MJPEG] {
        let want = CameraFormat::new(Resolution::new(VIDEO.width, VIDEO.height), format, VIDEO.fps);
        match nokhwa::Camera::new(first.clone(), RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::Closest(want))) {
            Ok(mut cam) => match cam.open_stream() {
                Ok(()) => return Ok(cam),
                Err(e) => last = e.to_string(),
            },
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("the camera can't be used ({last})"))
}

/// Whether a raw camera picture has a stretch of zero bytes (an empty or half-written buffer):
/// it is cut into 16 bands and each is sampled.
fn has_empty_patch(raw: &[u8]) -> bool {
    if raw.len() < 64 {
        return true;
    }
    raw.chunks(raw.len().div_ceil(16)).any(|band| band.iter().step_by(7).all(|b| *b == 0))
}

#[cfg(test)]
mod tests {
    use super::has_empty_patch;

    #[test]
    fn empty_and_half_filled_pictures_are_left_out() {
        let full: Vec<u8> = (0..640 * 360 * 2).map(|i| (i % 200 + 16) as u8).collect();
        assert!(!has_empty_patch(&full), "a real picture is kept");
        assert!(has_empty_patch(&vec![0; 640 * 360 * 2]), "an empty one isn't");
        let mut half = full.clone();
        half[640 * 360..].fill(0);
        assert!(has_empty_patch(&half), "nor one written only halfway");
        // Dark rows in a real picture still have nonzero bytes (YUYV chroma sits near 128).
        let dark: Vec<u8> = (0..640 * 360 * 2).map(|i| if i % 2 == 0 { 0 } else { 128 }).collect();
        assert!(!has_empty_patch(&dark), "a black picture is still a picture");
    }
}
