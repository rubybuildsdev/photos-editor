use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use crate::model::{CropRect, DrawTool, Stroke};

pub fn render_output(source: &RgbaImage, crop: CropRect, strokes: &[Stroke]) -> RgbaImage {
    let mut canvas = source.clone();
    for stroke in strokes {
        rasterize_stroke(&mut canvas, stroke);
    }

    let w = canvas.width();
    let h = canvas.height();
    let x0 = ((crop.min_x * w as f32).round() as i64).clamp(0, w.saturating_sub(1) as i64) as u32;
    let y0 = ((crop.min_y * h as f32).round() as i64).clamp(0, h.saturating_sub(1) as i64) as u32;
    let x1 = ((crop.max_x * w as f32).round() as i64).clamp((x0 + 1) as i64, w as i64) as u32;
    let y1 = ((crop.max_y * h as f32).round() as i64).clamp((y0 + 1) as i64, h as i64) as u32;

    image::imageops::crop_imm(&canvas, x0, y0, x1 - x0, y1 - y0).to_image()
}

pub fn save_image_to_path(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_string());

    if ext == "jpg" || ext == "jpeg" {
        let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        rgb.save_with_format(path, ImageFormat::Jpeg)
            .map_err(|e| format!("Gagal menyimpan JPG: {e}"))
    } else {
        img.save_with_format(path, ImageFormat::Png)
            .map_err(|e| format!("Gagal menyimpan PNG: {e}"))
    }
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Gagal encode PNG: {e}"))?;
    Ok(buf.into_inner())
}

fn rasterize_stroke(img: &mut RgbaImage, stroke: &Stroke) {
    if stroke.points.is_empty() {
        return;
    }
    let rgba = Rgba([
        stroke.color.r(),
        stroke.color.g(),
        stroke.color.b(),
        stroke.color.a(),
    ]);
    let radius = (stroke.thickness_px * 0.5).max(0.5);

    match stroke.tool {
        DrawTool::Pencil => {
            if stroke.points.len() == 1 {
                draw_capsule(img, stroke.points[0], stroke.points[0], radius, rgba);
            } else {
                for pair in stroke.points.windows(2) {
                    draw_capsule(img, pair[0], pair[1], radius, rgba);
                }
            }
        }
        DrawTool::Line => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                draw_capsule(img, a, b, radius, rgba);
            }
        }
        DrawTool::Arrow => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                draw_capsule(img, a, b, radius, rgba);
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len = (dx * dx + dy * dy).sqrt();
                if len > 1.0 {
                    let ux = dx / len;
                    let uy = dy / len;
                    let head_len = (stroke.thickness_px * 4.0).clamp(12.0, len * 0.45);
                    let angle = 0.52_f32;
                    let cos_a = angle.cos();
                    let sin_a = angle.sin();
                    let left = [
                        b[0] - head_len * (ux * cos_a - uy * sin_a),
                        b[1] - head_len * (ux * sin_a + uy * cos_a),
                    ];
                    let right = [
                        b[0] - head_len * (ux * cos_a + uy * sin_a),
                        b[1] - head_len * (-ux * sin_a + uy * cos_a),
                    ];
                    draw_capsule(img, b, left, radius, rgba);
                    draw_capsule(img, b, right, radius, rgba);
                }
            }
        }
        DrawTool::Rect => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                let min_x = a[0].min(b[0]);
                let min_y = a[1].min(b[1]);
                let max_x = a[0].max(b[0]);
                let max_y = a[1].max(b[1]);
                let tl = [min_x, min_y];
                let tr = [max_x, min_y];
                let br = [max_x, max_y];
                let bl = [min_x, max_y];
                draw_capsule(img, tl, tr, radius, rgba);
                draw_capsule(img, tr, br, radius, rgba);
                draw_capsule(img, br, bl, radius, rgba);
                draw_capsule(img, bl, tl, radius, rgba);
            }
        }
    }
}

fn draw_capsule(img: &mut RgbaImage, a: [f32; 2], b: [f32; 2], radius: f32, color: Rgba<u8>) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let pad = radius + 1.5;
    let min_x = (a[0].min(b[0]) - pad).floor().max(0.0) as i32;
    let max_x = (a[0].max(b[0]) + pad).ceil().min((w - 1) as f32) as i32;
    let min_y = (a[1].min(b[1]) - pad).floor().max(0.0) as i32;
    let max_y = (a[1].max(b[1]) + pad).ceil().min((h - 1) as f32) as i32;

    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let ab_len_sq = abx * abx + aby * aby;

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;
            let t = if ab_len_sq > 1e-6 {
                (((x - a[0]) * abx + (y - a[1]) * aby) / ab_len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cx = a[0] + t * abx;
            let cy = a[1] + t * aby;
            let dist = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
            let coverage = (radius + 0.5 - dist).clamp(0.0, 1.0);
            if coverage > 0.0 {
                blend_pixel(img, px as u32, py as u32, color, coverage);
            }
        }
    }
}

fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, src: Rgba<u8>, coverage: f32) {
    let dst = img.get_pixel(x, y);
    let sa = (src[3] as f32 / 255.0) * coverage;
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    let blend = |sc: u8, dc: u8| -> u8 {
        let s = sc as f32 / 255.0;
        let d = dc as f32 / 255.0;
        let out = (s * sa + d * da * (1.0 - sa)) / out_a;
        (out.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    img.put_pixel(
        x,
        y,
        Rgba([
            blend(src[0], dst[0]),
            blend(src[1], dst[1]),
            blend(src[2], dst[2]),
            (out_a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]),
    );
}
