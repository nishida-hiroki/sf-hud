# sf-hud

[egui](https://github.com/emilk/egui) 用の、SF の HUD 風ウィジェットと全画面演出。依存は egui だけ。

- **ウィジェット**: テーマ、背景のグリッド、角カッコ付きパネル、ボタン、押してほしいときに派手に光るボタン、レーダー、ステータスランプ、バナー
- **全画面演出（`fx`）**: 発見、未発見、ブラックホールに吸い込まれてからの爆発、送信開始、データの粒、成功 / 失敗のスタンプ
- **ホログラム（`holo`）**: 線で作った立体を、組み立て・ロックオン・途絶・消滅などのアニメーションつきで表示。複数を横に並べられ、形も文言も自由に渡せる

アニメーションはすべて「今の時刻」から決まるので、状態は持たない。何をいつ出すかは使う側が決める。

## 使い方

```toml
[dependencies]
sf-hud = { git = "https://github.com/nishida-hiroki/sf-hud" }
```

```rust
// 起動時に 1 回
sf_hud::apply_theme(ctx);

// 毎フレーム
let t = ctx.input(|i| i.time);
sf_hud::paint_background(ctx, t);
egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
    sf_hud::panel(ui, "STATUS", sf_hud::CYAN, |ui| {
        if sf_hud::hype_button(ui, "SCAN", t).clicked() {
            // ...
        }
    });
});
ctx.request_repaint();
```

全画面演出は、(演出, 始めた時刻) を覚えておいて毎フレーム `fx::draw_all` に経過秒を渡す。
ホログラムは `holo::show_fleet` に `holo::View` を並べて渡す。立体は `holo::Wireframe::new(線分の一覧)` で好きな形を作れる。
立体のまわりに独自の描画（噴射やビームなど）を足したいときは `View::overlay` を使う。

## 見本

```sh
cargo run --example gallery
```

## ライセンス

MIT または Apache-2.0 のどちらか好きな方。

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)
