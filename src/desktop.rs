use crate::server::Server;
use eframe::egui::{self, Color32, RichText, ViewportCommand};
use std::{path::PathBuf, time::Duration};

const NAVY: Color32 = Color32::from_rgb(26, 51, 83);
const GOLD: Color32 = Color32::from_rgb(232, 201, 106);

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
        egui::TopBottomPanel::top("brand")
            .frame(egui::Frame::new().fill(NAVY).inner_margin(22))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("FRCA   /   OFFICE BEARERS")
                        .size(12.)
                        .strong()
                        .color(GOLD),
                );
                ui.add_space(6.);
                ui.label(
                    RichText::new("Election server")
                        .size(27.)
                        .strong()
                        .color(Color32::WHITE),
                );
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(22))
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(NAVY);
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.content(ui);
                });
            });
    }
}

impl Desktop {
    fn content(&mut self, ui: &mut egui::Ui) {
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
            ui.label(format!("  127.0.0.1:{}", self.port));
        });
        ui.add_space(8.);
        ui.label("Keep this window open while phones and the projector are connected.");
        ui.add_space(16.);
        ui.horizontal_wrapped(|ui| {
            for (name, path) in [
                ("Admin panel", "/admin"),
                ("Projector", "/display"),
                ("Voter page", "/"),
            ] {
                let button = egui::Button::new(RichText::new(name).color(Color32::WHITE).size(15.))
                    .fill(NAVY);
                if ui.add_sized([125., 38.], button).clicked() {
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
            .with_inner_size([502., 500.])
            .with_min_inner_size([360., 360.]),
        ..Default::default()
    };
    eframe::run_native(
        "FRCA Election",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            if desktop.error.is_none() && desktop.smoke.is_none() {
                desktop.open("/admin");
            }
            Ok(Box::new(desktop))
        }),
    )
    .map_err(|e| e.to_string())
}
