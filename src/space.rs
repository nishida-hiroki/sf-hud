//! 奥行きのある 3D の演出: ブラックホールと爆発。
//!
//! どちらも粒の集まりを [`Projection`] で画面に写し、奥のものから順に描く。
//! カメラ（[`Projection`] の向き）を変えれば、どこからでも立体的に見える。
//! 時刻 t（秒）から決まるので、状態は持たない。
//!
//! ```no_run
//! # fn f(painter: &egui::Painter, rect: egui::Rect, t: f64) {
//! use sf_hud::space::{self, BlackHole, Projection};
//! let proj = Projection::new(rect.center(), rect.height() * 0.2, t as f32 * 0.2, 0.35);
//! space::black_hole(painter, &proj, &BlackHole::default(), t);
//! space::explosion(painter, &proj, [1.5, 0.0, 0.0], 1.0, (t % 3.0) as f32, 7);
//! # }
//! ```

use std::f32::consts::{PI, TAU};

use egui::{Color32, Painter, Pos2, Stroke, pos2, vec2};

use crate::{CYAN, MAGENTA, alpha};

/// 3 次元の点（x: 右、y: 上、z: 手前）
pub type V3 = [f32; 3];

/// 3D の点を画面へ写す（簡単な透視投影）
#[derive(Clone, Copy)]
pub struct Projection {
    yaw: f32,
    pitch: f32,
    center: Pos2,
    scale: f32,
}

impl Projection {
    /// center: 原点を写す画面の位置、scale: 1 の長さを何ピクセルにするか、
    /// yaw: 縦軸まわりの回転（ラジアン）、pitch: 見下ろす角度（ラジアン）
    pub fn new(center: Pos2, scale: f32, yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch, center, scale }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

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

    /// 点 p を画面の位置へ。2 つ目は奥行き（大きいほど手前）
    pub fn project(&self, p: V3) -> (Pos2, f32) {
        let r = self.rotate(p);
        let k = 4.2 / (4.2 - r[2]).max(0.3);
        (pos2(self.center.x + r[0] * k * self.scale, self.center.y - r[1] * k * self.scale), r[2])
    }

    /// 点 p にある長さ len が画面で何ピクセルになるか（遠いほど小さい）
    pub fn size_at(&self, p: V3, len: f32) -> f32 {
        let r = self.rotate(p);
        len * self.scale * 4.2 / (4.2 - r[2]).max(0.3)
    }
}

// ---- 小道具 ----------------------------------------------------------------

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

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// x 軸まわりに回す
fn rot_x(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}

/// z 軸まわりに回す
fn rot_z(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}

/// 球面上にほぼ均等に並べた i 番目の方向（n 個中）
fn sphere_dir(i: u32, n: u32) -> V3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
    let r = (1.0 - y * y).sqrt();
    let a = i as f32 * PI * (3.0 - 5.0_f32.sqrt());
    [r * a.cos(), y, r * a.sin()]
}

/// 奥行きつきの点。奥から順に描くために集める
struct Dot {
    pos: Pos2,
    z: f32,
    r: f32,
    color: Color32,
}

/// なめらかに減衰する光のにじみ（薄い丸を細かく重ねる。輪郭が出ないように）
fn glow(p: &Painter, pos: Pos2, r: f32, col: Color32, a: f32) {
    // 大きいほど枚数を増やして段が見えないようにする（合計の濃さは同じ）
    let n = (r / 5.0).clamp(12.0, 48.0) as u32;
    let each = a * 0.07 * 12.0 / n as f32;
    for k in 0..n {
        let u = k as f32 / n as f32;
        p.circle_filled(pos, r * (0.15 + 0.85 * (1.0 - u).powf(1.6)), alpha(col, each));
    }
}

/// 光のスパイク（光条）: 中心が明るく、幅方向と先端へ向けてなめらかに消えるくさび形。
/// 線で引くと安っぽいので、頂点ごとに色を変えた三角形で描く。
fn ray(p: &Painter, from: Pos2, angle: f32, len: f32, width: f32, col: Color32, a: f32) {
    if len < 1.0 || a <= 0.0 {
        return;
    }
    let dir = vec2(angle.cos(), angle.sin());
    let side = vec2(-dir.y, dir.x) * width;
    let clear = alpha(col, 0.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(from, alpha(col, a)); // 0: 根元（一番明るい）
    mesh.colored_vertex(from + side, clear); // 1
    mesh.colored_vertex(from - side, clear); // 2
    mesh.colored_vertex(from + dir * len * 0.3 + side * 0.35, clear); // 3
    mesh.colored_vertex(from + dir * len * 0.3 - side * 0.35, clear); // 4
    mesh.colored_vertex(from + dir * len * 0.3, alpha(col, a * 0.45)); // 5: 途中の芯
    mesh.colored_vertex(from + dir * len, clear); // 6: 先端
    for t in [[0, 1, 5], [0, 5, 2], [1, 3, 5], [2, 5, 4], [3, 6, 5], [5, 6, 4]] {
        mesh.add_triangle(t[0], t[1], t[2]);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// 光条を何本か放射状に並べる
fn starburst(p: &Painter, c: Pos2, n: u32, rot: f32, len: f32, width: f32, col: Color32, a: f32) {
    for i in 0..n {
        let ang = rot + i as f32 / n as f32 * TAU;
        ray(p, c, ang, len, width, col, a);
        ray(p, c, ang, len * 0.55, width * 0.4, Color32::WHITE, a);
    }
}

fn draw_sorted(p: &Painter, dots: &mut [Dot]) {
    dots.sort_by(|a, b| a.z.total_cmp(&b.z));
    for d in dots.iter() {
        p.circle_filled(d.pos, d.r, d.color);
    }
}

// ---- ブラックホール -----------------------------------------------------------

/// ブラックホールの形
#[derive(Clone, Copy)]
pub struct BlackHole {
    pub center: V3,
    /// 事象の地平面の半径
    pub radius: f32,
    /// 降着円盤の傾き（ラジアン。0 で水平）
    pub tilt: f32,
    /// 開き具合（0..1）。0 で消え、1 で全開。開く / 閉じるアニメーションは呼ぶ側で変える
    pub strength: f32,
    /// 粒の数の目安
    pub particles: u32,
}

impl Default for BlackHole {
    fn default() -> Self {
        Self { center: [0.0; 3], radius: 0.35, tilt: 0.12, strength: 1.0, particles: 3600 }
    }
}

/// 温度で決まる色（0 = 外側の冷たい赤紫、1 = 内側の白熱）
fn heat(k: f32) -> Color32 {
    let outer = Color32::from_rgb(170, 30, 110);
    let mid = Color32::from_rgb(255, 150, 40);
    let hot = Color32::from_rgb(255, 245, 225);
    if k < 0.5 { outer.lerp_to_gamma(mid, k * 2.0) } else { mid.lerp_to_gamma(hot, (k - 0.5) * 2.0) }
}

/// ブラックホールを描く。降着円盤は内側ほど速く回り、こちらへ向かってくる側ほど明るい。
/// 円盤の向こう側の光は重力で曲げられ、穴の上と下へ回り込んで見える。
pub fn black_hole(p: &Painter, proj: &Projection, bh: &BlackHole, t: f64) {
    let k = bh.strength.clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let tf = t as f32;
    let rr = bh.radius * (0.3 + 0.7 * ease(k));
    let (c, cz) = proj.project(bh.center);
    let rs = proj.size_at(bh.center, rr);
    let disk_in = rr * 1.6;
    let disk_out = rr * 4.6;
    // 円盤の面を決める回転（傾き + ゆっくりした歳差）
    let plane = |q: V3| -> V3 { add(bh.center, rot_z(rot_x(q, bh.tilt), 0.08 * (tf * 0.2).sin())) };

    // まわりの淡い光
    for j in 0..10 {
        let r = rs * (1.4 + j as f32 * 0.55);
        p.circle_filled(c, r, alpha(Color32::from_rgb(255, 120, 60), 0.012 * k));
    }

    let mut back = Vec::new();
    let mut front = Vec::new();
    let mut lensed = Vec::new();
    for i in 0..bh.particles {
        // 内側ほど多く、速く回る（ケプラー回転）
        let u = hash(i * 3).powf(1.8);
        let r = disk_in + (disk_out - disk_in) * u;
        let w = 0.9 * (disk_in / r).powf(1.5);
        let a = hash(i * 3 + 1) * TAU + tf * w * 2.2;
        let h = (hash(i * 3 + 2) - 0.5) * 0.06 * r;
        let q = plane([r * a.cos(), h, r * a.sin()]);
        let (pos, z) = proj.project(q);
        // 進む向きに少し動かして、手前に来るか（ドップラー効果で明るく）を見る
        let ahead = plane([r * (a + 0.02).cos(), h, r * (a + 0.02).sin()]);
        let toward = (proj.project(ahead).1 - z).signum();
        let beam = if toward > 0.0 { 1.0 } else { 0.45 };
        let temp = 1.0 - u;
        let col = heat(temp);
        let size = (proj.size_at(q, 0.005 + 0.01 * temp) * (0.8 + 0.4 * hash(i * 7))).min(3.0);
        let dot = Dot { pos, z, r: size.max(0.6), color: alpha(col, k * beam * (0.35 + 0.65 * temp)) };
        if z < cz {
            // 向こう側の光は、穴の上下に曲がって見える
            let d = pos - c;
            let span = proj.size_at(bh.center, disk_out).max(1.0);
            let s = (d.x / span).clamp(-1.0, 1.0);
            let ring = rs * (1.2 + 0.45 * u);
            let ang = PI * (0.5 + 0.5 * s);
            for (dir, amp) in [(-1.0_f32, 0.9_f32), (1.0, 0.35)] {
                let lp = c + vec2(-ang.cos() * ring, dir * ang.sin() * ring * (0.95 + 0.1 * hash(i)));
                lensed.push(Dot { pos: lp, z: cz, r: (size * 0.8).max(0.6), color: alpha(col, k * amp * (0.3 + 0.7 * temp)) });
            }
            back.push(dot);
        } else {
            front.push(dot);
        }
    }

    // 奥の円盤 → 曲がった光 → 穴 → 光子リング → 手前の円盤 の順に重ねる
    draw_sorted(p, &mut back);
    for d in &lensed {
        p.circle_filled(d.pos, d.r, d.color);
    }
    p.circle_filled(c, rs * 1.08, alpha(Color32::BLACK, k));
    p.circle_filled(c, rs, Color32::BLACK);
    let flick = 0.8 + 0.2 * (tf * 13.0).sin();
    p.circle_stroke(c, rs * 1.1, Stroke::new(1.6_f32, alpha(Color32::from_rgb(255, 235, 200), 0.85 * k * flick)));
    p.circle_stroke(c, rs * 1.18, Stroke::new(5.0_f32, alpha(Color32::from_rgb(255, 150, 60), 0.18 * k)));

    // 外から渦を巻いて落ちていく粒
    for i in 0..90u32 {
        let ph = (tf * (0.15 + 0.2 * hash(i * 11)) + hash(i * 13)).fract();
        let r = disk_out * 1.25 * (1.0 - ph) + rr * ph;
        let a = hash(i * 17) * TAU + ph * ph * 9.0;
        let q = plane([r * a.cos(), 0.0, r * a.sin()]);
        let (pos, z) = proj.project(q);
        if z < cz && (pos - c).length() < rs * 1.1 {
            continue; // 穴の向こうに隠れた
        }
        front.push(Dot { pos, z, r: 1.2, color: alpha(heat(ph), k * ph) });
    }
    draw_sorted(p, &mut front);
}

// ---- 爆発 -------------------------------------------------------------------

/// [`explosion`] が描き終わるまでの秒
pub const EXPLOSION_SECS: f32 = 2.8;

/// 立体の爆発を描く。age は爆発してからの秒（0..[`EXPLOSION_SECS`]）。
/// 中心の閃光、広がる粒の殻、傾いた 2 本の衝撃波リング、減速しながら飛ぶ破片。seed を変えると形が変わる。
pub fn explosion(p: &Painter, proj: &Projection, center: V3, size: f32, age: f32, seed: u32) {
    if !(0.0..EXPLOSION_SECS).contains(&age) {
        return;
    }
    let (c, _) = proj.project(center);
    let ice = Color32::from_rgb(210, 245, 255);
    let fade = 1.0 - ((age - 1.2) / (EXPLOSION_SECS - 1.2)).clamp(0.0, 1.0);
    let mut dots = Vec::new();

    // 粒の殻: 球面上の点が外へ広がる
    let shell_r = size * ease(age / 1.1);
    let n = 700;
    for i in 0..n {
        let d = sphere_dir(i, n);
        let wobble = 1.0 + 0.12 * (hash(i * 5 + seed) - 0.5);
        let q = add(center, mul(d, shell_r * wobble));
        let (pos, z) = proj.project(q);
        let col = ice.lerp_to_gamma(CYAN, ease(age / 0.6)).lerp_to_gamma(MAGENTA, ease((age - 0.8) / 1.2));
        dots.push(Dot { pos, z, r: proj.size_at(q, 0.012).clamp(0.7, 2.5), color: alpha(col, fade * (0.35 + 0.65 * hash(i + seed))) });
    }

    // 衝撃波リング 2 本（傾きは seed で決める）
    for (j, col) in [(0u32, CYAN), (1, MAGENTA)] {
        let tilt_x = (hash(seed * 7 + j) - 0.5) * 1.6;
        let tilt_z = (hash(seed * 13 + j) - 0.5) * 1.6 + j as f32 * 1.2;
        let rr = size * 1.7 * ease(age / (0.7 + 0.3 * j as f32));
        // 細い線に見えないよう、厚みのある帯にまばらに散らす
        let band = size * (0.08 + 0.35 * ease(age / 1.2));
        let m = 220;
        for i in 0..m {
            let a = hash(i * 3 + j * 1000 + seed) * TAU;
            let rad = rr + (hash(i * 5 + j * 1000 + seed) - 0.5) * band;
            let h = (hash(i * 7 + j * 1000 + seed) - 0.5) * band * 0.5;
            let q = add(center, rot_z(rot_x([rad * a.cos(), h, rad * a.sin()], tilt_x), tilt_z));
            let (pos, z) = proj.project(q);
            let twinkle = 0.5 + 0.5 * hash(i * 11 + (age * 24.0) as u32 * 7 + j);
            let a_ = fade * (1.0 - ease(age / 2.0)) * twinkle;
            dots.push(Dot { pos, z, r: proj.size_at(q, 0.016).clamp(0.7, 2.8), color: alpha(col.lerp_to_gamma(Color32::WHITE, 0.3), a_) });
        }
    }

    // 破片: 抵抗を受けて減速しながら飛び、後ろに小さな粒を残す
    let drag = 2.2;
    for i in 0..180u32 {
        let d = sphere_dir((hash(i * 9 + seed) * 997.0) as u32, 997);
        let speed = size * (1.2 + 2.6 * hash(i * 9 + 1 + seed));
        for k in 0..4 {
            let tt = (age - k as f32 * 0.035).max(0.0);
            let dist = speed * (1.0 - (-drag * tt).exp()) / drag;
            let q = add(center, mul(d, dist));
            let (pos, z) = proj.project(q);
            let heat_k = 1.0 - ease(age / 1.4);
            let col = Color32::from_rgb(255, 190, 90).lerp_to_gamma(Color32::WHITE, heat_k * 0.7);
            let twinkle = 0.45 + 0.55 * hash(i * 13 + (age * 30.0) as u32 * 17 + k);
            let a = fade * (1.0 - k as f32 / 4.0) * twinkle;
            dots.push(Dot { pos, z, r: (proj.size_at(q, 0.018) * (1.0 - k as f32 * 0.2)).clamp(0.6, 3.5), color: alpha(col, a) });
        }
    }

    draw_sorted(p, &mut dots);

    // 小さな誘爆: 破片のいくつかが途中で弾け、粒の殻を出す
    let mut flashes: Vec<(V3, f32, f32, Color32)> = Vec::new(); // (位置, 光ってからの秒, 大きさ, 色)
    for i in 0..7u32 {
        let d = sphere_dir((hash(i * 31 + seed) * 997.0) as u32, 997);
        let at = 0.25 + 0.9 * hash(i * 37 + seed);
        let speed = size * (1.6 + 1.6 * hash(i * 41 + seed));
        let dist = speed * (1.0 - (-drag * at).exp()) / drag;
        let pos3 = add(center, mul(d, dist));
        let b = age - at;
        if b < 0.0 || b > 1.0 {
            continue;
        }
        flashes.push((pos3, b, size * 0.5, Color32::from_rgb(255, 220, 160)));
        let mut mini = Vec::new();
        for k in 0..120 {
            let q = add(pos3, mul(sphere_dir(k, 120), size * 0.45 * ease(b / 0.5)));
            let (pos, z) = proj.project(q);
            mini.push(Dot { pos, z, r: proj.size_at(q, 0.01).clamp(0.6, 2.0), color: alpha(Color32::from_rgb(255, 200, 120), (1.0 - b) * 0.8) });
        }
        draw_sorted(p, &mut mini);
    }

    // ばらまく閃光: 爆発の中のあちこちで、別々のタイミングで咲いて消える
    for i in 0..120u32 {
        let start = 0.03 + 1.5 * hash(i * 43 + seed).powf(1.6);
        let b = age - start;
        let life = 0.18 + 0.25 * hash(i * 47 + seed);
        if !(0.0..life).contains(&b) {
            continue;
        }
        let d = sphere_dir((hash(i * 53 + seed) * 991.0) as u32, 991);
        let reach = size * (0.3 + 2.0 * hash(i * 59 + seed)) * ease(age / 1.0);
        let col = match i % 4 {
            0 => CYAN,
            1 => MAGENTA,
            _ => ice,
        };
        flashes.push((add(center, mul(d, reach)), b / life, size * (0.15 + 0.35 * hash(i * 61 + seed)), col));
    }
    // 閃光は柔らかい丸を重ねた光（線は使わない）。奥から描く
    flashes.sort_by(|a, b| proj.project(a.0).1.total_cmp(&proj.project(b.0).1));
    for (pos3, k, sz, col) in &flashes {
        let (pos, _) = proj.project(*pos3);
        // ぱっと咲いてすぐしぼむ
        let bloom = if *k < 0.15 { ease(*k / 0.15) } else { 1.0 - ease((*k - 0.15) / 0.85) };
        let r = proj.size_at(*pos3, *sz).min(45.0) * (0.5 + 0.5 * bloom);
        glow(p, pos, r * 1.6, *col, bloom);
        glow(p, pos, r * 0.5, Color32::WHITE, bloom);
        // 明るい瞬間だけ、小さな 4 本の光条
        if bloom > 0.4 {
            starburst(p, pos, 4, 0.4 + hash(seed) * 0.5, r * 14.0 * bloom, (r * 0.45).max(4.0), *col, (bloom - 0.4) * 1.2);
        }
        p.circle_filled(pos, (r * 0.08).clamp(1.2, 3.0), alpha(Color32::WHITE, bloom));
    }

    // 最初の一瞬: 描画範囲全体が白く光る
    let flash = 1.0 - ease(age / 0.3);
    if flash > 0.0 {
        p.rect_filled(p.clip_rect(), 0.0, alpha(ice, 0.75 * flash * flash));
    }
    // 光芒: 長さのばらばらな淡い光の筋が、ゆっくり回りながら薄れる
    let view = p.clip_rect();
    let big = view.width().max(view.height());
    let rays_k = (1.0 - ease((age - 0.05) / 1.4)) * ease(age / 0.06);
    if rays_k > 0.0 {
        for i in 0..30u32 {
            let ang = hash(i * 67 + seed) * TAU + age * 0.12 * (hash(i * 71 + seed) - 0.5);
            let len = big * (0.8 + 1.6 * hash(i * 73 + seed)) * (0.6 + 0.4 * ease(age / 0.3));
            let w = 30.0 + 90.0 * hash(i * 79 + seed);
            let col = if i % 3 == 0 { CYAN } else { ice };
            let flicker = 0.7 + 0.3 * hash(i * 83 + (age * 20.0) as u32);
            ray(p, c, ang, len, w, col, 0.22 * rays_k * flicker);
        }
    }
    // 光条: 長いスパイク。最初の一瞬に一番長く、ちらつきながら縮む。
    // 均等な星形に見えないよう、本数・向き・長さ・太さ・縮む速さを 1 本ずつばらつかせる
    let spike_k = (1.0 - ease((age - 0.05) / 1.0)) * ease(age / 0.04);
    if spike_k > 0.0 {
        let rot = hash(seed * 3) * TAU;
        let n = 5 + (hash(seed * 5) * 2.999) as u32; // 5〜7 本
        let lead = (hash(seed * 11) * (n as f32 - 0.001)) as u32; // 特に長い 1 本
        for i in 0..n {
            let h = |k: u32| hash(seed.wrapping_mul(31).wrapping_add(i * 97 + k));
            // 均等な位置から ±40% ずらす
            let ang = rot + (i as f32 + (h(1) - 0.5) * 0.8) / n as f32 * TAU;
            let reach = if i == lead { 1.0 } else { 0.35 + 0.5 * h(2) };
            // 1 本ずつ縮む速さとちらつきを変える
            let k = (1.0 - ease((age - 0.05) / (0.6 + 0.7 * h(3)))) * ease(age / 0.04);
            let flick = 0.75 + 0.25 * hash(((age * 40.0) as u32 * 13 + i * 7).wrapping_add(seed));
            let len = big * 2.6 * reach * k * flick;
            let w = (25.0 + 50.0 * h(4)) * (0.6 + 0.4 * k);
            ray(p, c, ang, len, w, ice, 0.9 * k);
            ray(p, c, ang, len * 0.55, w * 0.4, Color32::WHITE, 0.9 * k);
        }
        // 細めのシアンの筋。太い光条とは関係なくばらまく
        let m = 4 + (hash(seed * 17) * 3.999) as u32; // 4〜7 本
        for i in 0..m {
            let h = |k: u32| hash(seed.wrapping_mul(43).wrapping_add(i * 89 + k));
            let ang = rot + h(1) * TAU;
            let k = (1.0 - ease((age - 0.05) / (0.4 + 0.6 * h(2)))) * ease(age / 0.04);
            let len = big * (0.5 + 1.0 * h(3)) * k;
            ray(p, c, ang, len, 12.0 + 14.0 * h(4), CYAN, 0.6 * k);
        }
    }

    // 中心の大きなにじみと芯（しばらく残る）
    let core = proj.size_at(center, size * 0.5).min(140.0) * (0.4 + 0.6 * ease(age / 0.08)) * (1.0 - ease((age - 0.4) / 1.1));
    if core > 0.5 {
        let k = 0.5 + 0.5 * flash;
        glow(p, c, core * 5.0, CYAN, 0.8 * k);
        glow(p, c, core * 2.2, ice, 1.2 * k);
        glow(p, c, core * 0.9, Color32::WHITE, 1.6);
        p.circle_filled(c, core * 0.2, Color32::WHITE);
    }
}
