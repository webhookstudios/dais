//! Recording: camera pictures and microphone sound into an MP4 file (H.264 video, AAC-LC sound),
//! one clip per slide when a slide show is recorded. Pictures arrive whenever the camera has one
//! (each with its time in the clip), so a picture lasts until the next; sound arrives as
//! interleaved f32 samples. A clip with sound only is an `.m4a` (no video track).

use std::io::Cursor;

use craft_audio::aac;
use craft_media::isobmff::{AvcConfig, Brand, Mp4Writer, SampleEntry, TrackConfig, WriteSample, WriterOptions};
use craft_video::h264;

/// Video track timescale: pictures are placed to the millisecond.
const VIDEO_TIMESCALE: u32 = 1000;
/// Sound is encoded at one of AAC's rates; anything else is resampled to 48 kHz.
const AAC_RATES: [u32; 9] = [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000];

/// The picture of a clip: its size (even numbers) and its nominal frame rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoSpec {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

/// The sound of a clip: the microphone's sample rate and channel count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: usize,
}

struct VideoTrack {
    spec: VideoSpec,
    enc: h264::Encoder,
    /// (data, time in ms, keyframe), in decode order (no B-frames, so also display order).
    packets: Vec<(Vec<u8>, i64, bool)>,
    last_ms: Option<i64>,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

struct AudioTrack {
    in_rate: u32,
    in_channels: usize,
    rate: u32,
    channels: usize,
    enc: aac::Encoder,
    frames: Vec<Vec<u8>>,
    /// Resampler position (in input frames) and the last input frame, for linear interpolation.
    pos: f64,
    prev: Vec<f32>,
    planar: Vec<Vec<f32>>,
}

/// One clip being written.
pub struct ClipWriter {
    video: Option<VideoTrack>,
    audio: Option<AudioTrack>,
}

impl ClipWriter {
    /// A clip with a picture, sound, or both (at least one).
    pub fn new(video: Option<VideoSpec>, audio: Option<AudioSpec>) -> Result<ClipWriter, String> {
        if video.is_none() && audio.is_none() {
            return Err("nothing to record".into());
        }
        let video = match video {
            Some(spec) => {
                if spec.width < 16 || spec.height < 16 || spec.width % 2 != 0 || spec.height % 2 != 0 {
                    return Err(format!("unusable picture size {}x{}", spec.width, spec.height));
                }
                let mut cfg = h264::EncoderConfig::new(spec.width, spec.height, spec.fps.clamp(1, 60), 1);
                // Fast and plain: no B-frames (pictures come at uneven times), a keyframe every two
                // seconds so seeking stays quick, and a quality a talking head needs.
                cfg.profile = h264::Profile::Main;
                cfg.preset = h264::Preset::Speed;
                cfg.rate = h264::RateControl::Crf(24.0);
                cfg.bframes = 0;
                cfg.keyint = spec.fps.clamp(1, 60) * 2;
                cfg.scenecut = false;
                cfg.aud = false;
                cfg.format = h264::PacketFormat::LengthPrefixed;
                // Two threads at most: the slide show and the camera preview need the rest.
                cfg.threads = 2;
                let enc = h264::Encoder::new(cfg).map_err(|e| e.to_string())?;
                let (w, h) = (spec.width as usize, spec.height as usize);
                Some(VideoTrack {
                    spec,
                    enc,
                    packets: Vec::new(),
                    last_ms: None,
                    y: vec![0; w * h],
                    u: vec![128; w / 2 * (h / 2)],
                    v: vec![128; w / 2 * (h / 2)],
                })
            }
            None => None,
        };
        let audio = match audio {
            Some(a) => {
                let in_channels = a.channels.max(1);
                let channels = in_channels.min(2);
                let rate = if AAC_RATES.contains(&a.sample_rate) { a.sample_rate } else { 48_000 };
                let enc = aac::Encoder::new(aac::EncoderConfig::cbr(rate, channels, 64_000 * channels as u32)).map_err(|e| e.to_string())?;
                Some(AudioTrack {
                    in_rate: a.sample_rate.max(1),
                    in_channels,
                    rate,
                    channels,
                    enc,
                    frames: Vec::new(),
                    pos: 0.0,
                    prev: vec![0.0; in_channels],
                    planar: vec![Vec::new(); channels],
                })
            }
            None => None,
        };
        Ok(ClipWriter { video, audio })
    }

    /// Whether the clip has a picture.
    pub fn has_video(&self) -> bool {
        self.video.is_some()
    }

    /// A camera picture (RGB, 3 bytes a pixel, `w` × `h`) at `ms` into the clip, scaled and
    /// cropped to fill the clip's picture. A picture no later than the last one is skipped.
    pub fn push_rgb(&mut self, rgb: &[u8], w: usize, h: usize, ms: i64) -> Result<(), String> {
        let Some(v) = self.video.as_mut() else { return Ok(()) };
        if w == 0 || h == 0 || rgb.len() < w * h * 3 || v.last_ms.is_some_and(|l| ms <= l) {
            return Ok(());
        }
        let (cw, ch) = (v.spec.width as usize, v.spec.height as usize);
        rgb_to_i420((rgb, w, h), (cw, ch), (&mut v.y, &mut v.u, &mut v.v));
        let frame = h264::YuvFrame { y: &v.y, u: &v.u, v: &v.v, y_stride: cw, uv_stride: cw / 2 };
        // The clip's sound starts at 0, but a camera can take seconds to send its first picture:
        // hold that picture from 0 so the picture lines up with the sound.
        if v.last_ms.is_none() && ms > 0 {
            let packets = v.enc.encode(&frame, 0).map_err(|e| e.to_string())?;
            v.packets.extend(packets.into_iter().map(|p| (p.data, p.pts, p.keyframe)));
        }
        let packets = v.enc.encode(&frame, ms).map_err(|e| e.to_string())?;
        v.packets.extend(packets.into_iter().map(|p| (p.data, p.pts, p.keyframe)));
        v.last_ms = Some(ms);
        Ok(())
    }

    /// Microphone sound: interleaved samples (±1.0) at the clip's input rate and channel count.
    pub fn push_audio(&mut self, interleaved: &[f32]) {
        let Some(a) = self.audio.as_mut() else { return };
        let n = interleaved.len() / a.in_channels;
        let step = a.in_rate as f64 / a.rate as f64;
        let frame = |i: usize, c: usize| interleaved[i * a.in_channels + c.min(a.in_channels - 1)];
        for c in a.planar.iter_mut() {
            c.clear();
        }
        // Linear resampling (a no-op walk when the rates match); `pos` runs over the input, with
        // −1 meaning the last frame of the previous buffer.
        while a.pos < n as f64 {
            let i = a.pos.floor() as isize;
            let t = (a.pos - i as f64) as f32;
            for c in 0..a.channels {
                let s0 = if i < 0 { a.prev[c.min(a.in_channels - 1)] } else { frame(i as usize, c) };
                let s1 = if i + 1 < n as isize { frame((i + 1) as usize, c) } else { s0 };
                a.planar[c].push(s0 + (s1 - s0) * t);
            }
            a.pos += step;
        }
        a.pos -= n as f64;
        if n > 0 {
            for c in 0..a.in_channels {
                a.prev[c] = frame(n - 1, c);
            }
        }
        let refs: Vec<&[f32]> = a.planar.iter().map(Vec::as_slice).collect();
        let out = a.enc.encode(&refs);
        a.frames.extend(out);
    }

    /// The clip as MP4 bytes, and its length in milliseconds.
    pub fn finish(mut self) -> Result<(Vec<u8>, u64), String> {
        let mut w = Mp4Writer::new(Cursor::new(Vec::new()), WriterOptions::new(Brand::Mp4)).map_err(|e| e.to_string())?;
        let mut length_ms = 0u64;
        if let Some(mut v) = self.video.take() {
            v.packets.extend(v.enc.flush().into_iter().map(|p| (p.data, p.pts, p.keyframe)));
            if !v.packets.is_empty() {
                let (sps, pps) = v.enc.sps_pps();
                let entry = SampleEntry::avc(AvcConfig::new(vec![sps], vec![pps], 4), v.spec.width as u16, v.spec.height as u16);
                let track = w.add_track(TrackConfig::new(entry, VIDEO_TIMESCALE)).map_err(|e| e.to_string())?;
                let frame_ms = (1000 / v.spec.fps.max(1)).max(1) as i64;
                for k in 0..v.packets.len() {
                    let (data, t, key) = &v.packets[k];
                    let next = v.packets.get(k + 1).map_or(t + frame_ms, |p| p.1);
                    let duration = (next - t).clamp(1, 60_000) as u32;
                    w.write_sample(track, WriteSample { data, duration, composition_offset: 0, is_sync: *key }).map_err(|e| e.to_string())?;
                    length_ms = length_ms.max((next).max(0) as u64);
                }
            }
        }
        if let Some(mut a) = self.audio.take() {
            a.frames.extend(a.enc.flush());
            if !a.frames.is_empty() {
                let entry = SampleEntry::aac(a.enc.audio_specific_config(), a.channels as u32, a.rate);
                let mut cfg = TrackConfig::new(entry, a.rate);
                cfg.media_start = Some(i64::from(a.enc.priming_samples()));
                let track = w.add_track(cfg).map_err(|e| e.to_string())?;
                for f in &a.frames {
                    w.write_sample(track, WriteSample { data: f, duration: aac::FRAME_LEN as u32, composition_offset: 0, is_sync: true })
                        .map_err(|e| e.to_string())?;
                }
                let samples = (a.frames.len() * aac::FRAME_LEN) as u64;
                length_ms = length_ms.max((samples.saturating_sub(u64::from(a.enc.priming_samples()))) * 1000 / u64::from(a.rate));
            }
        }
        if length_ms == 0 {
            return Err("nothing was recorded".into());
        }
        let bytes = w.finish_faststart().map_err(|e| e.to_string())?.into_inner();
        Ok((bytes, length_ms))
    }
}

/// `src` (RGB, `sw` × `sh`) scaled to cover `dw` × `dh` (cropping the overflow, centred) as
/// BT.601 limited-range 4:2:0.
fn rgb_to_i420((src, sw, sh): (&[u8], usize, usize), (dw, dh): (usize, usize), (y, u, v): (&mut [u8], &mut [u8], &mut [u8])) {
    let k = (dw as f64 / sw as f64).max(dh as f64 / sh as f64);
    let (ox, oy) = ((sw as f64 * k - dw as f64) / 2.0, (sh as f64 * k - dh as f64) / 2.0);
    let px = |x: usize, yy: usize| -> (f32, f32, f32) {
        let sx = (((x as f64 + 0.5 + ox) / k) as usize).min(sw - 1);
        let sy = (((yy as f64 + 0.5 + oy) / k) as usize).min(sh - 1);
        let i = (sy * sw + sx) * 3;
        (f32::from(src[i]), f32::from(src[i + 1]), f32::from(src[i + 2]))
    };
    let luma = |(r, g, b): (f32, f32, f32)| (16.0 + 0.257 * r + 0.504 * g + 0.098 * b).round().clamp(0.0, 255.0) as u8;
    for yy in 0..dh {
        for x in 0..dw {
            y[yy * dw + x] = luma(px(x, yy));
        }
    }
    let cw = dw / 2;
    for cy in 0..dh / 2 {
        for cx in 0..cw {
            let mut acc = (0.0, 0.0, 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (r, g, b) = px(cx * 2 + dx, cy * 2 + dy);
                acc = (acc.0 + r / 4.0, acc.1 + g / 4.0, acc.2 + b / 4.0);
            }
            let (r, g, b) = acc;
            u[cy * cw + cx] = (128.0 - 0.148 * r - 0.291 * g + 0.439 * b).round().clamp(0.0, 255.0) as u8;
            v[cy * cw + cx] = (128.0 + 0.439 * r - 0.368 * g - 0.071 * b).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn tone(rate: u32, secs: f64, channels: usize) -> Vec<f32> {
        let n = (rate as f64 * secs) as usize;
        (0..n).flat_map(|i| std::iter::repeat_n((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.3, channels)).collect()
    }

    #[test]
    fn a_camera_and_microphone_clip_plays_back_for_as_long_as_it_was_recorded() {
        let mut w =
            ClipWriter::new(Some(VideoSpec { width: 320, height: 180, fps: 15 }), Some(AudioSpec { sample_rate: 44_100, channels: 1 })).unwrap();
        // Pictures at uneven times from a 4:3 camera; sound in uneven buffers.
        let rgb: Vec<u8> = (0..320 * 240).flat_map(|i| [(i % 255) as u8, 90, 200]).collect();
        for ms in [0, 70, 130, 200, 260, 340, 400, 470, 530, 600, 660, 730, 800, 870, 930, 1000] {
            w.push_rgb(&rgb, 320, 240, ms).unwrap();
        }
        let sound = tone(44_100, 1.0, 1);
        for chunk in sound.chunks(1234) {
            w.push_audio(chunk);
        }
        let (bytes, ms) = w.finish().unwrap();
        assert!((900..=1200).contains(&ms), "length {ms}");
        let bytes = std::sync::Arc::new(bytes);
        let info = crate::probe(&bytes).unwrap();
        let v = info.video.as_ref().unwrap();
        assert_eq!((v.width, v.height), (320, 180));
        assert!(v.decodable, "our own decoder reads the picture back");
        assert!(info.audio.is_some(), "the sound is there too");
        assert!(info.playable());
        assert!(crate::poster_png(&bytes, 0.0).is_ok(), "a picture decodes");
    }

    #[test]
    fn a_microphone_only_clip_is_sound_at_a_rate_aac_takes() {
        // 50 kHz is no AAC rate: the sound is resampled, and lasts as long all the same.
        let mut w = ClipWriter::new(None, Some(AudioSpec { sample_rate: 50_000, channels: 2 })).unwrap();
        for chunk in tone(50_000, 2.0, 2).chunks(4000) {
            w.push_audio(chunk);
        }
        let (bytes, ms) = w.finish().unwrap();
        assert!((1900..=2100).contains(&ms), "length {ms}");
        let bytes = std::sync::Arc::new(bytes);
        let info = crate::probe(&bytes).unwrap();
        assert!(info.video.is_none() && info.audio.is_some());
        let pcm = crate::audio::decode(&bytes).unwrap();
        assert!(pcm.samples.iter().any(|s| s.abs() > 0.1), "the tone decodes back");
    }

    #[test]
    fn a_camera_that_wakes_late_still_starts_its_picture_with_the_sound() {
        let mut w = ClipWriter::new(Some(VideoSpec { width: 64, height: 36, fps: 10 }), None).unwrap();
        let rgb = vec![200u8; 64 * 36 * 3];
        for ms in [2500, 2600, 2700] {
            w.push_rgb(&rgb, 64, 36, ms).unwrap();
        }
        let v = w.video.as_ref().unwrap();
        assert_eq!(v.packets.first().map(|p| p.1), Some(0), "the first picture is held from the start");
        assert_eq!(v.packets.len(), 4);
    }

    #[test]
    fn an_empty_clip_says_so() {
        let w = ClipWriter::new(Some(VideoSpec { width: 64, height: 64, fps: 15 }), None).unwrap();
        assert!(w.finish().is_err());
        assert!(ClipWriter::new(None, None).is_err());
    }
}
