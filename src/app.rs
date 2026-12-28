use std::path::{Path, PathBuf};

use egui::{
    Align, Color32, ColorImage, CornerRadius, CursorIcon, Frame, Key, Layout, Margin, Painter,
    Pos2, Rect, RichText, Sense, Shape, Stroke as EguiStroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};
use image::RgbaImage;

use crate::clipboard::ClipboardManager;
use crate::decode::{decode_bytes, decode_path, OPEN_EXTENSIONS};
use crate::model::{AspectRatio, CropHandle, CropRect, DrawTool, EditorSnapshot, Stroke, ToolMode};
use crate::render::{render_output, save_image_to_path};

const BG_CANVAS: Color32 = Color32::from_rgb(24, 24, 24);
const BG_PANEL: Color32 = Color32::from_rgb(32, 32, 32);
const BG_TOOLBAR: Color32 = Color32::from_rgb(28, 28, 28);
const BG_TILE: Color32 = Color32::from_rgb(44, 44, 44);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(56, 56, 56);
const ACCENT: Color32 = Color32::from_rgb(96, 205, 255);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 242);
const TEXT_MUTED: Color32 = Color32::from_rgb(160, 160, 160);

const PALETTE: [Color32; 8] = [
    Color32::from_rgb(239, 68, 68),
    Color32::from_rgb(249, 115, 22),
    Color32::from_rgb(250, 204, 21),
    Color32::from_rgb(34, 197, 94),
    Color32::from_rgb(59, 130, 246),
    Color32::from_rgb(168, 85, 247),
    Color32::from_rgb(255, 255, 255),
    Color32::from_rgb(18, 18, 18),
];

pub struct PhotosEditorApp {
    source: Option<RgbaImage>,
    texture: Option<TextureHandle>,
    mode: ToolMode,
    aspect: AspectRatio,
    crop: CropRect,
    active_handle: Option<CropHandle>,
    drag_start_crop: Option<CropRect>,
    drag_start_pos: Option<Pos2>,
    draw_tool: DrawTool,
    draw_color: Color32,
    draw_thickness: f32,
    strokes: Vec<Stroke>,
    active_stroke: Option<Stroke>,
    undo_stack: Vec<EditorSnapshot>,
    clipboard: ClipboardManager,
    status: String,
}

impl PhotosEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_path: Option<PathBuf>) -> Self {
        apply_dark_theme(&cc.egui_ctx);
        let mut app = Self {
            source: None,
            texture: None,
            mode: ToolMode::Crop,
            aspect: AspectRatio::Bebas,
            crop: CropRect::full(),
            active_handle: None,
            drag_start_crop: None,
            drag_start_pos: None,
            draw_tool: DrawTool::Pencil,
            draw_color: PALETTE[0],
            draw_thickness: 4.0,
            strokes: Vec::new(),
            active_stroke: None,
            undo_stack: Vec::new(),
            clipboard: ClipboardManager::new(),
            status: String::new(),
        };
        if let Some(path) = initial_path {
            app.load_from_path(&cc.egui_ctx, &path);
        }
        app
    }

    fn load_rgba(&mut self, ctx: &egui::Context, img: RgbaImage, message: &str) {
        let size = [img.width() as usize, img.height() as usize];
        let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let texture = ctx.load_texture("editor_photo", color_image, TextureOptions::LINEAR);
        self.source = Some(img);
        self.texture = Some(texture);
        self.aspect = AspectRatio::Bebas;
        self.crop = CropRect::full();
        self.strokes.clear();
        self.active_stroke = None;
        self.undo_stack.clear();
        self.status = message.to_string();
    }

    fn open_file_dialog(&mut self, ctx: &egui::Context) {
        let file = rfd::FileDialog::new()
            .add_filter("Gambar", OPEN_EXTENSIONS)
            .pick_file();
        if let Some(path) = file {
            self.load_from_path(ctx, &path);
        }
    }

    fn load_from_path(&mut self, ctx: &egui::Context, path: &Path) {
        match decode_path(path) {
            Ok(img) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("gambar");
                self.load_rgba(ctx, img, &format!("Dibuka: {name}"));
            }
            Err(e) => {
                self.status = format!("Gagal membuka gambar: {e}");
            }
        }
    }

    fn paste_clipboard(&mut self, ctx: &egui::Context) {
        match self.clipboard.paste_image() {
            Ok(img) => self.load_rgba(ctx, img, "Gambar ditempel dari clipboard"),
            Err(e) => self.status = e,
        }
    }

    fn copy_result(&mut self) {
        let Some(src) = &self.source else {
            return;
        };
        let out = render_output(src, self.crop, &self.strokes);
        match self.clipboard.copy_image(&out) {
            Ok(()) => self.status = format!("Disalin ({}x{})", out.width(), out.height()),
            Err(e) => self.status = e,
        }
    }

    fn save_result(&mut self) {
        let Some(src) = &self.source else {
            return;
        };
        let file = rfd::FileDialog::new()
            .set_file_name("edited.png")
            .add_filter("PNG", &["png"])
            .add_filter("JPEG", &["jpg", "jpeg"])
            .save_file();
        let Some(path) = file else {
            return;
        };
        let out = render_output(src, self.crop, &self.strokes);
        match save_image_to_path(&out, &path) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file");
                self.status = format!("Tersimpan: {name}");
            }
            Err(e) => self.status = e,
        }
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(EditorSnapshot {
            crop: self.crop,
            aspect: self.aspect,
            strokes: self.strokes.clone(),
        });
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.crop = prev.crop;
            self.aspect = prev.aspect;
            self.strokes = prev.strokes;
            self.active_stroke = None;
            self.status = "Undo".to_string();
        }
    }

    fn select_aspect(&mut self, aspect: AspectRatio) {
        let Some((w, h)) = self.source.as_ref().map(|s| (s.width() as f32, s.height() as f32)) else {
            self.aspect = aspect;
            return;
        };
        if self.aspect == aspect && aspect != AspectRatio::Asli {
            return;
        }
        self.push_undo();
        self.aspect = aspect;
        if aspect == AspectRatio::Bebas {
            return;
        }
        self.crop = CropRect::fit_aspect(aspect, w, h);
    }

    fn handle_shortcuts_and_drop(&mut self, ctx: &egui::Context) {
        let (paste, copy, undo, dropped) = ctx.input(|i| {
            let paste = i.modifiers.command && i.key_pressed(Key::V);
            let copy = i.modifiers.command && i.key_pressed(Key::C);
            let undo = i.modifiers.command && i.key_pressed(Key::Z);
            let dropped = i.raw.dropped_files.clone();
            (paste, copy, undo, dropped)
        });

        if paste {
            self.paste_clipboard(ctx);
        }
        if copy && self.source.is_some() {
            self.copy_result();
        }
        if undo && self.source.is_some() {
            self.undo();
        }

        if let Some(file) = dropped.into_iter().next() {
            if let Some(path) = file.path {
                self.load_from_path(ctx, &path);
            } else if let Some(bytes) = file.bytes {
                match decode_bytes(&bytes) {
                    Ok(img) => self.load_rgba(ctx, img, "Gambar dimuat"),
                    Err(e) => self.status = format!("Gagal membaca file: {e}"),
                }
            }
        }
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .frame(
                Frame::NONE
                    .fill(BG_TOOLBAR)
                    .inner_margin(Margin::symmetric(14, 8))
                    .stroke(EguiStroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if toolbar_button(ui, "Buka", false, true).clicked() {
                        self.open_file_dialog(ctx);
                    }
                    if toolbar_button(ui, "Tempel", false, true).clicked() {
                        self.paste_clipboard(ctx);
                    }

                    ui.add_space(6.0);
                    let can_undo = !self.undo_stack.is_empty();
                    if toolbar_button(ui, "Undo", false, can_undo).clicked() {
                        self.undo();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let has_img = self.source.is_some();
                        if toolbar_button(ui, "Simpan", true, has_img).clicked() {
                            self.save_result();
                        }
                        if toolbar_button(ui, "Salin", false, has_img).clicked() {
                            self.copy_result();
                        }
                        if !self.status.is_empty() {
                            ui.add_space(8.0);
                            ui.label(RichText::new(&self.status).size(12.0).color(TEXT_MUTED));
                        }
                    });
                });
            });
    }

    fn draw_right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("right_panel")
            .exact_width(248.0)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(BG_PANEL)
                    .inner_margin(Margin::same(14))
                    .stroke(EguiStroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 6.0) * 0.5;
                    if mode_tab(ui, "Crop", self.mode == ToolMode::Crop, half).clicked() {
                        self.mode = ToolMode::Crop;
                    }
                    ui.add_space(6.0);
                    if mode_tab(ui, "Coret", self.mode == ToolMode::Draw, half).clicked() {
                        self.mode = ToolMode::Draw;
                    }
                });

                ui.add_space(16.0);

                match self.mode {
                    ToolMode::Crop => self.draw_crop_panel(ui),
                    ToolMode::Draw => self.draw_markup_panel(ui),
                }
            });
    }

    fn draw_crop_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Rasio aspek").size(12.5).color(TEXT_MUTED));
        ui.add_space(10.0);

        let cols = 3;
        let gap = 6.0;
        let tile_w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
        let tile_h = 34.0;

        for row in AspectRatio::ALL.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &ratio in row {
                    let selected = self.aspect == ratio;
                    if ratio_tile(ui, ratio.label(), selected, Vec2::new(tile_w, tile_h)).clicked()
                    {
                        self.select_aspect(ratio);
                    }
                }
            });
            ui.add_space(gap);
        }

        if let Some(src) = &self.source {
            let cw = ((self.crop.max_x - self.crop.min_x) * src.width() as f32).round() as u32;
            let ch = ((self.crop.max_y - self.crop.min_y) * src.height() as f32).round() as u32;
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!("{cw} × {ch} px"))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
        }
    }

    fn draw_markup_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Alat").size(12.5).color(TEXT_MUTED));
        ui.add_space(8.0);

        let tools = [
            DrawTool::Pencil,
            DrawTool::Line,
            DrawTool::Arrow,
            DrawTool::Rect,
        ];
        let gap = 6.0;
        let tile_w = (ui.available_width() - gap) * 0.5;

        for row in tools.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &tool in row {
                    let selected = self.draw_tool == tool;
                    if ratio_tile(ui, tool.label(), selected, Vec2::new(tile_w, 34.0)).clicked() {
                        self.draw_tool = tool;
                    }
                }
            });
            ui.add_space(gap);
        }

        ui.add_space(14.0);
        ui.label(RichText::new("Warna").size(12.5).color(TEXT_MUTED));
        ui.add_space(8.0);

        for row in PALETTE.chunks(4) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for &color in row {
                    let selected = self.draw_color == color;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                    let center = rect.center();
                    if selected {
                        ui.painter().circle_stroke(
                            center,
                            14.5,
                            EguiStroke::new(2.0_f32, ACCENT),
                        );
                    }
                    ui.painter().circle_filled(center, 11.0, color);
                    ui.painter().circle_stroke(
                        center,
                        11.0,
                        EguiStroke::new(1.0_f32, Color32::from_white_alpha(60)),
                    );
                    if resp.clicked() {
                        self.draw_color = color;
                    }
                }
            });
            ui.add_space(8.0);
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Ketebalan").size(12.5).color(TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} px", self.draw_thickness.round() as i32))
                        .size(12.0)
                        .color(TEXT_PRIMARY),
                );
            });
        });
        ui.add_space(6.0);
        ui.add(
            egui::Slider::new(&mut self.draw_thickness, 1.0..=24.0)
                .show_value(false)
                .step_by(1.0),
        );
    }

    fn draw_canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG_CANVAS))
            .show(ctx, |ui| {
                let avail = ui.available_rect_before_wrap();
                let (Some(src), Some(tex)) = (&self.source, &self.texture) else {
                    self.draw_empty_state(ui, ctx, avail);
                    return;
                };

                let img_w = src.width() as f32;
                let img_h = src.height() as f32;
                let pad = 28.0;
                let max_w = (avail.width() - pad * 2.0).max(1.0);
                let max_h = (avail.height() - pad * 2.0).max(1.0);
                let scale = (max_w / img_w).min(max_h / img_h);
                let disp_size = Vec2::new(img_w * scale, img_h * scale);
                let img_rect = Rect::from_center_size(avail.center(), disp_size);

                let resp = ui.allocate_rect(avail, Sense::click_and_drag());
                let painter = ui.painter_at(avail);

                painter.image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                for stroke in &self.strokes {
                    paint_stroke(&painter, stroke, img_rect, scale);
                }
                if let Some(stroke) = &self.active_stroke {
                    paint_stroke(&painter, stroke, img_rect, scale);
                }

                let crop_screen = crop_to_screen(self.crop, img_rect);
                paint_crop_scrim(&painter, img_rect, crop_screen, self.mode == ToolMode::Crop);

                match self.mode {
                    ToolMode::Crop => {
                        self.interact_crop(ui, &resp, img_rect, crop_screen, img_w, img_h);
                    }
                    ToolMode::Draw => {
                        self.interact_draw(ui, &resp, img_rect, scale, img_w, img_h);
                    }
                }
            });
    }

    fn draw_empty_state(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, avail: Rect) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(avail));
        child.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(avail.height() * 0.36);
                ui.label(
                    RichText::new("Belum ada gambar")
                        .size(20.0)
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Tekan Ctrl+V untuk menempel, seret file ke sini, atau buka file")
                        .size(13.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(18.0);
                if toolbar_button(ui, "Buka Gambar", true, true).clicked() {
                    self.open_file_dialog(ctx);
                }
            });
        });
    }

    fn interact_crop(
        &mut self,
        ui: &mut egui::Ui,
        resp: &egui::Response,
        img_rect: Rect,
        crop_screen: Rect,
        img_w: f32,
        img_h: f32,
    ) {
        let pointer = ui.ctx().pointer_interact_pos();
        if let Some(pos) = pointer {
            let hover_handle = self
                .active_handle
                .or_else(|| hit_test_crop(pos, crop_screen));
            let icon = match hover_handle {
                Some(CropHandle::TopLeft | CropHandle::BottomRight) => CursorIcon::ResizeNwSe,
                Some(CropHandle::TopRight | CropHandle::BottomLeft) => CursorIcon::ResizeNeSw,
                Some(CropHandle::Move) => CursorIcon::Grab,
                None => CursorIcon::Default,
            };
            if resp.hovered() || resp.dragged() {
                ui.ctx().set_cursor_icon(icon);
            }
        }

        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(handle) = hit_test_crop(pos, crop_screen) {
                    self.push_undo();
                    self.active_handle = Some(handle);
                    self.drag_start_crop = Some(self.crop);
                    self.drag_start_pos = Some(pos);
                }
            }
        }

        if resp.dragged() {
            if let (Some(handle), Some(start_crop), Some(start_pos), Some(curr_pos)) = (
                self.active_handle,
                self.drag_start_crop,
                self.drag_start_pos,
                resp.interact_pointer_pos(),
            ) {
                match handle {
                    CropHandle::Move => {
                        let dx = (curr_pos.x - start_pos.x) / img_rect.width().max(1.0);
                        let dy = (curr_pos.y - start_pos.y) / img_rect.height().max(1.0);
                        self.crop = start_crop.moved(dx, dy);
                    }
                    _ => {
                        let cx = ((curr_pos.x - img_rect.min.x) / img_rect.width().max(1.0)) * img_w;
                        let cy = ((curr_pos.y - img_rect.min.y) / img_rect.height().max(1.0)) * img_h;
                        self.crop = start_crop.resized(handle, [cx, cy], img_w, img_h, self.aspect);
                    }
                }
            }
        }

        if resp.drag_stopped() {
            self.active_handle = None;
            self.drag_start_crop = None;
            self.drag_start_pos = None;
        }
    }

    fn interact_draw(
        &mut self,
        ui: &mut egui::Ui,
        resp: &egui::Response,
        img_rect: Rect,
        scale: f32,
        img_w: f32,
        img_h: f32,
    ) {
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }

        let to_img = |pos: Pos2| -> [f32; 2] {
            let x = ((pos.x - img_rect.min.x) / scale).clamp(0.0, img_w);
            let y = ((pos.y - img_rect.min.y) / scale).clamp(0.0, img_h);
            [x, y]
        };

        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if img_rect.contains(pos) {
                    let pt = to_img(pos);
                    let thickness_px = (self.draw_thickness / scale.max(0.01)).max(1.0);
                    self.active_stroke = Some(Stroke {
                        tool: self.draw_tool,
                        color: self.draw_color,
                        thickness_px,
                        points: vec![pt],
                    });
                }
            }
        }

        if resp.dragged() {
            if let (Some(stroke), Some(pos)) =
                (&mut self.active_stroke, resp.interact_pointer_pos())
            {
                let pt = to_img(pos);
                match stroke.tool {
                    DrawTool::Pencil => {
                        let push = stroke
                            .points
                            .last()
                            .map(|last| {
                                let dx = last[0] - pt[0];
                                let dy = last[1] - pt[1];
                                dx * dx + dy * dy >= 1.5
                            })
                            .unwrap_or(true);
                        if push {
                            stroke.points.push(pt);
                        }
                    }
                    DrawTool::Line | DrawTool::Arrow | DrawTool::Rect => {
                        if stroke.points.len() == 1 {
                            stroke.points.push(pt);
                        } else if let Some(last) = stroke.points.last_mut() {
                            *last = pt;
                        }
                    }
                }
            }
        }

        if resp.drag_stopped() {
            if let Some(stroke) = self.active_stroke.take() {
                self.push_undo();
                self.strokes.push(stroke);
            }
        }
    }
}

impl eframe::App for PhotosEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts_and_drop(ctx);
        self.draw_top_bar(ctx);
        self.draw_right_panel(ctx);
        self.draw_canvas(ctx);
    }
}

fn apply_dark_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_fill = BG_TILE;
    visuals.widgets.inactive.bg_fill = BG_TILE;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 58, 58);
    visuals.widgets.active.bg_fill = Color32::from_rgb(70, 70, 70);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = EguiStroke::new(1.0_f32, Color32::BLACK);
    ctx.set_visuals(visuals);
}

fn toolbar_button(ui: &mut egui::Ui, text: &str, primary: bool, enabled: bool) -> egui::Response {
    let fill = if !enabled {
        Color32::from_rgb(38, 38, 38)
    } else if primary {
        ACCENT
    } else {
        BG_TILE
    };
    let text_color = if !enabled {
        Color32::from_rgb(100, 100, 100)
    } else if primary {
        Color32::from_rgb(16, 16, 16)
    } else {
        TEXT_PRIMARY
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(13.0).color(text_color))
            .fill(fill)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(66.0, 28.0)),
    )
}

fn mode_tab(ui: &mut egui::Ui, text: &str, active: bool, width: f32) -> egui::Response {
    let fill = if active { ACCENT } else { BG_TILE };
    let color = if active {
        Color32::from_rgb(16, 16, 16)
    } else {
        TEXT_PRIMARY
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(color))
            .fill(fill)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(width, 32.0)),
    )
}

fn ratio_tile(ui: &mut egui::Ui, text: &str, selected: bool, size: Vec2) -> egui::Response {
    let fill = if selected {
        Color32::from_rgb(36, 72, 92)
    } else {
        BG_TILE
    };
    let stroke = if selected {
        EguiStroke::new(1.5_f32, ACCENT)
    } else {
        EguiStroke::new(1.0_f32, BORDER_SUBTLE)
    };
    let color = if selected { ACCENT } else { TEXT_PRIMARY };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6))
            .min_size(size),
    )
}

fn crop_to_screen(crop: CropRect, img_rect: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            img_rect.min.x + crop.min_x * img_rect.width(),
            img_rect.min.y + crop.min_y * img_rect.height(),
        ),
        Pos2::new(
            img_rect.min.x + crop.max_x * img_rect.width(),
            img_rect.min.y + crop.max_y * img_rect.height(),
        ),
    )
}

fn hit_test_crop(pos: Pos2, crop: Rect) -> Option<CropHandle> {
    let r = 14.0;
    if pos.distance(crop.left_top()) <= r {
        return Some(CropHandle::TopLeft);
    }
    if pos.distance(crop.right_top()) <= r {
        return Some(CropHandle::TopRight);
    }
    if pos.distance(crop.left_bottom()) <= r {
        return Some(CropHandle::BottomLeft);
    }
    if pos.distance(crop.right_bottom()) <= r {
        return Some(CropHandle::BottomRight);
    }
    if crop.contains(pos) {
        return Some(CropHandle::Move);
    }
    None
}

fn paint_crop_scrim(painter: &Painter, img_rect: Rect, crop: Rect, show_handles: bool) {
    let scrim = Color32::from_black_alpha(155);
    let top = Rect::from_min_max(img_rect.min, Pos2::new(img_rect.max.x, crop.min.y));
    let bottom = Rect::from_min_max(Pos2::new(img_rect.min.x, crop.max.y), img_rect.max);
    let left = Rect::from_min_max(
        Pos2::new(img_rect.min.x, crop.min.y),
        Pos2::new(crop.min.x, crop.max.y),
    );
    let right = Rect::from_min_max(
        Pos2::new(crop.max.x, crop.min.y),
        Pos2::new(img_rect.max.x, crop.max.y),
    );
    for r in [top, bottom, left, right] {
        if r.width() > 0.0 && r.height() > 0.0 {
            painter.rect_filled(r, 0.0, scrim);
        }
    }

    painter.rect_stroke(
        crop,
        0.0,
        EguiStroke::new(1.5_f32, Color32::from_white_alpha(230)),
        StrokeKind::Inside,
    );

    if show_handles {
        let grid_stroke = EguiStroke::new(1.0_f32, Color32::from_white_alpha(70));
        for i in 1..=2 {
            let f = i as f32 / 3.0;
            let gx = crop.min.x + crop.width() * f;
            let gy = crop.min.y + crop.height() * f;
            painter.line_segment(
                [Pos2::new(gx, crop.min.y), Pos2::new(gx, crop.max.y)],
                grid_stroke,
            );
            painter.line_segment(
                [Pos2::new(crop.min.x, gy), Pos2::new(crop.max.x, gy)],
                grid_stroke,
            );
        }

        let len = 18.0_f32.min(crop.width() * 0.35).min(crop.height() * 0.35);
        let corner_stroke = EguiStroke::new(3.5_f32, Color32::WHITE);
        let corners = [
            (crop.left_top(), Vec2::new(len, 0.0), Vec2::new(0.0, len)),
            (crop.right_top(), Vec2::new(-len, 0.0), Vec2::new(0.0, len)),
            (crop.left_bottom(), Vec2::new(len, 0.0), Vec2::new(0.0, -len)),
            (
                crop.right_bottom(),
                Vec2::new(-len, 0.0),
                Vec2::new(0.0, -len),
            ),
        ];
        for (origin, dx, dy) in corners {
            painter.line_segment([origin, origin + dx], corner_stroke);
            painter.line_segment([origin, origin + dy], corner_stroke);
        }
    }
}

fn paint_stroke(painter: &Painter, stroke: &Stroke, img_rect: Rect, scale: f32) {
    if stroke.points.is_empty() {
        return;
    }
    let to_screen = |pt: [f32; 2]| -> Pos2 {
        Pos2::new(img_rect.min.x + pt[0] * scale, img_rect.min.y + pt[1] * scale)
    };
    let width = (stroke.thickness_px * scale).max(1.0);
    let egui_stroke = EguiStroke::new(width, stroke.color);

    match stroke.tool {
        DrawTool::Pencil => {
            if stroke.points.len() == 1 {
                painter.circle_filled(to_screen(stroke.points[0]), width * 0.5, stroke.color);
            } else {
                let pts: Vec<Pos2> = stroke.points.iter().map(|&p| to_screen(p)).collect();
                painter.add(Shape::line(pts, egui_stroke));
            }
        }
        DrawTool::Line => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                painter.line_segment([to_screen(a), to_screen(b)], egui_stroke);
            }
        }
        DrawTool::Arrow => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                let pa = to_screen(a);
                let pb = to_screen(b);
                painter.line_segment([pa, pb], egui_stroke);
                let v = pb - pa;
                let len = v.length();
                if len > 1.0 {
                    let u = v / len;
                    let head_len = (width * 4.0).clamp(12.0 * scale, len * 0.45);
                    let angle = 0.52_f32;
                    let cos_a = angle.cos();
                    let sin_a = angle.sin();
                    let left = Pos2::new(
                        pb.x - head_len * (u.x * cos_a - u.y * sin_a),
                        pb.y - head_len * (u.x * sin_a + u.y * cos_a),
                    );
                    let right = Pos2::new(
                        pb.x - head_len * (u.x * cos_a + u.y * sin_a),
                        pb.y - head_len * (-u.x * sin_a + u.y * cos_a),
                    );
                    painter.line_segment([pb, left], egui_stroke);
                    painter.line_segment([pb, right], egui_stroke);
                }
            }
        }
        DrawTool::Rect => {
            if let (Some(&a), Some(&b)) = (stroke.points.first(), stroke.points.last()) {
                let rect = Rect::from_two_pos(to_screen(a), to_screen(b));
                painter.rect_stroke(rect, 0.0, egui_stroke, StrokeKind::Middle);
            }
        }
    }
}
