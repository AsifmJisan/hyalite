use std::{
    fs::File,
    path::PathBuf,
};

use eframe::egui;
use hyalite_core::reader::HyaliteReader;

struct HyaliteApp {
    texture: Option<egui::TextureHandle>,
    image_size: Option<egui::Vec2>,
    current_file: Option<PathBuf>,
    status: String,
    zoom: f32,
    fit_to_window: bool,
    pan: egui::Vec2,
    brand_logo: egui::TextureHandle,
    show_about: bool,
}

impl HyaliteApp {
    fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let logo_data = eframe::icon_data::from_png_bytes(
            include_bytes!("../assets/hyalite-logo.png"),
        ).expect("Failed to decode Hyalite logo");

        let brand_logo = cc.egui_ctx.load_texture(
            "hyalite-brand-logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [logo_data.width as usize, logo_data.height as usize],
                &logo_data.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );

        let mut app = Self {
            texture: None,
            image_size: None,
            current_file: None,
            status: "Open a Hyalite image to get started.".into(),
            zoom: 1.0,
            fit_to_window: true,
            pan: egui::Vec2::ZERO,
            brand_logo,
            show_about: false,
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
        self.pan = egui::Vec2::ZERO;

        let result = (|| -> Result<(), String> {
            let file = File::open(&path)
                .map_err(|e| format!("Could not open file: {e}"))?;

            let mut reader = HyaliteReader::open(file)
                .map_err(|e| format!("Invalid Hyalite file: {e}"))?;

            let image_id = reader
                .images()
                .first()
                .map(|image| image.id)
                .ok_or_else(|| "This Hyalite file contains no images.".to_string())?;

            let pixels = reader
                .read_image(image_id)
                .map_err(|e| format!("Could not decode image: {e}"))?;

            let size = [pixels.width as usize, pixels.height as usize];

            let color_image =
                egui::ColorImage::from_rgba_unmultiplied(size, &pixels.data);

            self.texture = Some(ctx.load_texture(
                "hyalite-image",
                color_image,
                egui::TextureOptions::LINEAR,
            ));

            self.image_size = Some(egui::vec2(
                pixels.width as f32,
                pixels.height as f32,
            ));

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
}

impl eframe::App for HyaliteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open").clicked() {
                    self.pick_file(ctx);
                }

                if ui.button("About").clicked() {
                    self.show_about = true;
                }

                ui.separator();

                if ui.button("âˆ’").clicked() {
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
                    ui.label(format!("{:.0} Ã— {:.0}", size.x, size.y));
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
                            ui.add(
                                egui::Image::new(&self.brand_logo)
                                    .max_width(320.0)
                            );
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
                        let (scroll, zoom_delta) = ctx.input(|i| {
                            (i.raw_scroll_delta.y, i.zoom_delta())
                        });
        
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
        
                // Recalculate after interaction.
                let scale = if self.fit_to_window {
                    fit_scale
                } else {
                    self.zoom
                };
        
                let display_size = image_size * scale;
                let center = available.center() + self.pan;
                let image_rect = egui::Rect::from_center_size(center, display_size);
        
                ui.painter().image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
        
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
                    ui.add(
                        egui::Image::new(&self.brand_logo)
                            .max_width(260.0)
                    );

                    ui.heading("Hyalite Viewer");
                    ui.label("A viewer for Hyalite image containers.");
                    ui.add_space(8.0);
                    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
                });
            });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.status);
        });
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
        Box::new(move |cc| {
            Ok(Box::new(HyaliteApp::new(cc, initial_file)))
        }),
    )
}
