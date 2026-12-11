//! sf-hud の部品をひととおり並べて動かす見本。`cargo run -p sf-hud --example gallery`

#[path = "common/capture.rs"]
mod capture;

use egui::{Pos2, Rect, RichText};
use sf_hud::{self as hud, AMBER, CYAN, GREEN, MAGENTA, TEXT_DIM, fx, holo};

fn main() -> eframe::Result {
    eframe::run_native(
        "sf-hud gallery",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            hud::apply_theme(&cc.egui_ctx);
            Ok(Box::new(Gallery::default()))
        }),
    )
}

const MODES: [(holo::Mode, &str); 9] = [
    (holo::Mode::Offline, "Offline"),
    (holo::Mode::Searching, "Searching"),
    (holo::Mode::Acquired, "Acquired"),
    (holo::Mode::Linked, "Linked"),
    (holo::Mode::Transmitting, "Transmitting"),
    (holo::Mode::Lost, "Lost"),
    (holo::Mode::Standby, "Standby"),
    (holo::Mode::Vanish, "Vanish"),
    (holo::Mode::Idle, "Idle"),
];

struct Gallery {
    units: usize,
    mode: holo::Mode,
    mode_since: f64,
    scan_since: Option<f64>,
    fx: Vec<(fx::Kind, f64)>,
    texts: fx::Texts,
    holo_texts: holo::Texts,
    shape: holo::Wireframe,
    radar: Pos2,
    holo: Pos2,
    button: Rect,
    /// README の見本用: SF_HUD_DEMO=<演出名> で、起動直後にその演出を出す
    demo: Option<String>,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            units: 3,
            mode: holo::Mode::Acquired,
            mode_since: 0.0,
            scan_since: None,
            fx: Vec::new(),
            texts: fx::Texts::default(),
            holo_texts: holo::Texts::default(),
            shape: holo::Wireframe::default(),
            radar: Pos2::ZERO,
            holo: Pos2::ZERO,
            button: Rect::NOTHING,
            demo: std::env::var("SF_HUD_DEMO").ok(),
        }
    }
}

impl eframe::App for Gallery {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t = capture::time(ctx);
        self.play_demo(t);
        let scanning = self.scan_since.is_some_and(|s| t - s < 2.5);
        hud::paint_background(ctx, t);
        let margin = egui::Frame::new().inner_margin(12);

        egui::SidePanel::left("left").frame(margin).exact_width(300.0).resizable(false).show(ctx, |ui| {
            hud::panel(ui, "RADAR", CYAN, |ui| {
                ui.vertical_centered(|ui| {
                    let blips = [
                        hud::Blip { angle: 0.6, dist: 0.5, selected: true, lost: false, vanish: None },
                        hud::Blip { angle: 2.4, dist: 0.8, selected: false, lost: true, vanish: None },
                        hud::Blip { angle: 4.1, dist: 0.3, selected: false, lost: false, vanish: None },
                    ];
                    self.radar = hud::radar(ui, 220.0, t, scanning, &blips).rect.center();
                    ui.add_space(30.0);
                    if hud::hype_button(ui, "SCAN", t).clicked() {
                        self.scan_since = Some(t);
                    }
                    ui.add_space(24.0);
                });
            });
            ui.add_space(8.0);
            hud::panel(ui, "FX", MAGENTA, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut fire = |ui: &mut egui::Ui, label: &str, kind: fx::Kind| {
                        if hud::button(ui, label, CYAN, true).clicked() {
                            self.fx.push((kind, t));
                        }
                    };
                    fire(ui, "FOUND", fx::Kind::Found(self.units));
                    fire(ui, "ANNOUNCE", fx::Kind::Announce(self.units));
                    fire(ui, "NOT FOUND", fx::Kind::NotFound);
                    fire(ui, "BOOM", fx::Kind::Boom(self.holo));
                    fire(ui, "LAUNCH", fx::Kind::Launch(self.button.center()));
                    fire(ui, "PACKET", fx::Kind::Packet(self.button.center()));
                    fire(ui, "VERIFIED", fx::Kind::Verified(self.button.expand(40.0)));
                    fire(ui, "FAILED", fx::Kind::Failed(self.button.expand(40.0)));
                });
                self.button = ui.min_rect();
            });
        });

        egui::CentralPanel::default().frame(margin).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("UNITS").color(TEXT_DIM));
                for n in 1..=4 {
                    if ui.selectable_label(self.units == n, n.to_string()).clicked() {
                        self.units = n;
                    }
                }
                ui.add_space(16.0);
                ui.label(RichText::new("MODE").color(TEXT_DIM));
                for (m, name) in MODES {
                    if ui.selectable_label(self.mode == m, name).clicked() {
                        self.mode = m;
                        self.mode_since = t;
                    }
                }
            });
            ui.add_space(8.0);
            let name = MODES.iter().find(|(m, _)| *m == self.mode).map_or("", |(_, n)| n);
            let lines: Vec<[(&str, String); 2]> = (0..self.units)
                .map(|i| {
                    let mode = if i == 0 || self.units == 1 { name } else { "Idle" };
                    [("UNIT", format!("#{}", i + 1)), ("MODE", mode.to_uppercase())]
                })
                .collect();
            let views: Vec<holo::View> = (0..self.units)
                .map(|i| holo::View {
                    // 先頭の台だけ選んだモード、残りは待機
                    mode: if i == 0 || self.units == 1 { self.mode } else { holo::Mode::Idle },
                    since: self.mode_since,
                    acquired_at: self.mode_since + i as f64 * 0.3,
                    lines: &lines[i],
                    progress: ((t - self.mode_since) / 3.0).fract() as f32,
                    bar: i == 0,
                    selected: i == 0,
                    seed: i as u32 * 7919,
                    shape: &self.shape,
                    overlay: None,
                })
                .collect();
            let (centers, _) = holo::show_fleet(ui, 340.0, t, &views, &self.holo_texts);
            self.holo = centers[0];
            ui.add_space(10.0);
            hud::panel(ui, "WIDGETS", AMBER, |ui| {
                ui.horizontal(|ui| {
                    hud::status_lamp(ui, GREEN, false, t);
                    ui.label("LINKED");
                    hud::status_lamp(ui, MAGENTA, true, t);
                    ui.label("LOST");
                });
                hud::banner(ui, "BANNER TEXT", AMBER);
            });
        });

        if let Some(s) = self.scan_since.filter(|_| scanning) {
            hud::scan_overlay(ctx, self.radar, (t - s) as f32, t);
        }
        self.fx.retain(|(k, s)| ((t - s) as f32) < k.duration());
        let list: Vec<(fx::Kind, f32)> = self.fx.iter().map(|(k, s)| (*k, (t - s) as f32)).collect();
        fx::draw_all(ctx, &list, t, &fx::Anchors { origin: self.radar, target: self.holo, texts: &self.texts });
        capture::after_frame(ctx, t);
        ctx.request_repaint();
    }
}

impl Gallery {
    /// SF_HUD_DEMO で指定された演出を、画面の配置が決まったころ（0.5 秒）に一度だけ出す
    fn play_demo(&mut self, t: f64) {
        if t < 0.5 {
            return;
        }
        let Some(name) = self.demo.take() else { return };
        let kind = match name.as_str() {
            "found" => fx::Kind::Found(self.units),
            "announce" => fx::Kind::Announce(self.units),
            "not_found" => fx::Kind::NotFound,
            "boom" => fx::Kind::Boom(self.holo),
            "launch" => fx::Kind::Launch(self.button.center()),
            "verified" => fx::Kind::Verified(self.button.expand(40.0)),
            "failed" => fx::Kind::Failed(self.button.expand(40.0)),
            "scan" => {
                self.scan_since = Some(t);
                return;
            }
            _ => return,
        };
        self.fx.push((kind, t));
    }
}
