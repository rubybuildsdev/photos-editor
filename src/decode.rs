use std::path::{Path, PathBuf};

use image::RgbaImage;

pub const OPEN_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "svg", "svgz", "webp", "bmp", "gif", "heic", "heif", "heics", "heifs",
    "hif", "avif", "dng", "cr2", "cr3", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2",
    "pef", "srw", "crw", "x3f", "erf", "kdc", "dcr", "mos", "mrw", "raw",
];

const RAW_EXTENSIONS: &[&str] = &[
    "dng", "cr2", "cr3", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "pef", "srw",
    "crw", "x3f", "erf", "kdc", "dcr", "mos", "mrw", "raw",
];

const HEIF_EXTENSIONS: &[&str] = &["heic", "heif", "heics", "heifs", "hif", "avif"];

pub fn decode_path(path: &Path) -> Result<RgbaImage, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "svg" || ext == "svgz" {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let dir = path.parent().map(|p| p.to_path_buf());
        return decode_svg(&data, dir);
    }
    if HEIF_EXTENSIONS.contains(&ext.as_str()) {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        return decode_heif(&data);
    }
    if RAW_EXTENSIONS.contains(&ext.as_str()) {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        return decode_raw(&data);
    }
    image::open(path)
        .map(|img| img.to_rgba8())
        .map_err(|e| e.to_string())
}

pub fn decode_bytes(bytes: &[u8]) -> Result<RgbaImage, String> {
    if looks_like_svg(bytes) {
        return decode_svg(bytes, None);
    }
    if looks_like_heif(bytes) {
        return decode_heif(bytes);
    }
    match image::load_from_memory(bytes) {
        Ok(img) => Ok(img.to_rgba8()),
        Err(first) => decode_raw(bytes)
            .map_err(|raw| format!("{first}; RAW: {raw}")),
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    trimmed.starts_with('<') && trimmed.contains("<svg")
}

fn looks_like_heif(bytes: &[u8]) -> bool {
    if bytes.len() < 12 || &bytes[4..8] != b"ftyp" {
        return false;
    }
    matches!(
        &bytes[8..12],
        b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"hevm" | b"hevs" | b"mif1"
            | b"mif2" | b"msf1" | b"heif" | b"avif" | b"avis"
    )
}

fn decode_svg(data: &[u8], resources_dir: Option<PathBuf>) -> Result<RgbaImage, String> {
    let opt = resvg::usvg::Options {
        resources_dir,
        ..resvg::usvg::Options::default()
    };
    let font_resolver = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &font_resolver,
        ..resvg::usvg::Resolvers::default()
    };
    let tree = resvg::usvg::Tree::from_data(data, &opt, &resolvers).map_err(|e| e.to_string())?;
    let size = tree.size();
    let longest = size.width().max(size.height());
    if !(longest > 0.0) {
        return Err("ukuran SVG tidak valid".to_string());
    }
    let scale = if longest < 1024.0 {
        1024.0 / longest
    } else if longest > 4096.0 {
        4096.0 / longest
    } else {
        1.0
    };
    let width = ((size.width() * scale).ceil() as u32).max(1);
    let height = ((size.height() * scale).ceil() as u32).max(1);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "ukuran SVG tidak valid".to_string())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.data().to_vec();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            for c in &mut px[..3] {
                *c = (((*c as u32) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "gagal membaca hasil render SVG".to_string())
}

#[cfg(target_os = "linux")]
fn decode_heif(data: &[u8]) -> Result<RgbaImage, String> {
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};

    let lib_heif = LibHeif::new_checked().map_err(|e| e.to_string())?;
    let ctx = HeifContext::read_from_bytes(data).map_err(|e| e.to_string())?;
    let handle = ctx.primary_image_handle().map_err(|e| e.to_string())?;
    let image = lib_heif
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(|e| e.to_string())?;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| "data piksel HEIF tidak ditemukan".to_string())?;
    let width = plane.width;
    let height = plane.height;
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        let start = y * plane.stride;
        let end = start + row;
        if end > plane.data.len() {
            return Err("data piksel HEIF tidak lengkap".to_string());
        }
        rgba.extend_from_slice(&plane.data[start..end]);
    }
    RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "gagal membaca hasil decode HEIF".to_string())
}

#[cfg(not(target_os = "linux"))]
fn decode_heif(_data: &[u8]) -> Result<RgbaImage, String> {
    Err("HEIF/HEIC baru didukung di Linux".to_string())
}

fn decode_raw(data: &[u8]) -> Result<RgbaImage, String> {
    let mut raw = rsraw::RawImage::open(data).map_err(|e| e.to_string())?;
    raw.set_use_camera_wb(true);
    raw.unpack().map_err(|e| e.to_string())?;
    let processed = raw
        .process::<{ rsraw::BIT_DEPTH_8 }>()
        .map_err(|e| e.to_string())?;
    let width = processed.width();
    let height = processed.height();
    let colors = processed.colors() as usize;
    if colors == 0 || colors > 4 {
        return Err(format!("jumlah channel RAW tidak didukung: {colors}"));
    }
    let pixels: &[u8] = &processed;
    let expected = width as usize * height as usize * colors;
    if pixels.len() < expected {
        return Err("data piksel RAW tidak lengkap".to_string());
    }
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for px in pixels[..expected].chunks_exact(colors) {
        match colors {
            1 => rgba.extend_from_slice(&[px[0], px[0], px[0], 255]),
            2 => rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]),
            3 => rgba.extend_from_slice(&[px[0], px[1], px[2], 255]),
            _ => rgba.extend_from_slice(&[px[0], px[1], px[2], px[3]]),
        }
    }
    RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "gagal membaca hasil decode RAW".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn svg_bytes_render() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="600"><rect width="800" height="600" fill="#ff0000"/></svg>"##;
        let img = decode_bytes(svg).expect("svg");
        assert_eq!((img.width(), img.height()), (1024, 768));
    }

    #[test]
    fn raster_bytes_decode() {
        let src = RgbaImage::from_pixel(64, 48, image::Rgba([10, 120, 200, 255]));
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::WebP,
        ] {
            let mut buf = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(src.clone())
                .write_to(&mut buf, format)
                .expect("encode");
            let img = decode_bytes(buf.get_ref()).expect("decode");
            assert_eq!((img.width(), img.height()), (64, 48));
        }
    }

    #[test]
    fn heic_file_decode() {
        let path = Path::new("/tmp/tes-format.heic");
        if !path.exists() {
            return;
        }
        let img = decode_path(path).expect("heic");
        assert_eq!((img.width(), img.height()), (900, 1600));
    }

    #[test]
    fn raw_file_decode() {
        let path = Path::new("/tmp/tes-format.crw");
        if !path.exists() {
            return;
        }
        let img = decode_path(path).expect("raw");
        assert!(img.width() > 1000 && img.height() > 1000);
    }
}
