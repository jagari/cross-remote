use anyhow::Result;
use cross_remote_core::discovery::now_ms;
use cross_remote_core::protocol::{FrameEncoding, RemoteVideoConfig, ScreenFrame};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, ImageBuffer, Rgba};
use std::time::{Duration, Instant};

use crate::RawCaptureFrame;

/// Adaptive screen encoder with fast stride-sampled dirty detection and dynamic resizing.
pub struct AdaptiveFrameEncoder {
    seq: u64,
    last_sample_hash: u64,
    last_sent_at: Instant,
}

impl AdaptiveFrameEncoder {
    pub fn new() -> Self {
        Self {
            seq: 0,
            last_sample_hash: 0,
            last_sent_at: Instant::now() - Duration::from_secs(10),
        }
    }

    fn fast_sample_hash(rgba: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        // Sample every 256th byte for ultra-fast change detection (< 0.1ms at 4K)
        let step = (rgba.len() / 8192).max(16);
        let mut idx = 0;
        while idx < rgba.len() {
            hash ^= rgba[idx] as u64;
            hash = hash.wrapping_mul(0x100000001b3);
            idx += step;
        }
        hash
    }

    /// Encodes a raw RGBA capture into a `ScreenFrame`, or returns `Ok(None)` if the frame
    /// is identical to the previous sent frame (saving CPU & network bandwidth).
    pub fn encode_if_changed(
        &mut self,
        raw: RawCaptureFrame,
        cfg: &RemoteVideoConfig,
        force_keyframe: bool,
    ) -> Result<Option<ScreenFrame>> {
        let sample_hash = Self::fast_sample_hash(&raw.rgba);
        let keyframe_due = self.last_sent_at.elapsed() >= Duration::from_secs(2);

        if !force_keyframe && !keyframe_due && sample_hash == self.last_sample_hash {
            return Ok(None);
        }

        let Some(rgba_img) = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(raw.width, raw.height, raw.rgba) else {
            anyhow::bail!("raw capture dimensions do not match RGBA buffer length");
        };

        let mut dyn_img = DynamicImage::ImageRgba8(rgba_img);
        if cfg.max_width > 0 && raw.width > cfg.max_width {
            let new_h = ((raw.height as f64) * (cfg.max_width as f64 / raw.width as f64))
                .round()
                .max(1.0) as u32;
            dyn_img = dyn_img.resize_exact(cfg.max_width, new_h, FilterType::Triangle);
        }

        let rgb = dyn_img.to_rgb8();
        let (out_w, out_h) = rgb.dimensions();

        let quality = cfg.quality.clamp(25, 95);
        let mut jpeg_buf = Vec::with_capacity((out_w * out_h / 6) as usize);
        let mut enc = JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
        enc.encode(&rgb, out_w, out_h, ColorType::Rgb8.into())?;

        self.seq = self.seq.wrapping_add(1);
        self.last_sample_hash = sample_hash;
        self.last_sent_at = Instant::now();

        Ok(Some(ScreenFrame {
            seq: self.seq,
            display_index: cfg.display_index,
            width: out_w,
            height: out_h,
            encoding: FrameEncoding::Jpeg,
            timestamp_ms: now_ms(),
            data: jpeg_buf,
        }))
    }
}

impl Default for AdaptiveFrameEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_frame_and_skips_identical_subsequent_frame() {
        let mut enc = AdaptiveFrameEncoder::new();
        let cfg = RemoteVideoConfig {
            display_index: 0,
            target_fps: 30,
            quality: 70,
            max_width: 640,
            adaptive: true,
        };
        let frame1 = RawCaptureFrame {
            width: 64,
            height: 64,
            rgba: vec![120u8; 64 * 64 * 4],
        };
        let encoded = enc.encode_if_changed(frame1.clone(), &cfg, false).unwrap();
        assert!(encoded.is_some());
        let sf = encoded.unwrap();
        assert_eq!(sf.width, 64);
        assert!(!sf.data.is_empty());

        // Identical frame should be skipped immediately
        let skipped = enc.encode_if_changed(frame1, &cfg, false).unwrap();
        assert!(skipped.is_none());
    }
}
