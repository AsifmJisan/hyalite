mod ai;
mod dev_console;
use std::{
    fs::File,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
};

use eframe::egui;
use hyalite_core::reader::HyaliteReader;

enum AiMessage {
    Progress {
        job_id: u64,
        percentage: f32,
    },
    Complete {
        job_id: u64,
        tile_x: u32,
        tile_y: u32,
        source_rect: egui::Rect,
        result: Result<image::RgbaImage, String>,
    },

    ModelDownloadProgress {
        downloaded: u64,
        total: u64,
    },

    ModelDownloadComplete {
        result: Result<(), String>,
    },
}

struct EnhancedTile {
    tile_x: u32,
    tile_y: u32,
    source_rect: egui::Rect,
    texture: egui::TextureHandle,
}

const AI_TILE_SIZE: u32 = 512;
const AI_TILE_PADDING: u32 = 32;

struct HyaliteApp {
    texture: Option<egui::TextureHandle>,
    original_pixels: Option<Vec<u8>>,
    image_size: Option<egui::Vec2>,
    current_file: Option<PathBuf>,
    status: String,
    zoom: f32,
    fit_to_window: bool,
    pan: egui::Vec2,
    brand_logo: egui::TextureHandle,
    show_about: bool,

    // AI enhancement
    enhanced_tiles: Vec<EnhancedTile>,
    active_tile: Option<(u32, u32)>,
    ai_job_id: u64,
    ai_processing: bool,
    ai_upscaling_enabled: bool,
    ai_result_rx: Receiver<AiMessage>,
    ai_result_tx: mpsc::Sender<AiMessage>,
    ai_progress: f32,

    // Developer console
    dev_logger: dev_console::DevLogger,
    show_dev_console: bool,
    dev_auto_scroll: bool,
    dev_min_level: dev_console::LogLevel,

    // Model Manager
    model_manager: Option<ai::model_manager::ModelManager>,
    show_model_consent: bool,
    model_consent_dismissed: bool, // NEW
    model_installing: bool,
    model_download_progress: f32,
    model_installed: bool,
}

impl HyaliteApp {
    fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let logo_data =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/hyalite-logo.png"))
                .expect("Failed to decode Hyalite logo");

        let brand_logo = cc.egui_ctx.load_texture(
            "hyalite-brand-logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [logo_data.width as usize, logo_data.height as usize],
                &logo_data.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );

        let (ai_result_tx, ai_result_rx) = mpsc::channel::<AiMessage>();

        let dev_logger = dev_console::DevLogger::default();

        let model_manager = match ai::model_manager::ModelManager::new(dev_logger.clone()) {
            Ok(manager) => Some(manager),

            Err(error) => {
                dev_logger.log(
                    dev_console::LogLevel::Error,
                    "Model Manager",
                    format!("Could not initialize Model Manager: {error}"),
                );

                None
            }
        };

        let mut app = Self {
            texture: None,
            original_pixels: None,
            image_size: None,
            current_file: None,
            status: "Open a Hyalite image to get started.".into(),
            zoom: 1.0,
            fit_to_window: true,
            pan: egui::Vec2::ZERO,
            brand_logo,
            show_about: false,
            enhanced_tiles: Vec::new(),
            ai_result_rx,
            ai_job_id: 0,
            ai_processing: false,
            ai_result_tx,
            ai_upscaling_enabled: false,
            ai_progress: 0.0,
            active_tile: None,
            dev_logger,
            show_dev_console: false,
            dev_auto_scroll: true,
            dev_min_level: dev_console::LogLevel::Trace,
            show_model_consent: false,
            model_installing: false,
            model_download_progress: 0.0,
            model_installed: model_manager
                .as_ref()
                .is_some_and(|manager| manager.is_installed()),
            model_manager,
            model_consent_dismissed: false,
        };

        if let Some(path) = initial_file {
            app.open_file(&cc.egui_ctx, path);
        }

        app
    }

    fn open_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.texture = None;
        self.image_size = None;
        self.current_file = None;
        self.original_pixels = None;
        self.pan = egui::Vec2::ZERO;

        // Clear all enhanced tiles from the previously opened image.
        self.enhanced_tiles.clear();

        // Invalidate any AI job still processing.
        self.ai_processing = false;
        self.ai_progress = 0.0;
        self.ai_job_id += 1;

        let result = (|| -> Result<(), String> {
            let file = File::open(&path).map_err(|e| format!("Could not open file: {e}"))?;

            let mut reader =
                HyaliteReader::open(file).map_err(|e| format!("Invalid Hyalite file: {e}"))?;

            let image_id = reader
                .images()
                .first()
                .map(|image| image.id)
                .ok_or_else(|| "This Hyalite file contains no images.".to_string())?;

            let pixels = reader
                .read_image(image_id)
                .map_err(|e| format!("Could not decode image: {e}"))?;

            let size = [pixels.width as usize, pixels.height as usize];

            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels.data);

            self.original_pixels = Some(pixels.data);

            self.texture =
                Some(ctx.load_texture("hyalite-image", color_image, egui::TextureOptions::LINEAR));

            self.image_size = Some(egui::vec2(pixels.width as f32, pixels.height as f32));

            self.current_file = Some(path.clone());
            self.zoom = 1.0;
            self.fit_to_window = true;

            Ok(())
        })();

        self.status = match result {
            Ok(()) => format!(
                "Opened {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
            Err(error) => error,
        };
    }

    fn pick_file(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Hyalite images", &["hyl"])
            .pick_file()
        {
            self.open_file(ctx, path);
        }
    }

    fn zoom_at(&mut self, factor: f32, cursor: egui::Pos2, center: egui::Pos2) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(0.1, 8.0);

        if (new_zoom - old_zoom).abs() < f32::EPSILON {
            return;
        }

        let relative = cursor - center - self.pan;
        self.pan = cursor - center - relative * (new_zoom / old_zoom);

        self.zoom = new_zoom;
        self.fit_to_window = false;
    }

    fn start_ai_enhancement(
        &mut self,
        ctx: &egui::Context,
        crop: image::RgbaImage,
        tile_x: u32,
        tile_y: u32,
        source_rect: egui::Rect,
    ) {
        if self.ai_processing {
            return;
        }

        self.ai_processing = true;
        self.ai_progress = 0.0;
        self.ai_job_id += 1;

        let job_id = self.ai_job_id;
        let sender = self.ai_result_tx.clone();
        let ctx = ctx.clone();
        let dev_logger = self.dev_logger.clone();

        let start_message = format!("AI enhancement requested for tile ({}, {})", tile_x, tile_y);

        self.dev_logger
            .log(dev_console::LogLevel::Info, "AI", start_message);

        self.status = format!("Enhancing tile ({}, {})...", tile_x, tile_y);

        thread::spawn(move || {
            let result = (|| -> Result<image::RgbaImage, String> {
                use std::sync::atomic::{AtomicU64, Ordering};

                static JOB_COUNTER: AtomicU64 = AtomicU64::new(0);

                let unique_id = JOB_COUNTER.fetch_add(1, Ordering::Relaxed);

                let temp_dir = std::env::temp_dir().join(format!(
                    "hyalite-ai-{}-{}",
                    std::process::id(),
                    unique_id
                ));

                dev_logger.log(
                    dev_console::LogLevel::Debug,
                    "AI",
                    "Preparing temporary working directory",
                );

                std::fs::create_dir_all(&temp_dir)
                    .map_err(|e| format!("Could not create temporary directory: {e}"))?;

                let input = temp_dir.join("input.png");
                let output = temp_dir.join("output.png");

                crop.save(&input)
                    .map_err(|e| format!("Could not save temporary crop: {e}"))?;

                dev_logger.log(
                    dev_console::LogLevel::Debug,
                    "AI",
                    "Initializing Real-ESRGAN engine",
                );

                let engine = ai::realesrgan::RealEsrgan::new()?;

                dev_logger.log(
                    dev_console::LogLevel::Info,
                    "AI",
                    "Real-ESRGAN engine initialized",
                );

                dev_logger.log(
                    dev_console::LogLevel::Info,
                    "AI",
                    "Starting Real-ESRGAN inference",
                );

                engine.enhance_with_progress(&input, &output, |percentage| {
                    let _ = sender.send(AiMessage::Progress { job_id, percentage });

                    ctx.request_repaint();
                })?;

                dev_logger.log(
                    dev_console::LogLevel::Debug,
                    "AI",
                    "Inference finished; loading enhanced image",
                );

                let enhanced = image::open(&output)
                    .map_err(|e| format!("Could not read enhanced image: {e}"))?
                    .to_rgba8();

                Ok(enhanced)
            })();

            let _ = sender.send(AiMessage::Complete {
                job_id,
                tile_x,
                tile_y,
                source_rect,
                result,
            });

            ctx.request_repaint();
        });
    }

    fn poll_ai_results(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.ai_result_rx.try_recv() {
            match message {
                AiMessage::Progress { job_id, percentage } => {
                    if job_id != self.ai_job_id {
                        continue;
                    }

                    self.ai_progress = (percentage / 100.0).clamp(0.0, 1.0);
                }

                AiMessage::Complete {
                    job_id,
                    tile_x,
                    tile_y,
                    source_rect,
                    result,
                } => {
                    if job_id != self.ai_job_id {
                        continue;
                    }

                    self.ai_processing = false;

                    match result {
                        Ok(image) => {
                            let size = [image.width() as usize, image.height() as usize];

                            let color_image =
                                egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());

                            let texture = ctx.load_texture(
                                format!("hyalite-ai-tile-{tile_x}-{tile_y}"),
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );

                            self.enhanced_tiles.push(EnhancedTile {
                                tile_x,
                                tile_y,
                                source_rect,
                                texture,
                            });

                            self.ai_progress = 1.0;

                            let message = format!(
                                "AI enhancement complete: tile ({}, {}) — {} × {}",
                                tile_x, tile_y, size[0], size[1]
                            );

                            self.dev_logger
                                .log(dev_console::LogLevel::Info, "AI", message.clone());

                            self.status = message;
                        }

                        Err(error) => {
                            self.ai_progress = 0.0;

                            let message = format!("AI enhancement failed: {error}");

                            self.dev_logger.log(
                                dev_console::LogLevel::Error,
                                "AI",
                                message.clone(),
                            );

                            self.status = message;
                            // Stop automatic retries after an inference failure.
                            self.ai_upscaling_enabled = false;
                        }
                    }
                }

                AiMessage::ModelDownloadProgress { downloaded, total } => {
                    if total > 0 {
                        self.model_download_progress =
                            (downloaded as f32 / total as f32).clamp(0.0, 1.0);
                    }
                }

                AiMessage::ModelDownloadComplete { result } => {
                    self.model_installing = false;
                    self.model_download_progress = 0.0;

                    match result {
                        Ok(()) => {
                            self.dev_logger.log(
                                dev_console::LogLevel::Info,
                                "Model Manager",
                                "Model installation completed",
                            );

                            self.status = "AI model installed successfully".into();
                            self.model_installed = true;
                        }

                        Err(error) => {
                            self.dev_logger.log(
                                dev_console::LogLevel::Error,
                                "Model Manager",
                                format!("Model installation failed: {error}"),
                            );

                            self.status = format!("Model installation failed: {error}");
                            self.model_consent_dismissed = true;
                            self.ai_upscaling_enabled = false;
                        }
                    }
                }
            }
        }
    }

    fn start_model_install(&mut self, ctx: &egui::Context) {
        if self.model_installing {
            return;
        }

        self.model_installing = true;
        self.model_download_progress = 0.0;
        self.status = "Downloading AI model...".into();

        self.dev_logger.log(
            dev_console::LogLevel::Info,
            "Model Manager",
            "Starting model download",
        );

        let logger = self.dev_logger.clone();
        let sender = self.ai_result_tx.clone();
        let progress_sender = sender.clone();
        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let manager = ai::model_manager::ModelManager::new(logger)?;

                manager.install(|downloaded, total| {
                    let _ = progress_sender
                        .send(AiMessage::ModelDownloadProgress { downloaded, total });

                    ctx.request_repaint();
                })?;

                Ok(())
            })();

            let _ = sender.send(AiMessage::ModelDownloadComplete { result });

            ctx.request_repaint();
        });
    }

    fn show_dev_console(&mut self, ctx: &egui::Context) {
        if !self.show_dev_console {
            return;
        }

        egui::TopBottomPanel::bottom("developer_console")
            .resizable(true)
            .default_height(240.0)
            .min_height(120.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Hyalite Developer Console");

                    ui.separator();

                    egui::ComboBox::from_id_salt("dev_log_level")
                        .selected_text(self.dev_min_level.label())
                        .show_ui(ui, |ui| {
                            for level in [
                                dev_console::LogLevel::Trace,
                                dev_console::LogLevel::Debug,
                                dev_console::LogLevel::Info,
                                dev_console::LogLevel::Warn,
                                dev_console::LogLevel::Error,
                            ] {
                                ui.selectable_value(&mut self.dev_min_level, level, level.label());
                            }
                        });

                    ui.separator();

                    ui.checkbox(&mut self.dev_auto_scroll, "Auto-scroll");

                    if ui.button("Copy").clicked() {
                        let logs = self.dev_logger.entries();

                        let text = logs
                            .iter()
                            .filter(|entry| entry.level >= self.dev_min_level)
                            .map(|entry| {
                                let elapsed = entry
                                    .timestamp
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default();

                                let seconds = elapsed.as_secs() % 86_400;
                                let millis = elapsed.subsec_millis();

                                format!(
                                    "[{:02}:{:02}:{:02}.{:03} UTC] [{}] [{}] {}",
                                    seconds / 3600,
                                    (seconds / 60) % 60,
                                    seconds % 60,
                                    millis,
                                    entry.level.label(),
                                    entry.target,
                                    entry.message
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n");

                        ctx.copy_text(text);
                    }

                    if ui.button("Clear").clicked() {
                        self.dev_logger.clear();
                    }

                    ui.separator();

                    if ui.button("Close").clicked() {
                        self.show_dev_console = false;
                    }
                });

                ui.separator();

                let entries = self.dev_logger.entries();

                egui::ScrollArea::vertical()
                    .stick_to_bottom(self.dev_auto_scroll)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in entries
                            .iter()
                            .filter(|entry| entry.level >= self.dev_min_level)
                        {
                            let elapsed = entry
                                .timestamp
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default();

                            let seconds = elapsed.as_secs() % 86_400;
                            let millis = elapsed.subsec_millis();

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{:02}:{:02}:{:02}.{:03}",
                                        seconds / 3600,
                                        (seconds / 60) % 60,
                                        seconds % 60,
                                        millis
                                    ))
                                    .monospace()
                                    .color(egui::Color32::GRAY),
                                );

                                ui.label(
                                    egui::RichText::new(entry.level.label())
                                        .monospace()
                                        .strong()
                                        .color(entry.level.color()),
                                );

                                ui.label(
                                    egui::RichText::new(format!("[{}]", entry.target))
                                        .monospace()
                                        .color(egui::Color32::LIGHT_BLUE),
                                );

                                ui.label(egui::RichText::new(&entry.message).monospace());
                            });
                        }
                    });
            });
    }
}

impl eframe::App for HyaliteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::D)
        }) {
            self.show_dev_console = !self.show_dev_console;
        }
        self.poll_ai_results(ctx);
        if self.dev_logger.entries().is_empty() {
            self.dev_logger.log(
                dev_console::LogLevel::Info,
                "Viewer",
                "Hyalite developer console initialized",
            );

            self.dev_logger
                .log(dev_console::LogLevel::Debug, "AI", "AI subsystem ready");
        }
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open").clicked() {
                    self.pick_file(ctx);
                }

                if ui.button("About").clicked() {
                    self.show_about = true;
                }

                if ui.button("Dev Console").clicked() {
                    self.show_dev_console = !self.show_dev_console;
                }

                ui.separator();

                let ai_toggle = ui.toggle_value(
                    &mut self.ai_upscaling_enabled,
                    "AI Upscaling",
                );

                if ai_toggle.changed() && self.ai_upscaling_enabled {
                    // A deliberate re-enable is a fresh attempt; allow consent to appear again.
                    self.model_consent_dismissed = false;
                }

                if ui.button("-").clicked() {
                    self.zoom *= 0.8;
                    self.zoom = self.zoom.clamp(0.1, 8.0);
                    self.fit_to_window = false;
                }

                if ui.button("+").clicked() {
                    self.zoom *= 1.25;
                    self.zoom = self.zoom.clamp(0.1, 8.0);
                    self.fit_to_window = false;
                }

                if ui.button("Fit").clicked() {
                    self.fit_to_window = true;
                    self.pan = egui::Vec2::ZERO;
                }

                if ui.button("100%").clicked() {
                    self.zoom = 1.0;
                    self.fit_to_window = false;
                    self.pan = egui::Vec2::ZERO;
                }

                ui.separator();

                if let Some(size) = self.image_size {
                    ui.label(format!("{:.0} x {:.0}", size.x, size.y));
                    ui.label(if self.fit_to_window {
                        "Fit".to_string()
                    } else {
                        format!("{:.0}%", self.zoom * 100.0)
                    });
                }

                if let Some(path) = &self.current_file {
                    ui.separator();
                    ui.label(
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                    );
                }
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(25, 25, 25)))
            .show(ctx, |ui| {
                let available = ui.available_rect_before_wrap();

                let (texture, image_size) = match (&self.texture, self.image_size) {
                    (Some(texture), Some(size)) => (texture.clone(), size),
                    _ => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(70.0);
                            ui.add(egui::Image::new(&self.brand_logo).max_width(320.0));
                            ui.add_space(24.0);
                            ui.heading("Hyalite Viewer");
                            ui.label("Open a .hyl image to view it.");
                            ui.add_space(8.0);
                            ui.label("Lossless image storage.");
                        });
                        return;
                    }
                };

                let fit_scale = (available.width() / image_size.x)
                    .min(available.height() / image_size.y)
                    .max(0.001);

                let scale = if self.fit_to_window {
                    fit_scale
                } else {
                    self.zoom
                };

                if self.fit_to_window {
                    self.pan = egui::Vec2::ZERO;
                }

                let response = ui.allocate_rect(available, egui::Sense::click_and_drag());

                // Pan with left mouse button.
                if response.dragged() && !self.fit_to_window {
                    self.pan += response.drag_delta();
                }

                // Zoom around the cursor.
                if let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) {
                    if available.contains(pointer) {
                        let (scroll, zoom_delta) =
                            ctx.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));

                        if scroll != 0.0 {
                            let factor = (scroll * 0.002).exp();
                            self.zoom_at(factor, pointer, available.center());
                        }

                        // Trackpad pinch zoom when exposed by egui.
                        if (zoom_delta - 1.0).abs() > 0.001 {
                            self.zoom_at(zoom_delta, pointer, available.center());
                        }
                    }
                }

                // Recalculate the image position after zoom and pan interactions.
                let display_size = image_size * scale;
                let center = available.center() + self.pan;
                let image_rect = egui::Rect::from_center_size(center, display_size);

                // Determine the visible region in source-image coordinates.
                let visible_rect = image_rect.intersect(available);

                let visible_source_rect = if visible_rect.is_positive() {
                    let min = (visible_rect.min - image_rect.min) / scale;
                    let max = (visible_rect.max - image_rect.min) / scale;

                    Some(egui::Rect::from_min_max(
                        egui::pos2(
                            min.x.clamp(0.0, image_size.x),
                            min.y.clamp(0.0, image_size.y),
                        ),
                        egui::pos2(
                            max.x.clamp(0.0, image_size.x),
                            max.y.clamp(0.0, image_size.y),
                        ),
                    ))
                } else {
                    None
                };

                // Fixed source-image tile configuration.
                const TILE_SIZE: u32 = 512;
                const OVERLAP: u32 = 32;

                // Find the first visible tile that hasn't been enhanced yet.
                if self.ai_upscaling_enabled
                    && !self.fit_to_window
                    && self.zoom >= 2.0
                    && !self.ai_processing
                    && !self.model_installing
                {
                    if !self.model_installed {
                        if !self.model_consent_dismissed {
                            self.show_model_consent = true;
                        }
                    } else {
                        if let Some(visible_source_rect) = visible_source_rect {
                            let image_width = image_size.x as u32;
                            let image_height = image_size.y as u32;

                            if let Some(pixels) = self.original_pixels.clone() {
                                if let Some(original_image) =
                                    image::RgbaImage::from_raw(image_width, image_height, pixels)
                                {
                                    'tiles: for tile_y in 0..image_height.div_ceil(TILE_SIZE) {
                                        for tile_x in 0..image_width.div_ceil(TILE_SIZE) {
                                            // Calculate this tile's core region.
                                            let core_x = tile_x * TILE_SIZE;
                                            let core_y = tile_y * TILE_SIZE;

                                            let core_width = TILE_SIZE.min(image_width - core_x);
                                            let core_height = TILE_SIZE.min(image_height - core_y);

                                            let core_rect = egui::Rect::from_min_size(
                                                egui::pos2(core_x as f32, core_y as f32),
                                                egui::vec2(core_width as f32, core_height as f32),
                                            );

                                            // Ignore tiles outside the viewport.
                                            if !core_rect.intersects(visible_source_rect) {
                                                continue;
                                            }

                                            // Skip tiles already present in the cache.
                                            let already_enhanced =
                                                self.enhanced_tiles.iter().any(|tile| {
                                                    tile.tile_x == tile_x && tile.tile_y == tile_y
                                                });

                                            if already_enhanced {
                                                continue;
                                            }

                                            // Expand the crop to include overlap.
                                            let crop_x = core_x.saturating_sub(OVERLAP);
                                            let crop_y = core_y.saturating_sub(OVERLAP);

                                            let crop_right =
                                                (core_x + core_width + OVERLAP).min(image_width);

                                            let crop_bottom =
                                                (core_y + core_height + OVERLAP).min(image_height);

                                            let crop_width = crop_right - crop_x;
                                            let crop_height = crop_bottom - crop_y;

                                            let crop = image::imageops::crop_imm(
                                                &original_image,
                                                crop_x,
                                                crop_y,
                                                crop_width,
                                                crop_height,
                                            )
                                            .to_image();

                                            // Store the padded region so the enhanced texture
                                            // can be drawn at its correct original-image position.
                                            let source_rect = egui::Rect::from_min_size(
                                                egui::pos2(crop_x as f32, crop_y as f32),
                                                egui::vec2(crop_width as f32, crop_height as f32),
                                            );

                                            self.start_ai_enhancement(
                                                ctx,
                                                crop,
                                                tile_x,
                                                tile_y,
                                                source_rect,
                                            );

                                            // Only one GPU job at a time.
                                            break 'tiles;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Draw the original image first.
                ui.painter().image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );

                // Draw all cached enhanced tiles over their original positions.
                if self.ai_upscaling_enabled {
                    for tile in &self.enhanced_tiles {
                        let enhanced_rect = egui::Rect::from_min_max(
                            image_rect.min + tile.source_rect.min.to_vec2() * scale,
                            image_rect.min + tile.source_rect.max.to_vec2() * scale,
                        );

                        ui.painter().image(
                            tile.texture.id(),
                            enhanced_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                }

                if !self.fit_to_window {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }

                // Keep the canvas responsive to input.
                if response.hovered() {
                    ctx.request_repaint();
                }
            });

        egui::Window::new("About Hyalite")
            .open(&mut self.show_about)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&self.brand_logo).max_width(260.0));

                    ui.heading("Hyalite Viewer");
                    ui.label("A viewer for Hyalite image containers.");
                    ui.add_space(8.0);
                    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
                });
            });

        let mut start_download = false;
        let mut cancel_download = false;
        let consent_was_open = self.show_model_consent;

        egui::Window::new("Download AI Model?")
            .open(&mut self.show_model_consent)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    "Hyalite needs the Real-ESRGAN x4plus model \
             to perform AI image enhancement.",
                );

                ui.add_space(8.0);

                ui.label(
                    "The model will be downloaded from the official \
             Real-ESRGAN GitHub release.",
                );

                ui.add_space(12.0);

                ui.horizontal(|ui| {
                    if ui.button("Download and Install").clicked() {
                        start_download = true;
                    }

                    if ui.button("Not Now").clicked() {
                        cancel_download = true;
                    }
                });
            });

        // The window's X button changes `show_model_consent` to false.
        // Only treat that as a dismissal if the dialog was open beforehand.
        if consent_was_open
            && !self.show_model_consent
            && !start_download
            && !cancel_download
        {
            self.model_consent_dismissed = true;
            self.ai_upscaling_enabled = false;
            self.status = "AI model download declined.".into();
        }

        if start_download {
            self.show_model_consent = false;
            self.model_consent_dismissed = false;
            self.start_model_install(ctx);
        }

        if cancel_download {
            self.show_model_consent = false;
            self.model_consent_dismissed = true;
            self.ai_upscaling_enabled = false;
            self.status = "AI enhancement cancelled.".into();
        }

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);

                if self.model_installing {
                    ui.add(
                        egui::ProgressBar::new(self.model_download_progress)
                            .show_percentage()
                            .animate(true),
                    );
                } else if self.ai_processing {
                    ui.add(
                        egui::ProgressBar::new(self.ai_progress)
                            .show_percentage()
                            .animate(true),
                    );
                }
            });
        });

        self.show_dev_console(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let initial_file = std::env::args_os().nth(1).map(PathBuf::from);

    let window_icon = image::load_from_memory_with_format(
        include_bytes!("../assets/hyalite.ico"),
        image::ImageFormat::Ico,
    )
    .expect("Failed to decode Hyalite application icon")
    .to_rgba8();

    let (width, height) = window_icon.dimensions();

    let window_icon = egui::IconData {
        rgba: window_icon.into_raw(),
        width,
        height,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 750.0])
            .with_min_inner_size([400.0, 300.0])
            .with_icon(window_icon),
        ..Default::default()
    };

    eframe::run_native(
        "Hyalite Viewer",
        options,
        Box::new(move |cc| Ok(Box::new(HyaliteApp::new(cc, initial_file)))),
    )
}
