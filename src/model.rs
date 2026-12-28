use egui::Color32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    Crop,
    Draw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AspectRatio {
    Bebas,
    Asli,
    Persegi,
    R9_16,
    R16_9,
    R4_5,
    R5_4,
    R3_4,
    R4_3,
    R2_3,
    R3_2,
    R7_5,
    R5_7,
    R21_9,
    R9_21,
}

impl AspectRatio {
    pub const ALL: [AspectRatio; 15] = [
        AspectRatio::Bebas,
        AspectRatio::Asli,
        AspectRatio::Persegi,
        AspectRatio::R9_16,
        AspectRatio::R16_9,
        AspectRatio::R4_5,
        AspectRatio::R5_4,
        AspectRatio::R3_4,
        AspectRatio::R4_3,
        AspectRatio::R2_3,
        AspectRatio::R3_2,
        AspectRatio::R7_5,
        AspectRatio::R5_7,
        AspectRatio::R21_9,
        AspectRatio::R9_21,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AspectRatio::Bebas => "Bebas",
            AspectRatio::Asli => "Asli",
            AspectRatio::Persegi => "Persegi",
            AspectRatio::R9_16 => "9:16",
            AspectRatio::R16_9 => "16:9",
            AspectRatio::R4_5 => "4:5",
            AspectRatio::R5_4 => "5:4",
            AspectRatio::R3_4 => "3:4",
            AspectRatio::R4_3 => "4:3",
            AspectRatio::R2_3 => "2:3",
            AspectRatio::R3_2 => "3:2",
            AspectRatio::R7_5 => "7:5",
            AspectRatio::R5_7 => "5:7",
            AspectRatio::R21_9 => "21:9",
            AspectRatio::R9_21 => "9:21",
        }
    }

    pub fn value(self, img_w: f32, img_h: f32) -> Option<f32> {
        match self {
            AspectRatio::Bebas => None,
            AspectRatio::Asli => Some((img_w / img_h.max(1.0)).max(0.01)),
            AspectRatio::Persegi => Some(1.0),
            AspectRatio::R9_16 => Some(9.0 / 16.0),
            AspectRatio::R16_9 => Some(16.0 / 9.0),
            AspectRatio::R4_5 => Some(4.0 / 5.0),
            AspectRatio::R5_4 => Some(5.0 / 4.0),
            AspectRatio::R3_4 => Some(3.0 / 4.0),
            AspectRatio::R4_3 => Some(4.0 / 3.0),
            AspectRatio::R2_3 => Some(2.0 / 3.0),
            AspectRatio::R3_2 => Some(3.0 / 2.0),
            AspectRatio::R7_5 => Some(7.0 / 5.0),
            AspectRatio::R5_7 => Some(5.0 / 7.0),
            AspectRatio::R21_9 => Some(21.0 / 9.0),
            AspectRatio::R9_21 => Some(9.0 / 21.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CropHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Move,
}

#[derive(Clone, Copy, PartialEq)]
pub struct CropRect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl CropRect {
    pub fn full() -> Self {
        Self {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 1.0,
            max_y: 1.0,
        }
    }

    pub fn fit_aspect(aspect: AspectRatio, img_w: f32, img_h: f32) -> Self {
        if aspect == AspectRatio::Asli || aspect == AspectRatio::Bebas {
            return Self::full();
        }
        let Some(target) = aspect.value(img_w, img_h) else {
            return Self::full();
        };
        let img_ratio = img_w / img_h.max(1.0);
        let (w, h) = if img_ratio > target {
            let crop_h = img_h;
            let crop_w = crop_h * target;
            (crop_w / img_w, 1.0)
        } else {
            let crop_w = img_w;
            let crop_h = crop_w / target;
            (1.0, crop_h / img_h)
        };
        let min_x = (1.0 - w) * 0.5;
        let min_y = (1.0 - h) * 0.5;
        Self {
            min_x,
            min_y,
            max_x: min_x + w,
            max_y: min_y + h,
        }
    }

    pub fn moved(self, dx_norm: f32, dy_norm: f32) -> Self {
        let w = self.max_x - self.min_x;
        let h = self.max_y - self.min_y;
        let min_x = (self.min_x + dx_norm).clamp(0.0, 1.0 - w);
        let min_y = (self.min_y + dy_norm).clamp(0.0, 1.0 - h);
        Self {
            min_x,
            min_y,
            max_x: min_x + w,
            max_y: min_y + h,
        }
    }

    pub fn resized(
        self,
        handle: CropHandle,
        cursor_px: [f32; 2],
        img_w: f32,
        img_h: f32,
        aspect: AspectRatio,
    ) -> Self {
        let x0 = self.min_x * img_w;
        let y0 = self.min_y * img_h;
        let x1 = self.max_x * img_w;
        let y1 = self.max_y * img_h;
        let min_dim = 16.0_f32.min(img_w * 0.25).min(img_h * 0.25).max(1.0);

        let (nx0, ny0, nx1, ny1) = match aspect.value(img_w, img_h) {
            None => match handle {
                CropHandle::TopLeft => (
                    cursor_px[0].clamp(0.0, x1 - min_dim),
                    cursor_px[1].clamp(0.0, y1 - min_dim),
                    x1,
                    y1,
                ),
                CropHandle::TopRight => (
                    x0,
                    cursor_px[1].clamp(0.0, y1 - min_dim),
                    cursor_px[0].clamp(x0 + min_dim, img_w),
                    y1,
                ),
                CropHandle::BottomLeft => (
                    cursor_px[0].clamp(0.0, x1 - min_dim),
                    y0,
                    x1,
                    cursor_px[1].clamp(y0 + min_dim, img_h),
                ),
                CropHandle::BottomRight => (
                    x0,
                    y0,
                    cursor_px[0].clamp(x0 + min_dim, img_w),
                    cursor_px[1].clamp(y0 + min_dim, img_h),
                ),
                CropHandle::Move => (x0, y0, x1, y1),
            },
            Some(r) => {
                let (anchor_x, anchor_y, sign_x, sign_y, max_w, max_h) = match handle {
                    CropHandle::TopLeft => (x1, y1, -1.0, -1.0, x1, y1),
                    CropHandle::TopRight => (x0, y1, 1.0, -1.0, img_w - x0, y1),
                    CropHandle::BottomLeft => (x1, y0, -1.0, 1.0, x1, img_h - y0),
                    CropHandle::BottomRight => (x0, y0, 1.0, 1.0, img_w - x0, img_h - y0),
                    CropHandle::Move => return self,
                };

                let raw_w = ((cursor_px[0] - anchor_x) * sign_x).max(0.0);
                let raw_h = ((cursor_px[1] - anchor_y) * sign_y).max(0.0);
                let desired_w = raw_w.max(raw_h * r);
                let max_allowed_w = max_w.min(max_h * r).max(1.0);
                let min_allowed_w = min_dim.max(min_dim * r).min(max_allowed_w);
                let w = desired_w.clamp(min_allowed_w, max_allowed_w);
                let h = w / r;

                let cx = anchor_x + sign_x * w;
                let cy = anchor_y + sign_y * h;
                (
                    cx.min(anchor_x).clamp(0.0, img_w),
                    cy.min(anchor_y).clamp(0.0, img_h),
                    cx.max(anchor_x).clamp(0.0, img_w),
                    cy.max(anchor_y).clamp(0.0, img_h),
                )
            }
        };

        Self {
            min_x: (nx0 / img_w).clamp(0.0, 1.0),
            min_y: (ny0 / img_h).clamp(0.0, 1.0),
            max_x: (nx1 / img_w).clamp(0.0, 1.0),
            max_y: (ny1 / img_h).clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DrawTool {
    Pencil,
    Line,
    Arrow,
    Rect,
}

impl DrawTool {
    pub fn label(self) -> &'static str {
        match self {
            DrawTool::Pencil => "Pensil",
            DrawTool::Line => "Garis",
            DrawTool::Arrow => "Panah",
            DrawTool::Rect => "Kotak",
        }
    }
}

#[derive(Clone)]
pub struct Stroke {
    pub tool: DrawTool,
    pub color: Color32,
    pub thickness_px: f32,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone)]
pub struct EditorSnapshot {
    pub crop: CropRect,
    pub aspect: AspectRatio,
    pub strokes: Vec<Stroke>,
}
