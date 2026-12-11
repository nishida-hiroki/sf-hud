//! 3D のブラックホールと爆発の見本。`cargo run --example space`
//!
//! ドラッグでカメラを回す、ホイールで寄る / 引く。クリックした方向に爆発を起こす。
//! 何もしなければ、ときどき勝手に爆発する。

use egui::RichText;
use sf_hud::space::{self, BlackHole, EXPLOSION_SECS, Projection};
use sf_hud::{self as hud, AMBER, CYAN, TEXT_DIM};

fn main() -> eframe::Result {
    eframe::run_native(
        "sf-hud space",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            hud::apply_theme(&cc.egui_ctx);
            Ok(Box::new(Space::default()))
        }),
    )
}

struct Space {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    hole: BlackHole,
    /// (位置, 始めた時刻, 種)
    booms: Vec<([f32; 3], f64, u32)>,
    next_auto: f64,
    count: u32,
}

impl Default for Space {
    fn default() -> Self {
        Self { yaw: 0.4, pitch: 0.28, zoom: 1.0, hole: BlackHole::default(), booms: Vec::new(), next_auto: 1.5, count: 0 }
    }
}

impl eframe::App for Space {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time);
        hud::paint_background(ctx, t);

        egui::SidePanel::right("controls").exact_width(240.0).resizable(false).show(ctx, |ui| {
            hud::panel(ui, "BLACK HOLE", AMBER, |ui| {
                ui.label(RichText::new("STRENGTH").color(TEXT_DIM).small());
                ui.add(egui::Slider::new(&mut self.hole.strength, 0.0..=1.0));
                ui.label(RichText::new("TILT").color(TEXT_DIM).small());
                ui.add(egui::Slider::new(&mut self.hole.tilt, -0.8..=0.8));
                ui.label(RichText::new("RADIUS").color(TEXT_DIM).small());
                ui.add(egui::Slider::new(&mut self.hole.radius, 0.1..=0.6));
            });
            ui.add_space(8.0);
            hud::panel(ui, "EXPLOSION", CYAN, |ui| {
                if hud::button(ui, "DETONATE", CYAN, true).clicked() {
                    self.detonate(t);
                }
                ui.label(RichText::new("Drag: rotate / Wheel: zoom / Click: detonate").color(TEXT_DIM).small());
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            let rect = ui.max_rect();
            let resp = ui.interact(rect, ui.id().with("view"), egui::Sense::click_and_drag());
            let drag = resp.drag_delta();
            self.yaw += drag.x * 0.006;
            self.pitch = (self.pitch + drag.y * 0.004).clamp(-1.2, 1.2);
            self.zoom = (self.zoom * (1.0 + ui.input(|i| i.smooth_scroll_delta.y) * 0.001)).clamp(0.4, 3.0);
            if !resp.dragged() {
                self.yaw += 0.0015; // ゆっくり回り続ける
            }
            let proj = Projection::new(rect.center(), rect.height() * 0.16 * self.zoom, self.yaw, self.pitch);
            if resp.clicked() {
                self.detonate(t);
            }
            if t > self.next_auto {
                self.detonate(t);
            }

            let p = ui.painter_at(rect);
            space::black_hole(&p, &proj, &self.hole, t);
            self.booms.retain(|(_, s, _)| ((t - s) as f32) < EXPLOSION_SECS);
            for (at, s, seed) in &self.booms {
                space::explosion(&p, &proj, *at, 0.7, (t - s) as f32, *seed);
            }
        });

        dev_screenshot(ctx, t);
        ctx.request_repaint();
    }
}

impl Space {
    /// ブラックホールのまわりのどこかで爆発させる
    fn detonate(&mut self, t: f64) {
        self.count += 1;
        let a = self.count as f32 * 2.39996;
        let r = 1.7 + (self.count % 3) as f32 * 0.35;
        self.booms.push(([r * a.cos(), 0.3 * (a * 1.7).sin(), r * a.sin()], t, self.count * 7919));
        self.next_auto = t + 3.5;
    }
}

/// 画面確認用: SF_HUD_SHOT=<path.ppm> で、SF_HUD_SHOT_AFTER 秒（既定 4）後に画面を保存して終了する。
fn dev_screenshot(ctx: &egui::Context, t: f64) {
    let Ok(path) = std::env::var("SF_HUD_SHOT") else { return };
    let delay: f64 = std::env::var("SF_HUD_SHOT_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(4.0);
    let id = egui::Id::new("shot");
    if t > delay && !ctx.data_mut(|d| *d.get_temp_mut_or(id, false)) {
        ctx.data_mut(|d| d.insert_temp(id, true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }
    let image = ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })
    });
    if let Some(img) = image {
        let mut out = format!("P6\n{} {}\n255\n", img.size[0], img.size[1]).into_bytes();
        for p in &img.pixels {
            out.extend_from_slice(&[p.r(), p.g(), p.b()]);
        }
        let _ = std::fs::write(&path, out);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
