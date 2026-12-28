use std::borrow::Cow;
use std::io::Write;
use std::process::{Command, Stdio};

use arboard::{Clipboard, ImageData};
use image::RgbaImage;

use crate::render::encode_png;

pub struct ClipboardManager {
    inner: Option<Clipboard>,
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            inner: Clipboard::new().ok(),
        }
    }

    fn ensure_inner(&mut self) -> Option<&mut Clipboard> {
        if self.inner.is_none() {
            self.inner = Clipboard::new().ok();
        }
        self.inner.as_mut()
    }

    pub fn paste_image(&mut self) -> Result<RgbaImage, String> {
        if let Some(cb) = self.ensure_inner() {
            if let Ok(img_data) = cb.get_image() {
                if let Some(rgba) = RgbaImage::from_raw(
                    img_data.width as u32,
                    img_data.height as u32,
                    img_data.bytes.into_owned(),
                ) {
                    return Ok(rgba);
                }
            }
        }

        if is_wayland() {
            if let Ok(rgba) = paste_via_wl_paste() {
                return Ok(rgba);
            }
        }

        Err("Tidak ada gambar di clipboard".to_string())
    }

    pub fn copy_image(&mut self, img: &RgbaImage) -> Result<(), String> {
        let mut arboard_ok = false;
        if let Some(cb) = self.ensure_inner() {
            let data = ImageData {
                width: img.width() as usize,
                height: img.height() as usize,
                bytes: Cow::Borrowed(img.as_raw()),
            };
            if cb.set_image(data).is_ok() {
                arboard_ok = true;
            }
        }

        if is_wayland() {
            if copy_via_wl_copy(img).is_ok() {
                return Ok(());
            }
        }

        if arboard_ok {
            Ok(())
        } else {
            Err("Gagal menyalin gambar ke clipboard".to_string())
        }
    }
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

fn paste_via_wl_paste() -> Result<RgbaImage, String> {
    let types_out = Command::new("wl-paste")
        .arg("--list-types")
        .output()
        .map_err(|e| e.to_string())?;
    let types_str = String::from_utf8_lossy(&types_out.stdout);
    let preferred = [
        "image/png",
        "image/jpeg",
        "image/webp",
        "image/bmp",
        "image/tiff",
    ];
    let mime = preferred
        .iter()
        .find(|&&m| types_str.lines().any(|l| l.trim() == m))
        .copied()
        .unwrap_or("image/png");

    let out = Command::new("wl-paste")
        .args(["--no-newline", "--type", mime])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("wl-paste kosong".to_string());
    }
    let decoded = image::load_from_memory(&out.stdout).map_err(|e| e.to_string())?;
    Ok(decoded.to_rgba8())
}

fn copy_via_wl_copy(img: &RgbaImage) -> Result<(), String> {
    let png = encode_png(img)?;
    let mut child = Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&png).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("wl-copy gagal".to_string())
    }
}
