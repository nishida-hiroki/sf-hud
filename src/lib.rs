//! egui 用の SF の HUD 風の見た目。依存は egui だけ。
//!
//! - ルート（widgets） … 配色、テーマ、背景のグリッド、角カッコ付きパネル、ボタン、レーダー、スキャン中の全画面演出
//! - [`fx`] … 一度きりの全画面演出（発見、未発見、ブラックホールと爆発、送信、送信結果の判定）
//! - [`space`] … 奥行きのある 3D の演出（ブラックホール、爆発）と、3D の点を画面に写す投影
//! - [`holo`] … 立体のワイヤーフレームのホログラム（形は自由に渡せる。複数を横に並べられる）
//!
//! アニメーションはすべて「今の時刻 t（秒）」から決まるので、呼ぶ側は毎フレーム描き直すだけでよい
//! （`ctx.request_repaint()` などで 60fps 程度に保つ）。状態は持たないので、何をいつ出すかは呼ぶ側が決める。
//!
//! ```no_run
//! # fn ui(ctx: &egui::Context, t: f64) {
//! sf_hud::apply_theme(ctx); // 起動時に 1 回
//! sf_hud::paint_background(ctx, t);
//! egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
//!     sf_hud::panel(ui, "STATUS", sf_hud::CYAN, |ui| {
//!         if sf_hud::hype_button(ui, "SCAN", t).clicked() { /* ... */ }
//!     });
//! });
//! # }
//! ```
//!
//! 実際に動かして見るには `cargo run -p sf-hud --example gallery`。

mod widgets;

pub mod fx;
pub mod holo;
pub mod space;

pub use widgets::*;
