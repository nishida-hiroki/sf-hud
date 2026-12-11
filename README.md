# sf-hud

[egui](https://github.com/emilk/egui) 用の、SF の HUD 風ウィジェットと全画面演出。依存は egui だけ。

![3D のブラックホールと爆発](docs/space.gif)

- **ウィジェット**: テーマ、背景のグリッド、角カッコ付きパネル、ボタン、押してほしいときに派手に光るボタン、レーダー、ステータスランプ、バナー
- **全画面演出（`fx`）**: 発見（とレーダーの光なしの告知）、未発見、ブラックホールに吸い込まれてからの爆発、送信開始、データの粒、成功 / 失敗のスタンプ
- **ホログラム（`holo`）**: 線で作った立体を、組み立て・ロックオン・途絶・消滅などのアニメーションつきで表示。複数を横に並べられ、形も文言も自由に渡せる
- **3D 空間（`space`）**: 透視投影と、降着円盤つきのブラックホール、光芒と光条を散らす爆発。カメラを回しても立体として見える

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

![部品をひととおり並べた gallery](docs/gallery.png)

```sh
cargo run --example gallery   # ウィジェット・全画面演出・ホログラム
cargo run --example space     # 3D のブラックホールと爆発（ドラッグで回転、ホイールで拡大、クリックで爆発）
```

| 発見の演出（`fx::Kind::Found`） | レーダーのスキャン（`scan_overlay`） |
| --- | --- |
| ![CONTACT ACQUIRED](docs/fx-found.png) | ![スキャン中のレーダー](docs/scan.png) |

見本の画像は、見本プログラムに環境変数を渡して撮っている（`examples/common/capture.rs`）。

```sh
# gallery で起動直後に演出を出し、1.4 秒後の画面を保存
SF_HUD_DEMO=found SF_HUD_SHOT=found.ppm SF_HUD_SHOT_AFTER=1.4 cargo run --example gallery
# space の 1.2〜4.6 秒を 15 コマ/秒で連番保存
SF_HUD_REC=frames SF_HUD_REC_FPS=15 SF_HUD_REC_FROM=1.2 SF_HUD_REC_TO=4.6 cargo run --example space
```

## ライセンス

MIT または Apache-2.0 のどちらか好きな方。

- [LICENSE-MIT](LICENSE-MIT)
- [LICENSE-APACHE](LICENSE-APACHE)
