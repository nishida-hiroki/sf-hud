//! ホログラム表示。渡された立体（[`Wireframe`]）を組み立てるアニメーションつきで、painter に自前で投影して描く。
//! 複数の対象を横に並べられる（[`show_fleet`]）。

use std::f32::consts::TAU;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::{AMBER, CYAN, CYAN_DIM, MAGENTA, TEXT, TEXT_DIM, alpha};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 対象なし
    Offline,
    /// スキャン中
    Searching,
    /// 対象を選んだ直後（組み立てアニメーション）
    Acquired,
    /// つながっている
    Linked,
    /// 送信中
    Transmitting,
    /// 応答が途絶えた
    Lost,
    /// 応答は戻ったが、まだつなぎ直していない
    Standby,
    /// 途絶が続いたのでリストから消える（爆散）
    Vanish,
    /// 応答しているが選ばれていない（複数並べたとき）
    Idle,
}

pub struct View<'a> {
    pub mode: Mode,
    /// 今のモードに入った時刻
    pub since: f64,
    /// 対象を選んだ時刻（組み立てアニメーションの起点）
    pub acquired_at: f64,
    pub lines: &'a [(&'a str, String)],
    /// スキャンの進み具合（0..1、Searching のときだけ使う）
    pub progress: f32,
    /// 進捗バーを描くか（複数並べたときは 1 か所だけ）
    pub bar: bool,
    /// 選ばれている（枠を明るく描く）
    pub selected: bool,
    /// 対象ごとの見た目のばらつきの種（ID など）
    pub seed: u32,
    /// 映す立体
    pub shape: &'a Wireframe,
    /// 立体のまわりに使う側が描き足すもの（ビームや噴射など）。立体と同じ向きで投影される。
    pub overlay: Option<&'a dyn Fn(&Overlay)>,
}

/// [`View::overlay`] に渡される、描き足すための材料
pub struct Overlay<'p> {
    pub painter: &'p Painter,
    pub proj: &'p Projection,
    /// 今の時刻（秒）
    pub t: f64,
    pub mode: Mode,
    /// 今のモードに入ってからの秒
    pub age: f32,
    /// 今のモードの色
    pub color: Color32,
}

/// ホログラムの中に出す文言
#[derive(Clone)]
pub struct Texts {
    pub acquired: String,
    pub offline: String,
    pub searching: String,
    pub lost: String,
    /// Lost の下に経過秒と並べて出す
    pub lost_detail: String,
    pub vanished: String,
    pub standby: String,
    pub transmitting: String,
    /// 進捗バーの横（Searching）
    pub progress: String,
}

impl Default for Texts {
    fn default() -> Self {
        Self {
            acquired: "TARGET ACQUIRED".into(),
            offline: "NO SIGNAL".into(),
            searching: "SEARCHING".into(),
            lost: "SIGNAL LOST".into(),
            lost_detail: "NO RESPONSE".into(),
            vanished: "CONTACT TERMINATED".into(),
            standby: "SIGNAL DETECTED".into(),
            transmitting: ">>> TRANSMITTING >>>".into(),
            progress: "PROGRESS".into(),
        }
    }
}

/// 3 次元の点（x: 右、y: 上、z: 手前）
pub type V3 = [f32; 3];

/// ホログラムに映す立体。線分の集まりで、だいたい幅 2・高さ 1 くらいの大きさで原点のまわりに作る。
#[derive(Clone)]
pub struct Wireframe {
    pub edges: Vec<(V3, V3)>,
    /// 床（同心円を描く高さ）
    pub floor: f32,
    /// 走査線を流す面（z が一定の長方形。前面の窓など）
    pub screen: Option<Screen>,
}

#[derive(Clone, Copy)]
pub struct Screen {
    pub center: V3,
    pub half_w: f32,
    pub half_h: f32,
}

impl Wireframe {
    /// 線分から作る。床は立体の一番下から少し離す。
    pub fn new(edges: Vec<(V3, V3)>) -> Self {
        let bottom = edges.iter().flat_map(|(a, b)| [a[1], b[1]]).fold(f32::MAX, f32::min);
        Self { edges, floor: bottom - 0.4, screen: None }
    }

    /// 箱（w, h, d は半分の長さ）。前面に走査線の面がある。
    pub fn boxed(w: f32, h: f32, d: f32) -> Self {
        let c = |x: f32, y: f32, z: f32| [x * w, y * h, z * d];
        let mut e = Vec::new();
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            e.push((c(x, y, -1.0), c(x, y, 1.0)));
        }
        for z in [-1.0, 1.0] {
            let r = [c(-1.0, -1.0, z), c(1.0, -1.0, z), c(1.0, 1.0, z), c(-1.0, 1.0, z)];
            for i in 0..4 {
                e.push((r[i], r[(i + 1) % 4]));
            }
        }
        Self {
            screen: Some(Screen { center: [0.0, 0.0, d + 0.01], half_w: w * 0.7, half_h: h * 0.5 }),
            ..Self::new(e)
        }
    }

    /// 立体の一番上
    fn top(&self) -> f32 {
        self.edges.iter().flat_map(|(a, b)| [a[1], b[1]]).fold(f32::MIN, f32::max)
    }
}

impl Default for Wireframe {
    fn default() -> Self {
        Self::boxed(0.9, 0.4, 0.6)
    }
}

/// 立体の座標を画面へ写す（[`Overlay`] で描き足すときに使う）
pub struct Projection {
    yaw: f32,
    pitch: f32,
    center: Pos2,
    scale: f32,
}

impl Projection {
    /// 回転後の座標（z が大きいほど手前）
    fn rotate(&self, p: V3) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let x = p[0] * cy + p[2] * sy;
        let z = -p[0] * sy + p[2] * cy;
        let y = p[1] * cp - z * sp;
        let z = p[1] * sp + z * cp;
        [x, y, z]
    }

    /// 立体の座標 p を画面の位置へ。2 つ目は奥行き（大きいほど手前、だいたい -1.5..1.5）
    pub fn project(&self, p: V3) -> (Pos2, f32) {
        let r = self.rotate(p);
        let k = 4.2 / (4.2 - r[2]);
        (pos2(self.center.x + r[0] * k * self.scale, self.center.y - r[1] * k * self.scale), r[2])
    }
}

/// 0..1 を滑らかに
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

/// 決まった値を返す疑似乱数（0..1）
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

fn glow_line(p: &Painter, a: Pos2, b: Pos2, color: Color32, a_mul: f32, width: f32) {
    p.line_segment([a, b], Stroke::new(width * 4.0, alpha(color, 0.10 * a_mul)));
    p.line_segment([a, b], Stroke::new(width, alpha(color, a_mul)));
}

fn circle3d(cam: &Projection, p: &Painter, y: f32, r: f32, color: Color32, a: f32, width: f32) {
    let n = 64;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * TAU;
            cam.project([r * t.cos(), y, r * t.sin()]).0
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(width, alpha(color, a))));
}

/// views の数だけホログラムを横に並べて描く。
/// 返り値はそれぞれの立体の中心の画面座標（演出の起点）と、クリックされたものの番号。
pub fn show_fleet(ui: &mut Ui, height: f32, t: f64, views: &[View], texts: &Texts) -> (Vec<Pos2>, Option<usize>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, alpha(crate::PANEL, 0.6));
    let n = views.len().max(1);
    let w = rect.width() / n as f32;
    let mut centers = Vec::with_capacity(n);
    let mut clicked = None;
    for (i, view) in views.iter().enumerate() {
        let slot = Rect::from_min_size(pos2(rect.left() + w * i as f32, rect.top()), vec2(w, rect.height()));
        if n > 1 {
            let resp = ui.interact(slot, ui.id().with(("holo", i)), Sense::click());
            if resp.clicked() {
                clicked = Some(i);
            }
            if resp.hovered() && !view.selected {
                p.rect_filled(slot.shrink(4.0), 2.0, alpha(CYAN, 0.04));
            }
            if i > 0 {
                // 境目の細い点線
                let x = slot.left();
                for k in 0..((rect.height() / 8.0) as usize) {
                    let y = rect.top() + 4.0 + k as f32 * 8.0;
                    p.line_segment([pos2(x, y), pos2(x, y + 3.0)], Stroke::new(1.0_f32, alpha(CYAN_DIM, 0.35)));
                }
            }
        }
        centers.push(draw(&ui.painter_at(slot), slot, t, view, texts, n == 1));
    }
    let frame = views.iter().find(|v| v.selected).map_or(CYAN_DIM, |v| mode_color(v.mode));
    crate::paint_brackets(&p, rect.shrink(1.0), alpha(frame, 0.7), 14.0);
    (centers, clicked)
}

fn mode_color(mode: Mode) -> Color32 {
    match mode {
        Mode::Offline | Mode::Idle => CYAN_DIM,
        Mode::Searching => AMBER,
        Mode::Acquired | Mode::Linked => CYAN,
        Mode::Transmitting | Mode::Lost | Mode::Vanish => MAGENTA,
        Mode::Standby => AMBER,
    }
}

/// 1 つ分を rect の中に描いて、立体の中心の画面座標を返す。solo は 1 つだけのとき。
fn draw(p: &Painter, rect: Rect, t: f64, view: &View, texts: &Texts, solo: bool) -> Pos2 {
    let p = p.clone();
    let shape = view.shape;
    let floor_y = shape.floor;
    let tf = t as f32;
    let age = (t - view.since) as f32;
    let acq_age = (t - view.acquired_at) as f32;

    let color = mode_color(view.mode);

    // 中央の淡い光（1 つだけのときは左の文字を避けて少し右へ）
    let shift = if solo { rect.width() * 0.08 } else { 0.0 };
    let mut model_center = pos2(rect.center().x + shift, rect.center().y - rect.height() * 0.06);
    let anchor = model_center;
    if view.mode == Mode::Vanish {
        // 重力に引かれて細かく震える
        let amp = 1.5 * (1.0 - ease((age - 1.5) / 0.5));
        model_center += vec2((tf * 90.0).sin() * amp, (tf * 71.0).cos() * amp);
    }
    for i in 0..6 {
        let r = rect.height() * (0.15 + i as f32 * 0.08);
        p.circle_filled(model_center, r, alpha(color, 0.012));
    }

    // 回転の速さはモードで変える
    let spin = match view.mode {
        Mode::Offline => 0.15,
        Mode::Searching => 1.1,
        Mode::Acquired => 0.6,
        Mode::Linked => 0.0,
        Mode::Transmitting => 0.0,
        Mode::Lost | Mode::Vanish => 0.0,
        Mode::Standby => 0.12,
        Mode::Idle => 0.2,
    };
    let yaw = if matches!(view.mode, Mode::Lost | Mode::Vanish) {
        // 途絶: その場で固まり、ときどき跳ねる
        -0.55 + if hash((tf * 8.0) as u32) > 0.8 { (hash((tf * 31.0) as u32) - 0.5) * 0.5 } else { 0.0 }
    } else if matches!(view.mode, Mode::Linked | Mode::Transmitting) {
        // つながったら正面寄りでゆっくり首を振る
        -0.55 + 0.45 * (tf * 0.35).sin()
    } else {
        -0.6 + tf * spin
    };
    // 1 つずつ向きを少しずらす（同じ向きで並ぶと単調）
    let yaw = yaw + if solo { 0.0 } else { (hash(view.seed) - 0.5) * 0.8 };
    let cam = Projection {
        yaw,
        pitch: 0.38 + 0.04 * (tf * 0.5).sin(),
        center: model_center,
        scale: rect.height().min(rect.width() * 0.5) * 0.36,
    };

    // 床の同心円と、広がるパルス（吸い込み中は降着円盤に置き換える）
    let floor = view.mode != Mode::Vanish;
    for (i, r) in [0.7, 1.15, 1.6].iter().enumerate().filter(|_| floor) {
        circle3d(&cam, &p, floor_y, *r, color, 0.28 - i as f32 * 0.07, 1.0);
    }
    let pulse_speed = if view.mode == Mode::Searching { 1.6 } else { 0.6 };
    for k in (0..3).filter(|_| floor) {
        let ph = ((tf * pulse_speed + k as f32 / 3.0) % 1.0) as f32;
        circle3d(&cam, &p, floor_y, 0.3 + ph * 1.8, color, 0.45 * (1.0 - ph), 1.5);
    }
    // 床から立体へ伸びる投影光
    for i in (0..10).filter(|_| floor) {
        let a = i as f32 / 10.0 * TAU + tf * 0.4;
        let (f, _) = cam.project([0.7 * a.cos(), floor_y, 0.7 * a.sin()]);
        let (u, _) = cam.project([0.35 * a.cos(), floor_y + 0.32, 0.35 * a.sin()]);
        p.line_segment([f, u], Stroke::new(1.0_f32, alpha(color, 0.10)));
    }

    // 使う側が描き足すもの（立体の線より奥に描かれる）
    if let Some(f) = view.overlay {
        f(&Overlay { painter: &p, proj: &cam, t, mode: view.mode, age, color });
    }

    // 立体
    let all = &shape.edges;
    let n = all.len();
    let assemble = view.mode != Mode::Offline && view.mode != Mode::Searching;
    let flicker_base = match view.mode {
        // 消えたあとは、うっすらと戻ってくる
        Mode::Offline => 0.35 * ease(age / 2.0),
        Mode::Standby => 0.55,
        Mode::Idle => 0.6,
        _ => 1.0,
    };
    let mut min = pos2(f32::MAX, f32::MAX);
    let mut max = pos2(f32::MIN, f32::MIN);

    // 走査面（スキャン中に上下する）
    let scan_y = if view.mode == Mode::Searching {
        Some(floor_y + (shape.top() + 0.15 - floor_y) * (0.5 + 0.5 * (tf * 2.2).sin()))
    } else {
        None
    };

    for (i, (a, b)) in all.iter().enumerate() {
        let mut a = *a;
        let mut b = *b;
        let mut vis = 1.0;
        if assemble {
            // 部品が四方から飛んできて組み上がる
            let delay = i as f32 / n as f32 * 0.9;
            let k = ease((acq_age - delay) / 0.55);
            let off = [
                (hash(i as u32 * 3) - 0.5) * 6.0,
                (hash(i as u32 * 3 + 1) - 0.3) * 4.0,
                (hash(i as u32 * 3 + 2) - 0.5) * 6.0,
            ];
            for j in 0..3 {
                a[j] += off[j] * (1.0 - k);
                b[j] += off[j] * (1.0 - k);
            }
            vis = k;
        }
        if vis <= 0.0 {
            continue;
        }
        let (pa, za) = cam.project(a);
        let (pb, zb) = cam.project(b);
        // 奥の線は暗く
        let depth = 0.35 + 0.65 * (((za + zb) * 0.5 + 1.2) / 2.4).clamp(0.0, 1.0);
        let mut f = vis * depth * flicker_base;
        if view.mode == Mode::Offline {
            // 信号が来ていないホログラムのちらつき
            f *= 0.5 + 0.5 * hash((tf * 12.0) as u32 + i as u32 * 7);
        }
        if view.mode == Mode::Vanish {
            // 線を細かく区切り、点ごとに穴へ落とす（内側の点が先に落ちるので、線が引き伸ばされて曲がる）
            let reach = cam.scale * 1.6;
            let seg = 8;
            let pts: Vec<(Pos2, f32)> = (0..=seg)
                .map(|s| {
                    let u = s as f32 / seg as f32;
                    let q = cam.project([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]).0;
                    infall(q, anchor, age, reach, 1.0)
                })
                .collect();
            for w in pts.windows(2) {
                let s = w[0].1.max(w[1].1);
                if s >= 0.98 {
                    continue;
                }
                let col = MAGENTA.lerp_to_gamma(Color32::WHITE, (s * 1.6).min(1.0));
                glow_line(&p, w[0].0, w[1].0, col, (0.5 + 0.5 * depth) * (1.0 - s * s), 1.5);
            }
            continue;
        }
        if view.mode == Mode::Lost {
            // 途絶: 線が激しく明滅し、ばらばらにずれて崩れていく
            let fall = ease(age / 2.5) * 0.35;
            let j = [
                (hash(i as u32 * 11 + (tf * 15.0) as u32) - 0.5) * 0.06 + (hash(i as u32 * 13) - 0.5) * fall,
                (hash(i as u32 * 17) - 0.5) * fall - fall * 0.4,
                (hash(i as u32 * 19) - 0.5) * fall,
            ];
            for k in 0..3 {
                a[k] += j[k];
                b[k] += j[k];
            }
            let (pa2, _) = cam.project(a);
            let (pb2, _) = cam.project(b);
            let on = hash((tf * 20.0) as u32 + i as u32 * 3) > 0.35;
            if on {
                glow_line(&p, pa2, pb2, MAGENTA, depth, 1.3);
            }
            for q in [pa2, pb2] {
                min = min.min(q);
                max = max.max(q);
            }
            continue;
        }
        let mut c = color;
        if let Some(sy) = scan_y {
            let near = 1.0 - (((a[1] + b[1]) * 0.5 - sy).abs() / 0.12).min(1.0);
            f = f.max(near);
            if near > 0.0 {
                c = Color32::WHITE;
            }
        }
        glow_line(&p, pa, pb, c, f, 1.3);
        for q in [pa, pb] {
            min = min.min(q);
            max = max.max(q);
        }
    }
    if view.mode == Mode::Vanish {
        black_hole(&p, anchor, cam.scale, age, tf);
    }
    if view.mode == Mode::Searching {
        // 灯台のように回るビーム
        let fy = floor_y + 0.02;
        for k in 0..4 {
            let base = tf * 2.6 + k as f32 * TAU / 4.0;
            for j in 0..10 {
                let a0 = base - j as f32 * 0.05;
                let a1 = a0 + 0.12;
                let (c0, _) = cam.project([0.0, fy, 0.0]);
                let (e0, _) = cam.project([2.4 * a0.cos(), fy, 2.4 * a0.sin()]);
                let (e1, _) = cam.project([2.4 * a1.cos(), fy, 2.4 * a1.sin()]);
                p.add(egui::Shape::convex_polygon(
                    vec![c0, e0, e1],
                    alpha(AMBER, 0.10 * (1.0 - j as f32 / 10.0)),
                    Stroke::NONE,
                ));
            }
        }
        // 床から立ち上がる光の柱
        for k in 0..16u32 {
            let a = k as f32 / 16.0 * TAU + tf * 0.3;
            let h = 0.3 + 1.2 * hash((tf * 7.0) as u32 * 31 + k);
            let (b, _) = cam.project([1.6 * a.cos(), floor_y, 1.6 * a.sin()]);
            let (u, _) = cam.project([1.6 * a.cos(), floor_y + h, 1.6 * a.sin()]);
            glow_line(&p, b, u, AMBER, 0.5 * hash(k * 7 + (tf * 13.0) as u32), 1.5);
        }
    }
    if view.mode == Mode::Searching && view.bar {
        // 下の進捗バー
        let bar = Rect::from_min_size(pos2(rect.left() + 14.0, rect.bottom() - 22.0), vec2(rect.width() * 0.4, 8.0));
        p.rect_stroke(bar, 0.0, Stroke::new(1.0_f32, alpha(AMBER, 0.8)), egui::StrokeKind::Outside);
        let segs = 30;
        let filled = (view.progress * segs as f32) as usize;
        for s in 0..segs {
            let w = bar.width() / segs as f32;
            let r = Rect::from_min_size(pos2(bar.left() + s as f32 * w + 1.0, bar.top() + 1.0), vec2(w - 2.0, bar.height() - 2.0));
            if s < filled {
                p.rect_filled(r, 0.0, AMBER);
            } else if s == filled && (tf * 12.0).fract() < 0.5 {
                p.rect_filled(r, 0.0, Color32::WHITE);
            }
        }
        p.text(
            pos2(bar.right() + 10.0, bar.center().y),
            Align2::LEFT_CENTER,
            format!("{} {:>3.0}%", texts.progress, view.progress * 100.0),
            FontId::monospace(11.0),
            AMBER,
        );
    }
    if let Some(sy) = scan_y {
        circle3d(&cam, &p, sy, 1.25, AMBER, 0.8, 1.5);
        circle3d(&cam, &p, sy, 1.3, AMBER, 0.2, 5.0);
    }

    // 走査面の中を流れる走査線
    if let Some(sc) = shape.screen.filter(|_| !matches!(view.mode, Mode::Offline | Mode::Lost | Mode::Vanish)) {
        let k = if assemble { ease((acq_age - 1.0) / 0.4) } else { 1.0 };
        let (cx, ww, wh, wz) = (sc.center[0], sc.half_w, sc.half_h, sc.center[2]);
        for j in 0..7 {
            let y = sc.center[1] - wh + 2.0 * wh * ((tf * 0.8 + j as f32 / 7.0) % 1.0);
            let (l, _) = cam.project([cx - ww, y, wz]);
            let (r, _) = cam.project([cx + ww, y, wz]);
            p.line_segment([l, r], Stroke::new(1.0_f32, alpha(color, 0.35 * k)));
        }
    }

    // 組み上がった瞬間の閃光
    if assemble {
        let flash = 1.0 - ((acq_age - 1.4) / 0.5).clamp(0.0, 1.0);
        if acq_age > 1.4 && flash > 0.0 {
            let c = model_center;
            p.circle_filled(c, cam.scale * 1.4 * (1.0 - flash * 0.5), alpha(Color32::WHITE, 0.10 * flash));
            for i in 0..24 {
                let a = i as f32 / 24.0 * TAU;
                let r0 = cam.scale * (0.6 + (1.0 - flash) * 1.4);
                let r1 = r0 + 14.0 * flash;
                p.line_segment(
                    [c + vec2(a.cos(), a.sin()) * r0, c + vec2(a.cos(), a.sin()) * r1],
                    Stroke::new(1.5_f32, alpha(CYAN, flash)),
                );
            }
        }
    }

    // ロックオンの枠（枠全体から立体まで縮む）
    if assemble && min.x < max.x && !matches!(view.mode, Mode::Lost | Mode::Standby | Mode::Vanish | Mode::Idle) {
        let target = Rect::from_min_max(min, max).expand(10.0);
        let k = ease((acq_age - 0.2) / 1.2);
        let lock = Rect::from_min_max(
            rect.min + (target.min - rect.min) * k,
            rect.max + (target.max - rect.max) * k,
        );
        let blink = acq_age < 2.6 && (tf * 8.0).fract() < 0.5;
        let lc = if acq_age < 2.6 { if blink { MAGENTA } else { Color32::WHITE } } else { alpha(CYAN, 0.6) };
        crate::paint_brackets(&p, lock, lc, 12.0);
        if (1.4..3.4).contains(&acq_age) && blink {
            p.text(
                pos2(lock.center().x, lock.top() - 12.0),
                Align2::CENTER_BOTTOM,
                &texts.acquired,
                FontId::monospace(14.0),
                MAGENTA,
            );
        }
    }

    // 文字の表示
    let font = FontId::monospace(12.0);
    let mut y = rect.top() + 12.0;
    let typed = if assemble { ((acq_age - 1.2) * 40.0).max(0.0) as usize } else { usize::MAX };
    let mut budget = typed;
    for (k, v) in view.lines {
        let mut text = format!("{k:<6}{v}");
        if view.mode == Mode::Vanish {
            // 1 文字ずつ渦を巻いて穴へ吸い込まれる
            let cw = 7.2;
            for (j, ch) in text.chars().enumerate() {
                let q0 = pos2(rect.left() + 14.0 + j as f32 * cw + cw * 0.5, y + 7.0);
                let (q, s) = infall(q0, anchor, age, cam.scale * 1.6, 0.25);
                if s < 0.97 && ch != ' ' {
                    p.text(q, Align2::CENTER_CENTER, ch, font.clone(), alpha(TEXT.lerp_to_gamma(MAGENTA, s), 1.0 - s));
                }
            }
            text.clear();
        }
        let shown: String = text.chars().take(budget).collect();
        budget = budget.saturating_sub(text.chars().count());
        p.text(pos2(rect.left() + 14.0, y), Align2::LEFT_TOP, shown, font.clone(), TEXT);
        y += 17.0;
    }
    if assemble && !matches!(view.mode, Mode::Vanish | Mode::Idle) && (tf * 3.0).fract() < 0.5 {
        p.text(pos2(rect.left() + 14.0, y), Align2::LEFT_TOP, "_", font.clone(), CYAN);
    }

    match view.mode {
        Mode::Offline => {
            let glitch = if hash((tf * 6.0) as u32) > 0.85 { (hash((tf * 40.0) as u32) - 0.5) * 16.0 } else { 0.0 };
            for (dx, c) in [(-2.0, MAGENTA), (2.0, CYAN), (0.0, TEXT_DIM)] {
                p.text(
                    model_center + vec2(glitch + if glitch != 0.0 { dx } else { 0.0 }, cam.scale * 1.0),
                    Align2::CENTER_CENTER,
                    &texts.offline,
                    FontId::monospace(16.0),
                    alpha(c, if glitch != 0.0 || c == TEXT_DIM { 0.9 } else { 0.0 }),
                );
            }
        }
        Mode::Searching => {
            let dots = ".".repeat(((tf * 3.0) as usize) % 4);
            p.text(
                model_center + vec2(0.0, cam.scale * 1.0),
                Align2::CENTER_CENTER,
                format!("{}{dots:<3}", texts.searching),
                FontId::monospace(16.0),
                AMBER,
            );
        }
        Mode::Lost => {
            // 赤い警告帯と、ずれて重なる SIGNAL LOST
            let y = model_center.y + cam.scale * 0.95;
            let band = Rect::from_center_size(pos2(model_center.x, y), vec2(rect.width() * 0.5, 34.0));
            let on = (tf * 3.0).fract() < 0.65;
            p.rect_filled(band, 0.0, alpha(MAGENTA, if on { 0.18 } else { 0.06 }));
            for k in 0..14 {
                // 斜めの警告ストライプ
                let x = band.left() + (k as f32 * 22.0 + tf * 40.0) % band.width();
                p.line_segment([pos2(x, band.top()), pos2(x + 10.0, band.bottom())], Stroke::new(3.0_f32, alpha(MAGENTA, 0.12)));
            }
            let gx = if hash((tf * 10.0) as u32) > 0.7 { (hash((tf * 50.0) as u32) - 0.5) * 18.0 } else { 0.0 };
            for (dx, c, a) in [(-3.0, CYAN, 0.6), (3.0, MAGENTA, 0.8), (0.0, Color32::WHITE, 1.0)] {
                p.text(
                    pos2(model_center.x + gx + dx * (gx != 0.0) as u8 as f32, y),
                    Align2::CENTER_CENTER,
                    &texts.lost,
                    FontId::monospace(22.0),
                    alpha(c, if on { a } else { a * 0.4 }),
                );
            }
            p.text(
                pos2(model_center.x, band.bottom() + 6.0),
                Align2::CENTER_TOP,
                format!("{}  T+{age:05.1}s", texts.lost_detail),
                FontId::monospace(11.0),
                MAGENTA,
            );
        }
        Mode::Vanish => {
            // 爆発が引いたあとに静かに出る
            let a = ease((age - 3.4) / 0.4);
            if a > 0.0 {
                p.text(
                    anchor + vec2(0.0, cam.scale * 0.95),
                    Align2::CENTER_CENTER,
                    &texts.vanished,
                    FontId::monospace(18.0),
                    alpha(MAGENTA, a),
                );
            }
        }
        Mode::Standby => {
            if (tf * 2.0).fract() < 0.6 {
                p.text(
                    model_center + vec2(0.0, cam.scale * 1.0),
                    Align2::CENTER_CENTER,
                    &texts.standby,
                    FontId::monospace(16.0),
                    AMBER,
                );
            }
        }
        Mode::Transmitting => {
            if (tf * 4.0).fract() < 0.6 {
                p.text(
                    model_center + vec2(0.0, cam.scale * 1.0),
                    Align2::CENTER_CENTER,
                    &texts.transmitting,
                    FontId::monospace(16.0),
                    MAGENTA,
                );
            }
        }
        _ => {}
    }

    // 右下の計器
    let br = rect.right_bottom() + vec2(-12.0, -10.0);
    let deg = (yaw.to_degrees() % 360.0 + 360.0) % 360.0;
    p.text(br, Align2::RIGHT_BOTTOM, format!("YAW {deg:05.1}  PITCH {:04.1}", cam.pitch.to_degrees()), FontId::monospace(10.0), TEXT_DIM);
    if !solo && view.selected {
        crate::paint_brackets(&p, rect.shrink(5.0), alpha(color, 0.9), 10.0);
    }
    anchor
}

/// ブラックホールの時間割（Vanish に入ってからの秒）
const HOLE_OPEN: f32 = 0.45;
const HOLE_CLOSE: f32 = 2.05;

/// 点 q が中心 c へ渦を巻きながら落ちていく。返り値は (今の位置, 落ちた割合 0..1)。
/// 中心に近い点ほど早く落ち始め、落ちるほど速くなる。
/// swirl は回転の強さ（1.0 が標準。遠くにある文字は弱めないと枠の外へ回り込む）
fn infall(q: Pos2, c: Pos2, age: f32, reach: f32, swirl: f32) -> (Pos2, f32) {
    let d = q - c;
    let r0 = d.length().max(0.5);
    let th0 = d.y.atan2(d.x);
    let delay = 0.35 + (r0 / reach).min(1.5) * 0.45;
    let x = ((age - delay) / 1.0).clamp(0.0, 1.0);
    let s = x * x;
    // 落ち始める前も、少しずつ引っぱられる
    let pull = 0.06 * ease(age / HOLE_OPEN);
    let r = r0 * (1.0 - pull) * (1.0 - s);
    let th = th0 + swirl * (6.0 * s * s + 0.8 * s);
    (c + vec2(th.cos(), th.sin()) * r, s)
}

/// 黒い穴、光の輪、回る降着円盤。円盤は奥側を穴の前に、手前側を穴の後に描く。
fn black_hole(p: &Painter, c: Pos2, scale: f32, age: f32, tf: f32) {
    let rh_max = scale * 0.27;
    let rh = rh_max * ease(age / HOLE_OPEN) * (1.0 - ease((age - HOLE_CLOSE) / 0.25));
    let disk_a = ease(age / 0.4) * (1.0 - ease((age - HOLE_CLOSE + 0.15) / 0.35));
    let tilt = -0.22_f32;
    let (ts, tc) = tilt.sin_cos();
    let on_disk = |ang: f32, r: f32| -> Pos2 {
        let (s, co) = ang.sin_cos();
        let (x, y) = (co * r, s * r * 0.34);
        c + vec2(x * tc - y * ts, x * ts + y * tc)
    };
    // 円盤の粒: 内側ほど速く回り、時間とともに内へ落ちる
    let drift = (age / 2.1).clamp(0.0, 1.0).powi(2);
    let particle = |j: u32| {
        let r0 = rh_max * (1.25 + 2.8 * hash(j * 3));
        let r = (r0 * (1.0 - drift)).max(rh * 1.05 + 1.0);
        let w = 2.4 / (r / rh_max).max(0.6).powf(1.5);
        let ang = hash(j * 5) * TAU + age * w * 2.2;
        (r, ang)
    };
    let draw = |front: bool| {
        for j in 0..280u32 {
            let (r, ang) = particle(j);
            if (ang.sin() > 0.0) != front {
                continue;
            }
            let rr = r / rh_max;
            let col = if rr < 1.6 { Color32::WHITE } else if rr < 2.3 { AMBER } else if rr < 3.0 { MAGENTA } else { CYAN };
            let a = disk_a * (0.5 + 0.5 * hash(j * 7));
            let pts: Vec<Pos2> = (0..6).map(|k| on_disk(ang - k as f32 * 0.08, r)).collect();
            p.add(egui::Shape::line(pts.clone(), Stroke::new(5.0_f32, alpha(col, a * 0.15))));
            p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, alpha(col, a))));
        }
    };
    draw(false);
    // 重力レンズのにじみ
    p.circle_stroke(c, rh * 1.8, Stroke::new(12.0_f32, alpha(CYAN, 0.06 * disk_a)));
    p.circle_stroke(c, rh * 1.35, Stroke::new(6.0_f32, alpha(MAGENTA, 0.12 * disk_a)));
    // 事象の地平面
    if rh > 0.5 {
        p.circle_filled(c, rh, Color32::BLACK);
        let fl = 0.7 + 0.3 * hash((tf * 30.0) as u32);
        p.circle_stroke(c, rh * 1.06, Stroke::new(2.0_f32, alpha(Color32::WHITE, fl)));
        p.circle_stroke(c, rh * 1.16, Stroke::new(5.0_f32, alpha(AMBER, 0.35 * fl)));
    }
    draw(true);
}
