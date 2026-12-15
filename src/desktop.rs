use crate::server::Server;
use eframe::egui::{self, Color32, RichText, ViewportCommand};
use std::{path::PathBuf, time::Duration};

use std::sync::RwLock;

#[derive(Clone)]
struct Skin {
    paper: bool,
    action: Color32,
    network: String,
    voting_url: String,
}

static SKIN: RwLock<Skin> = RwLock::new(Skin {
    paper: false,
    action: Color32::from_rgb(25, 73, 197),
    network: String::new(),
    voting_url: String::new(),
});

#[pyo3::pyfunction]
pub fn desktop_skin(paper: bool, rgb: [u8; 3], network: String, voting_url: String) {
    *SKIN.write().unwrap() = Skin {
        paper,
        network,
        voting_url,
        action: Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
    };
}

// Use a local serif where available. Keep egui's bundled faces as fallbacks.
fn install_headline(ctx: &egui::Context) {
    let path = if cfg!(target_os = "macos") {
        "/System/Library/Fonts/Supplemental/Georgia.ttf".into()
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts/georgia.ttf")
    } else {
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf".into()
    };
    if let Ok(data) = std::fs::read(path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("serif".into(), egui::FontData::from_owned(data).into());
        let mut family = fonts.families[&egui::FontFamily::Proportional].clone();
        family.insert(0, "serif".into());
        fonts
            .families
            .insert(egui::FontFamily::Name("paper".into()), family);
        ctx.set_fonts(fonts);
    }
}

struct Desktop {
    database: String,
    port: u16,
    plain_http: bool,
    error: Option<String>,
    notice: String,
    confirm: bool,
    quitting: bool,
    smoke: Option<PathBuf>,
}

impl Desktop {
    fn open(&mut self, path: &str) {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        self.notice = match webbrowser::open(&url) {
            Ok(()) => String::new(),
            Err(_) => format!("Open {url} in your browser."),
        };
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(marker) = &self.smoke {
            ctx.request_repaint_after(Duration::from_millis(150));
            if !marker.exists() {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.error.is_none() {
            self.confirm = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        // Appearance can be updated from a separate browser.
        ctx.request_repaint_after(Duration::from_secs(1));
        let skin = SKIN.read().unwrap().clone();
        let background = if skin.paper {
            Color32::from_rgb(251, 250, 247)
        } else {
            Color32::WHITE
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(background).inner_margin(24))
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::from_rgb(26, 33, 43));
                ui.visuals_mut().hyperlink_color = skin.action;
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (square, _) =
                            ui.allocate_exact_size(egui::vec2(22., 22.), egui::Sense::hover());
                        let painter = ui.painter();
                        painter.rect_filled(square, 2., skin.action);
                        let tick = egui::Stroke::new(
                            2_f32,
                            if skin.paper {
                                Color32::from_rgb(232, 201, 106)
                            } else {
                                Color32::WHITE
                            },
                        );
                        let centre = square.center();
                        let joint = centre + egui::vec2(-2., 4.);
                        painter.line_segment([centre + egui::vec2(-6., 0.), joint], tick);
                        painter.line_segment([joint, centre + egui::vec2(6., -5.)], tick);
                        ui.label(RichText::new("FRCA Election").size(18.));
                    });
                    ui.separator();
                    ui.add_space(12.);
                    let mut title = RichText::new("Election server")
                        .size(32.)
                        .color(skin.action);
                    let family = egui::FontFamily::Name("paper".into());
                    if skin.paper && ui.fonts(|fonts| fonts.families().contains(&family)) {
                        title = title.family(family);
                    }
                    ui.label(title);
                    ui.add_space(8.);
                    self.content(ui, &skin);
                });
            });
    }
}

impl Desktop {
    fn content(&mut self, ui: &mut egui::Ui, skin: &Skin) {
        if let Some(error) = &self.error {
            ui.heading("Unable to start");
            ui.add_space(10.);
            ui.label(error);
            return;
        }
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 10.), egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 5., Color32::from_rgb(32, 142, 95));
            ui.label(RichText::new("Running").strong().size(18.));
            ui.label(format!("Local port {}", self.port));
        });
        ui.add_space(8.);
        ui.label(format!("WiFi   {}", skin.network));
        ui.label(format!("Voting address   {}", skin.voting_url));
        ui.add_space(8.);
        ui.label("Keep this window open while phones and the projector are connected.");
        ui.add_space(16.);
        ui.horizontal_wrapped(|ui| {
            for (name, path) in [
                ("Open admin", "/admin"),
                ("Projector", "/display"),
                ("Voter page", "/"),
            ] {
                let primary = path == "/admin";
                let button = egui::Button::new(
                    RichText::new(name)
                        .color(if primary { Color32::WHITE } else { skin.action })
                        .size(15.),
                )
                .fill(if primary {
                    skin.action
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(egui::Stroke::new(1_f32, skin.action))
                .corner_radius(if skin.paper { 2. } else { 6. });
                if ui.add_sized([132., 48.], button).clicked() {
                    self.open(path);
                }
            }
        });
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        ui.add_space(14.);
        if !self.plain_http {
            let warning = "Port 80 unavailable. Check forwarding or include :5000 in the voting URL before printing codes.";
            ui.colored_label(Color32::from_rgb(152, 78, 0), warning);
        }
        if ui.link("Check the voting network").clicked() {
            self.open("/admin/network-check");
        }
        if ui.link("Appearance").clicked() {
            self.open("/admin/appearance");
        }
        ui.add_space(14.);
        ui.separator();
        ui.add_space(8.);
        ui.strong("Election database");
        ui.add(egui::Label::new(&self.database).wrap().selectable(true));
        ui.add_space(16.);
        if self.confirm {
            ui.strong("Stop the server and disconnect all voters?");
            ui.horizontal(|ui| {
                if ui.button("Keep running").clicked() {
                    self.confirm = false;
                }
                if ui.button("Stop and quit").clicked() {
                    self.quitting = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            });
        } else if ui.button("Stop server…").clicked() {
            self.confirm = true;
        }
    }
}

pub fn show(server: &Result<Server, String>, smoke: Option<PathBuf>) -> Result<(), String> {
    let mut desktop = Desktop {
        database: server
            .as_ref()
            .map(|s| s.database.clone())
            .unwrap_or_default(),
        port: server.as_ref().map_or(0, |s| s.port),
        plain_http: server.as_ref().is_ok_and(|s| s.plain_http),
        error: server.as_ref().err().cloned(),
        notice: String::new(),
        confirm: false,
        quitting: false,
        smoke,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520., 640.])
            .with_min_inner_size([360., 360.]),
        ..Default::default()
    };
    eframe::run_native(
        "FRCA Election",
        options,
        Box::new(move |cc| {
            install_headline(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            if desktop.error.is_none() && desktop.smoke.is_none() {
                desktop.open("/admin");
            }
            Ok(Box::new(desktop))
        }),
    )
    .map_err(|e| e.to_string())
}
