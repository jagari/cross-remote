use anyhow::{Context, Result};
use arboard::{Clipboard, ImageData};
use cross_remote_core::protocol::ClipboardPayload;
use image::{ImageBuffer, Rgba};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::io::Cursor;

/// Stateful clipboard bridge with SHA-256 loop prevention so updates received
/// from the remote machine are never echoed back.
pub struct ClipboardBridge {
    last_hash: Option<[u8; 32]>,
}

impl ClipboardBridge {
    pub fn new() -> Self {
        let mut bridge = Self { last_hash: None };
        // Seed initial hash so startup does not blast stale clipboard immediately
        if let Ok(Some((_, hash))) = bridge.read_current_with_hash() {
            bridge.last_hash = Some(hash);
        }
        bridge
    }

    fn hash_bytes(tag: u8, bytes: &[u8]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update([tag]);
        hasher.update(bytes);
        hasher.finalize().into()
    }

    fn read_current_with_hash(&self) -> Result<Option<(ClipboardPayload, [u8; 32])>> {
        let mut cb = Clipboard::new().context("failed to open OS clipboard")?;

        // Check text first (fast path)
        if let Ok(text) = cb.get_text() {
            if !text.is_empty() && text.len() <= 4 * 1024 * 1024 {
                let hash = Self::hash_bytes(1, text.as_bytes());
                return Ok(Some((ClipboardPayload::Text(text), hash)));
            }
        }

        // Check image (screenshots / copied images)
        if let Ok(img) = cb.get_image() {
            if img.width > 0 && img.height > 0 && img.bytes.len() <= 32 * 1024 * 1024 {
                let hash = Self::hash_bytes(2, &img.bytes);
                if Some(hash) == self.last_hash {
                    return Ok(None);
                }
                let rgba_buf: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(
                    img.width as u32,
                    img.height as u32,
                    img.bytes.into_owned(),
                )
                .context("invalid clipboard RGBA dimensions")?;

                let mut png_bytes = Vec::new();
                let mut cursor = Cursor::new(&mut png_bytes);
                rgba_buf.write_to(&mut cursor, image::ImageFormat::Png)?;

                return Ok(Some((
                    ClipboardPayload::ImagePng {
                        width: img.width as u32,
                        height: img.height as u32,
                        png_bytes,
                    },
                    hash,
                )));
            }
        }

        Ok(None)
    }

    /// Polls OS clipboard and returns `Some(payload)` only if changed since last check or apply.
    pub fn poll_change(&mut self) -> Result<Option<ClipboardPayload>> {
        let Some((payload, hash)) = self.read_current_with_hash()? else {
            return Ok(None);
        };
        if self.last_hash == Some(hash) {
            return Ok(None);
        }
        self.last_hash = Some(hash);
        Ok(Some(payload))
    }

    /// Applies an incoming remote clipboard payload to the local OS clipboard.
    pub fn apply_remote(&mut self, payload: &ClipboardPayload) -> Result<()> {
        let mut cb = Clipboard::new().context("failed to open OS clipboard")?;
        match payload {
            ClipboardPayload::Text(text) => {
                self.last_hash = Some(Self::hash_bytes(1, text.as_bytes()));
                cb.set_text(text.clone())?;
            }
            ClipboardPayload::ImagePng { png_bytes, .. } => {
                let decoded = image::load_from_memory(png_bytes)?.to_rgba8();
                let (w, h) = decoded.dimensions();
                let raw = decoded.into_raw();
                self.last_hash = Some(Self::hash_bytes(2, &raw));
                cb.set_image(ImageData {
                    width: w as usize,
                    height: h as usize,
                    bytes: Cow::Owned(raw),
                })?;
            }
        }
        Ok(())
    }
}

impl Default for ClipboardBridge {
    fn default() -> Self {
        Self::new()
    }
}
