//! 画面全体に重ねる一度きりの演出: 発見、未発見、ブラックホールと爆発、送信、送信結果の判定。
//!
//! 呼ぶ側は (演出, 始めた時刻) を覚えておき、毎フレーム [`draw_all`] に経過秒を渡す。
//! 演出が終わる秒数は [`Kind::duration`]。

use std::f32::consts::TAU;

use egui::{Align2, Color32, Context, FontId, Id, LayerId, Order, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::{CYAN, GREEN, MAGENTA, alpha, paint_brackets};

const RED: Color32 = Color32::from_rgb(255, 40, 64);

#[derive(Clone, Copy)]
pub enum Kind {
    /// 見つかった（いくつ見つかったか）。origin から target へ光が走る
    Found(usize),
    /// Found と同じ帯と文言（`texts.found*`）を出すが、origin からの輪と光は出さない（ただの告知）
    Announce(usize),
    /// 見つからなかった
    NotFound,
    /// 対象がブラックホールに吸い込まれて爆発する（その位置）
    Boom(Pos2),
    /// 送信開始（押したボタンの位置から target へ打ち上がる）
    Launch(Pos2),
    /// 1 件送れた（その位置から target へ粒が飛ぶ）
    Packet(Pos2),
    /// 送った結果を確かめて、成功 / 失敗のスタンプを押す（範囲）
    Verified(Rect),
    Failed(Rect),
}

impl Kind {
    pub fn duration(self) -> f32 {
        match self {
            Kind::Found(_) | Kind::Announce(_) => 1.9,
            Kind::NotFound => 2.3,
            Kind::Boom(_) => 4.2,
            Kind::Launch(_) => 1.4,
            Kind::Packet(_) => 0.9,
            Kind::Verified(_) | Kind::Failed(_) => 1.8,
        }
    }
}

/// 演出に使う画面上の位置と文言
pub struct Anchors<'a> {
    /// 探索の起点（レーダーの中心など）
    pub origin: Pos2,
    /// 対象の位置（ホログラムの中心など）
    pub target: Pos2,
    pub texts: &'a Texts,
}

/// 演出の中に大きく出す文言
#[derive(Clone)]
pub struct Texts {
    /// 見つかった（Found）と、その下の数（1 つのとき / 複数のとき。`{n}` が数に置き換わる）
    pub found: String,
    pub found_one: String,
    pub found_many: String,
    /// 見つからなかった（NotFound）と、その下の小さな案内（空なら出さない）
    pub not_found: String,
    pub not_found_hint: String,
    /// 送信開始（Launch）
    pub launch: String,
    /// 送信結果の判定（Verified / Failed）
    pub verified: String,
    pub failed: String,
}

impl Default for Texts {
    fn default() -> Self {
        Self {
            found: "CONTACT ACQUIRED".into(),
            found_one: "1 TARGET".into(),
            found_many: "{n} TARGETS".into(),
            not_found: "NO CONTACT".into(),
            not_found_hint: String::new(),
            launch: ">>> UPLINK ESTABLISHED >>>".into(),
            verified: "VERIFIED".into(),
            failed: "FAILED".into(),
        }
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

fn painter(ctx: &Context) -> Painter {
    ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("fx")))
}

/// 色ずれさせて重ねた文字。spacing を広げると 1 文字ずつ離れる。
fn shout(p: &Painter, center: Pos2, text: &str, size: f32, spacing: f32, color: Color32, ab: f32, a: f32) {
    let font = FontId::monospace(size);
    let cw = size * 0.6 + spacing;
    let n = text.chars().count() as f32;
    let left = center.x - cw * n * 0.5 + cw * 0.5;
    for (dx, c, ca) in [(-ab, CYAN, 0.7), (ab, MAGENTA, 0.7), (0.0, color, 1.0)] {
        for (i, ch) in text.chars().enumerate() {
            p.text(
                pos2(left + i as f32 * cw + dx, center.y),
                Align2::CENTER_CENTER,
                ch,
                font.clone(),
                alpha(c, a * ca),
            );
        }
    }
}

/// 今出ている演出をまとめて描く。(演出, 経過秒) の並び。経過秒が負のものは、まだ始まっていないとみなして飛ばす。
/// 画面全体を暗くする演出は、いくつ重なっても一番濃い 1 回分だけかける（重ねると真っ黒になる）。
pub fn draw_all(ctx: &Context, list: &[(Kind, f32)], t: f64, at: &Anchors) {
    // 経過秒が負のもの（予約しただけで、まだ始まっていない演出）は描かない
    let list: Vec<(Kind, f32)> = list.iter().copied().filter(|(_, age)| *age >= 0.0).collect();
    let list = list.as_slice();
    let dim = list
        .iter()
        .filter(|(k, _)| matches!(k, Kind::Boom(_)))
        .map(|(_, age)| boom_strength(*age))
        .fold(0.0, f32::max);
    let screen = ctx.content_rect();
    if dim > 0.0 {
        painter(ctx).rect_filled(screen, 0.0, Color32::from_black_alpha((120.0 * dim) as u8));
    }
    // 爆発の閃光も同じく 1 回分だけ
    let (flash, glow) = list
        .iter()
        .filter(|(k, age)| matches!(k, Kind::Boom(_)) && *age >= BURST)
        .map(|(_, age)| burst_flash(*age - BURST))
        .fold((0.0_f32, 0.0_f32), |(a, b), (x, y)| (a.max(x), b.max(y)));
    if flash > 0.0 {
        painter(ctx).rect_filled(screen, 0.0, alpha(Color32::from_rgb(200, 240, 255), flash));
    }
    if glow > 0.0 {
        painter(ctx).rect_filled(screen, 0.0, alpha(CYAN, glow));
    }
    for (k, age) in list {
        draw(ctx, *k, *age, t, at);
    }
}

/// ブラックホールの開き具合（0..1）。開いて、閉じる。
fn boom_strength(age: f32) -> f32 {
    ease(age / 0.45) * (1.0 - ease((age - 2.05) / 0.3))
}

fn draw(ctx: &Context, kind: Kind, age: f32, t: f64, at: &Anchors) {
    match kind {
        Kind::Found(n) => found(ctx, age, t, at, n, true),
        Kind::Announce(n) => found(ctx, age, t, at, n, false),
        Kind::NotFound => not_found(ctx, age, t, at),
        Kind::Boom(c) => boom(ctx, age, t, c),
        Kind::Launch(from) => launch(ctx, age, t, at, from),
        Kind::Packet(from) => packet(ctx, age, t, at, from),
        Kind::Verified(area) => verdict(ctx, age, t, at, area, true),
        Kind::Failed(area) => verdict(ctx, age, t, at, area, false),
    }
}

/// from から to へ弧を描く点（u: 0..1）
fn arc(from: Pos2, to: Pos2, u: f32, lift: f32) -> Pos2 {
    let mid = from + (to - from) * 0.5 - vec2(0.0, lift);
    let a = from + (mid - from) * u;
    let b = mid + (to - mid) * u;
    a + (b - a) * u
}

fn launch(ctx: &Context, age: f32, t: f64, at: &Anchors, from: Pos2) {
    let p = painter(ctx);
    let screen = ctx.content_rect();
    let tf = t as f32;
    let out = 1.0 - ((age - 1.0) / 0.4).clamp(0.0, 1.0);

    // ボタンからの閃光と輪（点の輪）
    let k = (age / 0.6).clamp(0.0, 1.0);
    p.circle_filled(from, 40.0 * (1.0 - k), alpha(Color32::WHITE, 0.8 * (1.0 - k)));
    for j in 0..2 {
        let kk = ((age - j as f32 * 0.12) / 0.7).clamp(0.0, 1.0);
        if kk > 0.0 && kk < 1.0 {
            let r = 10.0 + 160.0 * ease(kk);
            for m in 0..72 {
                let a = m as f32 / 72.0 * TAU;
                p.circle_filled(from + vec2(a.cos(), a.sin()) * r, 1.8, alpha(if j == 0 { MAGENTA } else { Color32::WHITE }, 1.0 - kk));
            }
        }
    }
    // 画面の縁がマゼンタに脈打つ
    let beat = 0.5 + 0.5 * (tf * 10.0).sin();
    for i in 0..14 {
        p.rect_stroke(screen.shrink(i as f32 * 2.5), 0.0, Stroke::new(2.5_f32, alpha(MAGENTA, 0.16 * beat * out * (1.0 - i as f32 / 14.0))), StrokeKind::Inside);
    }
    // ボタンからホログラムへ、点の流れでリンクを張る
    let reach = ease(age / 0.35);
    for j in 0..40 {
        let u = ((tf * 1.6 + j as f32 / 40.0).fract()).min(reach);
        let q = arc(from, at.target, u, 120.0);
        p.circle_filled(q, 2.2, alpha(MAGENTA.lerp_to_gamma(Color32::WHITE, u), out));
        p.circle_filled(q, 6.0, alpha(MAGENTA, 0.15 * out));
    }
    // ホログラム側: 外から点の輪が縮んで吸い込まれる
    for j in 0..3 {
        let kk = ((age - 0.3 - j as f32 * 0.15) / 0.6).clamp(0.0, 1.0);
        if kk > 0.0 && kk < 1.0 {
            let r = 150.0 * (1.0 - ease(kk));
            for m in 0..60 {
                let a = m as f32 / 60.0 * TAU + kk;
                p.circle_filled(at.target + vec2(a.cos(), a.sin() * 0.5) * r, 1.6, alpha(MAGENTA, kk));
            }
        }
    }
    // 送信開始の帯
    let cy = screen.center().y - 40.0;
    let slide = ease((age - 0.1) / 0.3);
    let band = Rect::from_center_size(pos2(screen.center().x, cy), vec2(screen.width() * slide, 54.0 * out));
    p.rect_filled(band, 0.0, alpha(Color32::from_rgb(30, 0, 20), 0.8));
    p.rect_filled(Rect::from_min_size(band.left_top(), vec2(band.width(), 2.0)), 0.0, alpha(MAGENTA, out));
    p.rect_filled(Rect::from_min_size(band.left_bottom() - vec2(0.0, 2.0), vec2(band.width(), 2.0)), 0.0, alpha(MAGENTA, out));
    if age > 0.2 {
        let spacing = 2.0 + 30.0 * (1.0 - ease((age - 0.2) / 0.3));
        shout(&p, pos2(screen.center().x, cy), &at.texts.launch, 26.0, spacing, Color32::WHITE, 2.0 + 2.0 * beat, out);
    }
}

fn packet(ctx: &Context, age: f32, _t: f64, at: &Anchors, from: Pos2) {
    if age < 0.0 {
        return;
    }
    let p = painter(ctx);
    // 行が一瞬光る
    let k = (age / 0.4).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_center_size(from, vec2(210.0, 28.0)), 2.0, alpha(Color32::WHITE, 0.5 * (1.0 - k)));
    // データの粒の塊が弧を描いて飛ぶ（後ろに点の尾）
    let u = ease(age / 0.6);
    if u < 1.0 {
        for j in 0..10 {
            let uj = (u - j as f32 * 0.03).max(0.0);
            let q = arc(from, at.target, uj, 90.0);
            let s = 3.5 * (1.0 - j as f32 / 10.0);
            p.rect_filled(Rect::from_center_size(q, vec2(s, s)), 0.0, alpha(if j == 0 { Color32::WHITE } else { MAGENTA }, 1.0 - j as f32 / 10.0));
        }
    }
    // 届いたところで点が弾ける
    let kk = ((age - 0.6) / 0.3).clamp(0.0, 1.0);
    if kk > 0.0 && kk < 1.0 {
        for m in 0..24 {
            let a = m as f32 / 24.0 * TAU;
            p.circle_filled(at.target + vec2(a.cos(), a.sin()) * (8.0 + 50.0 * ease(kk)), 1.8, alpha(MAGENTA.lerp_to_gamma(Color32::WHITE, 0.5), 1.0 - kk));
        }
    }
}

fn verdict(ctx: &Context, age: f32, t: f64, at: &Anchors, area: Rect, ok: bool) {
    let p = painter(ctx);
    let tf = t as f32;
    let col = if ok { GREEN } else { RED };
    let out = 1.0 - ((age - 1.4) / 0.4).clamp(0.0, 1.0);

    // 範囲を上から下へ走査が抜ける（ぼかした帯）
    let y = area.top() + area.height() * ease(age / 0.7);
    if age < 0.8 {
        for (h, a) in [(40.0, 0.08), (16.0, 0.18), (6.0, 0.4)] {
            p.rect_filled(Rect::from_center_size(pos2(area.center().x, y), vec2(area.width(), h)), h * 0.5, alpha(col, a));
        }
    }
    // パネル全体がうっすら光る
    p.rect_filled(area, 4.0, alpha(col, 0.10 * out));
    // ホログラムから点の輪が広がる
    for j in 0..3 {
        let kk = ((age - j as f32 * 0.15) / 1.0).clamp(0.0, 1.0);
        if kk > 0.0 && kk < 1.0 {
            let r = 20.0 + 260.0 * ease(kk);
            for m in 0..90 {
                let a = m as f32 / 90.0 * TAU;
                p.circle_filled(at.target + vec2(a.cos(), a.sin() * 0.45) * r, 1.8, alpha(col.lerp_to_gamma(Color32::WHITE, 0.3), 1.0 - kk));
            }
        }
    }
    // スタンプ: 大きく出て、叩きつけられて止まる
    let slam = ease((age - 0.25) / 0.2);
    if age > 0.25 {
        let scale = 1.0 + 1.5 * (1.0 - slam);
        let c = area.center();
        let size = vec2(380.0, 70.0) * scale;
        let box_ = Rect::from_center_size(c, size);
        let a = slam * out;
        p.rect_filled(box_, 6.0, alpha(Color32::from_black_alpha(200), a));
        p.rect_stroke(box_, 6.0, Stroke::new(3.0_f32, alpha(col, a)), StrokeKind::Inside);
        p.rect_stroke(box_.shrink(6.0), 4.0, Stroke::new(1.0_f32, alpha(col, 0.6 * a)), StrokeKind::Inside);
        let text = if ok { at.texts.verified.as_str() } else { at.texts.failed.as_str() };
        shout(&p, c, text, 30.0 * scale, 4.0 * scale, Color32::WHITE, 2.0 + 2.0 * (tf * 12.0).sin().abs(), a);
        // 叩きつけた瞬間の粉
        let kk = ((age - 0.45) / 0.5).clamp(0.0, 1.0);
        if kk > 0.0 && kk < 1.0 {
            for m in 0..40u32 {
                let ang = hash(m * 3) * TAU;
                let d = 200.0 + 60.0 * hash(m * 5);
                let q = c + vec2(ang.cos() * d, ang.sin() * d * 0.35) * ease(kk);
                p.circle_filled(q, 1.6, alpha(col, 1.0 - kk));
            }
        }
    }
}

/// beam: origin から輪と光を出すか（false なら帯と文言だけの告知）
fn found(ctx: &Context, age: f32, t: f64, at: &Anchors, n: usize, beam: bool) {
    let p = painter(ctx);
    let screen = ctx.content_rect();
    let tf = t as f32;
    let maxr = screen.width().hypot(screen.height());
    let out = 1.0 - ((age - 1.5) / 0.4).clamp(0.0, 1.0);

    // 緑の閃光
    p.rect_filled(screen, 0.0, alpha(GREEN, 0.22 * (1.0 - age / 0.35).max(0.0)));
    if beam {
        // レーダーから広がる輪
        for k in 0..3 {
            let kk = ((age - k as f32 * 0.12) / 0.9).clamp(0.0, 1.0);
            if kk > 0.0 && kk < 1.0 {
                p.circle_stroke(at.origin, ease(kk) * maxr * 0.7, Stroke::new(5.0 * (1.0 - kk), alpha(if k == 1 { CYAN } else { GREEN }, 1.0 - kk)));
            }
        }
        // レーダーからホログラムへ伸びるレーザーと、流れる光の粒
        let grow = ease(age / 0.3);
        let end = at.origin + (at.target - at.origin) * grow;
        for (w, a) in [(14.0_f32, 0.12_f32), (6.0, 0.3), (2.0, 1.0)] {
            p.line_segment([at.origin, end], Stroke::new(w, alpha(if w > 3.0 { GREEN } else { Color32::WHITE }, a * out)));
        }
        for k in 0..14 {
            let ph = (tf * 1.8 + k as f32 / 14.0).fract();
            if ph <= grow {
                let q = at.origin + (at.target - at.origin) * ph;
                p.circle_filled(q, 3.0, alpha(Color32::WHITE, out));
                p.circle_filled(q, 7.0, alpha(GREEN, 0.3 * out));
            }
        }
    }
    // レーザーが届いた先の着弾（告知のときは帯の中心で、すぐに弾ける）
    let hit = if beam { 0.3 } else { 0.1 };
    if age > hit {
        let k = ((age - hit) / 0.6).clamp(0.0, 1.0);
        p.circle_filled(at.target, 40.0 * (1.0 - k), alpha(Color32::WHITE, 0.5 * (1.0 - k)));
        for j in 0..2 {
            let kk = (k * 1.2 - j as f32 * 0.2).clamp(0.0, 1.0);
            p.circle_stroke(at.target, 20.0 + 220.0 * ease(kk), Stroke::new(4.0 * (1.0 - kk), alpha(GREEN, 1.0 - kk)));
        }
    }
    // 中央の帯: 左右から滑り込み、最後は抜けていく
    let cy = screen.center().y - 40.0;
    let slide = ease((age - 0.15) / 0.35);
    let leave = ease((age - 1.45) / 0.4);
    let half = screen.width() * 0.5;
    let band_h = 70.0;
    let l = Rect::from_min_max(pos2(screen.left() - half * (1.0 - slide) + half * 2.0 * leave, cy - band_h / 2.0), pos2(screen.center().x - half * (1.0 - slide) + half * 2.0 * leave, cy + band_h / 2.0));
    let r = Rect::from_min_max(pos2(screen.center().x + half * (1.0 - slide) - half * 2.0 * leave, cy - band_h / 2.0), pos2(screen.right() + half * (1.0 - slide) - half * 2.0 * leave, cy + band_h / 2.0));
    for b in [l, r] {
        p.rect_filled(b, 0.0, alpha(Color32::from_rgb(0, 30, 20), 0.85));
        p.line_segment([b.left_top(), b.right_top()], Stroke::new(2.0_f32, GREEN));
        p.line_segment([b.left_bottom(), b.right_bottom()], Stroke::new(2.0_f32, GREEN));
    }
    if age > 0.35 && leave < 0.5 {
        let spacing = 2.0 + 40.0 * (1.0 - ease((age - 0.35) / 0.35));
        let a = (1.0 - leave * 2.0) * ((age - 0.35) / 0.1).min(1.0);
        shout(&p, pos2(screen.center().x, cy - 8.0), &at.texts.found, 34.0, spacing, Color32::WHITE, 2.0 + 3.0 * (tf * 20.0).sin().abs(), a);
        let sub = if n == 1 { at.texts.found_one.clone() } else { at.texts.found_many.replace("{n}", &n.to_string()) };
        p.text(pos2(screen.center().x, cy + 22.0), Align2::CENTER_CENTER, sub, FontId::monospace(13.0), alpha(GREEN, a));
    }
    // 画面の四隅に枠が閉じてくる
    let k = ease(age / 0.4);
    let inset = 60.0 * (1.0 - k) + 8.0;
    paint_brackets(&p, screen.shrink(inset), alpha(GREEN, out), 40.0);
}

fn not_found(ctx: &Context, age: f32, t: f64, at: &Anchors) {
    let p = painter(ctx);
    let screen = ctx.content_rect();
    let tf = t as f32;
    let out = 1.0 - ((age - 1.8) / 0.5).clamp(0.0, 1.0);
    let frame = (t * 24.0) as u32;

    // 赤い警報を 3 回点滅
    let blink = if age < 1.0 && (age * 3.0).fract() < 0.5 { 1.0 } else { 0.0 };
    p.rect_filled(screen, 0.0, alpha(RED, 0.20 * blink));
    // 縁の赤い脈動
    for i in 0..18 {
        p.rect_stroke(screen.shrink(i as f32 * 2.5), 0.0, Stroke::new(2.5_f32, alpha(RED, 0.2 * out * (1.0 - i as f32 / 18.0))), StrokeKind::Inside);
    }
    // 画面を横切るグリッチの帯（時間とともに減る）
    let glitch = (1.0 - age / 1.4).max(0.0);
    for j in 0..18u32 {
        if hash(j * 7 + frame) > glitch {
            continue;
        }
        let y = screen.top() + hash(j * 13 + frame * 3) * screen.height();
        let h = 2.0 + hash(j * 17 + frame) * 14.0;
        let x0 = screen.left() + hash(j * 19 + frame) * screen.width() * 0.5;
        let w = screen.width() * (0.2 + 0.8 * hash(j * 23 + frame));
        let c = if hash(j * 29 + frame) > 0.5 { RED } else { CYAN };
        p.rect_filled(Rect::from_min_size(pos2(x0, y), vec2(w, h)), 0.0, alpha(c, 0.35));
    }
    // 上下を流れる危険表示の縞模様
    for top in [true, false] {
        let band = if top {
            Rect::from_min_size(screen.left_top() + vec2(0.0, 52.0), vec2(screen.width(), 22.0))
        } else {
            Rect::from_min_size(screen.left_bottom() - vec2(0.0, 22.0), vec2(screen.width(), 22.0))
        };
        let pb = p.with_clip_rect(band);
        pb.rect_filled(band, 0.0, alpha(Color32::BLACK, 0.7 * out));
        let dir = if top { 1.0 } else { -1.0 };
        let off = (tf * 80.0 * dir).rem_euclid(28.0);
        let mut x = band.left() - 28.0 + off;
        while x < band.right() + 28.0 {
            pb.add(Shape::convex_polygon(
                vec![pos2(x, band.bottom()), pos2(x + 14.0, band.top()), pos2(x + 28.0, band.top()), pos2(x + 14.0, band.bottom())],
                alpha(RED, 0.8 * out),
                Stroke::NONE,
            ));
            x += 28.0;
        }
    }
    // レーダーに赤い砂嵐
    for j in 0..60u32 {
        let a = hash(j * 3 + frame * 11) * TAU;
        let d = hash(j * 5 + frame * 7).sqrt() * 120.0;
        p.circle_filled(at.origin + vec2(a.cos(), a.sin()) * d, 1.6, alpha(RED, hash(j + frame) * glitch));
    }
    // 震える巨大な NO CONTACT
    let shake = 14.0 * (1.0 - ease(age / 0.8));
    let jitter = vec2((tf * 83.0).sin() * shake, (tf * 61.0).cos() * shake * 0.5);
    let c = screen.center() + vec2(0.0, -40.0) + jitter;
    let pop = 1.0 + 0.6 * (1.0 - ease(age / 0.25));
    let band = Rect::from_center_size(c, vec2(screen.width(), 92.0 * out));
    p.rect_filled(band, 0.0, alpha(Color32::from_rgb(30, 0, 6), 0.85));
    p.line_segment([band.left_top(), band.right_top()], Stroke::new(2.0_f32, alpha(RED, out)));
    p.line_segment([band.left_bottom(), band.right_bottom()], Stroke::new(2.0_f32, alpha(RED, out)));
    shout(&p, c - vec2(0.0, 10.0), &at.texts.not_found, 46.0 * pop, 6.0, Color32::WHITE, 3.0 + 6.0 * glitch, out);
    if !at.texts.not_found_hint.is_empty() && (tf * 4.0).fract() < 0.7 {
        p.text(c + vec2(0.0, 28.0), Align2::CENTER_CENTER, &at.texts.not_found_hint, FontId::monospace(13.0), alpha(RED, out));
    }
}

fn boom(ctx: &Context, age: f32, t: f64, c: Pos2) {
    // 画面の光ごと穴へ吸い込まれていく。閃光で画面を隠すことはしない。
    let p = painter(ctx);
    let screen = ctx.content_rect();
    let tf = t as f32;
    // 画面全体を暗くするのは draw_all で 1 回だけ
    let k = boom_strength(age);
    // 穴の周りほど暗い
    for j in 0..8 {
        let r = 60.0 + j as f32 * 40.0;
        p.circle_filled(c, r * k, Color32::from_black_alpha((22.0 * k) as u8));
    }
    // 穴が閉じきる直前: 白い点が 1 つだけ残り、脈打つ
    if (2.15..BURST).contains(&age) {
        let q = (age - 2.15) / (BURST - 2.15);
        p.circle_filled(c, 2.0 + 4.0 * q, Color32::WHITE);
        p.circle_filled(c, 10.0 + 14.0 * q * (0.6 + 0.4 * (tf * 40.0).sin()), alpha(Color32::WHITE, 0.25));
    }
    if age >= BURST {
        burst(&p, screen, c, age - BURST, tf);
    }
}

/// 穴が閉じてから爆発するまでの秒
const BURST: f32 = 2.4;

/// 爆発の閃光の濃さ: (青白い閃光, 水色の残り)
fn burst_flash(b: f32) -> (f32, f32) {
    (0.9 * (1.0 - b / 0.25).max(0.0), 0.12 * (1.0 - b / 1.1).clamp(0.0, 1.0))
}

/// 閉じたブラックホールが弾ける（SF 風）: 青白い閃光、平らな衝撃波リング、点でできたエネルギードーム、
/// 砕けて飛ぶ六角形のシールド片、ちらつくボクセルとデータ文字、横に伸びる青い光
fn burst(p: &Painter, screen: Rect, c: Pos2, b: f32, tf: f32) {
    let maxr = screen.width().hypot(screen.height());
    let ice = Color32::from_rgb(200, 240, 255);

    // 画面全体の青白い閃光と水色の残りは draw_all で 1 回だけ

    // 横に伸びるぼんやりした青い光（アナモルフィックフレア）
    let flare = (1.0 - b / 1.0).clamp(0.0, 1.0) * ease(b / 0.08);
    for (h, a) in [(90.0, 0.04), (48.0, 0.08), (24.0, 0.14)] {
        p.rect_filled(
            Rect::from_center_size(pos2(c.x, c.y), vec2(screen.width() * 1.2 * ease(b / 0.25), h)),
            h * 0.5,
            alpha(if h > 20.0 { CYAN } else { ice }, a * flare),
        );
    }

    // 芯: 水色とマゼンタに色ずれして脈打つ
    let core_r = 70.0 * ease(b / 0.15) * (1.0 - ((b - 0.3) / 0.9).clamp(0.0, 1.0));
    if core_r > 0.5 {
        let wob = 1.0 + 0.12 * (tf * 30.0).sin();
        for (dx, col, a) in [(-7.0, CYAN, 0.5), (7.0, MAGENTA, 0.5), (0.0, Color32::WHITE, 0.95)] {
            p.circle_filled(c + vec2(dx, 0.0), core_r * wob, alpha(col, a));
        }
        p.circle_filled(c, core_r * 2.2, alpha(CYAN, 0.12));
    }

    // 点で描く楕円の輪（tilt: 傾き、flat: 平たさ）
    let ring = |r: f32, tilt: f32, flat: f32, n: u32, seed: u32, col: Color32, a: f32| {
        if a <= 0.01 || r < 1.0 {
            return;
        }
        let (ts, tc) = tilt.sin_cos();
        for i in 0..n {
            let id = seed * 10000 + i;
            let ang = i as f32 / n as f32 * TAU + hash(id) * 0.02;
            // 外の縁ほど密で明るい
            let depth = hash(id * 3).powf(3.0);
            let rr = r * (1.0 - 0.18 * depth);
            let (x, y) = (ang.cos() * rr, ang.sin() * rr * flat);
            let q = c + vec2(x * tc - y * ts, x * ts + y * tc);
            let edge = 1.0 - depth;
            let sz = 0.8 + 1.4 * edge;
            p.circle_filled(q, sz, alpha(col.lerp_to_gamma(Color32::WHITE, edge * 0.6), a * (0.25 + 0.75 * edge)));
        }
    };
    // 平らな衝撃波リング: 一気に画面の外まで
    let k1 = (b / 1.3).clamp(0.0, 1.0);
    ring(maxr * 0.75 * ease(k1), -0.06, 0.16, 900, 1, CYAN, 1.0 - k1);
    // 傾いたマゼンタの輪: 少し遅れて、ゆっくり
    let k2 = ((b - 0.08) / 1.7).clamp(0.0, 1.0);
    ring(maxr * 0.42 * ease(k2), 0.55, 0.32, 500, 2, MAGENTA, (1.0 - k2) * (k2 > 0.0) as u8 as f32);

    // 点でできたエネルギードーム（緯線・経線）
    let kd = (b / 1.1).clamp(0.0, 1.0);
    if kd < 1.0 {
        let rd = 230.0 * ease(b / 0.6);
        let spin = b * 0.8;
        for la in 1..12 {
            let phi = la as f32 / 12.0 * std::f32::consts::PI;
            for lo in 0..36 {
                let th = lo as f32 / 36.0 * TAU + spin;
                let (x, y, z) = (phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin());
                // 少し上から見下ろす
                let (yy, zz) = (y * 0.95 - z * 0.3, y * 0.3 + z * 0.95);
                let front = 0.35 + 0.65 * (zz * 0.5 + 0.5);
                let q = c + vec2(x, -yy) * rd;
                p.circle_filled(q, 1.3, alpha(ice, (1.0 - kd) * front * 0.8));
            }
        }
    }

    // 六角形のシールド片: 中心のまわりのタイルが外へ回転しながら飛んで消える
    let hx = 16.0;
    let mut idx = 0u32;
    for qx in -3i32..=3 {
        for qy in -3i32..=3 {
            let qz = -qx - qy;
            if qz.abs() > 3 {
                continue;
            }
            idx += 1;
            let base = vec2(hx * 1.5 * qx as f32, hx * 3f32.sqrt() * (qy as f32 + qx as f32 * 0.5));
            let dist = base.length().max(1.0);
            let start = 0.03 + dist / 900.0;
            let t = b - start;
            if t <= 0.0 {
                continue;
            }
            let k = (t / 1.0).clamp(0.0, 1.0);
            if k >= 1.0 {
                continue;
            }
            let dir = base / dist;
            let v = 260.0 + 260.0 * hash(idx * 7);
            let travel = v * (1.0 - (-2.5 * t).exp()) / 2.5;
            let center = c + base + dir * travel;
            let rot = t * (hash(idx * 11) - 0.5) * 8.0;
            let size = hx * 0.92 * (1.0 - 0.6 * k);
            let pts: Vec<Pos2> = (0..6)
                .map(|m| {
                    let a = m as f32 / 6.0 * TAU + rot;
                    center + vec2(a.cos(), a.sin()) * size
                })
                .collect();
            let a = (1.0 - k).powf(1.3);
            let flick = if k > 0.5 { hash(idx + (tf * 24.0) as u32) } else { 1.0 };
            p.add(Shape::convex_polygon(pts, alpha(CYAN, 0.22 * a * flick), Stroke::new(1.2_f32, alpha(ice, 0.9 * a * flick))));
        }
    }

    // ボクセル（小さな四角）が散ってちらつく
    for j in 0..260u32 {
        let ang = hash(j * 3) * TAU;
        let v = 200.0 + 800.0 * hash(j * 5);
        let life = 0.7 + 0.9 * hash(j * 7);
        if b > life {
            continue;
        }
        let dist = v * (1.0 - (-2.4 * b).exp()) / 2.4;
        let q = c + vec2(ang.cos(), ang.sin() * 0.75) * dist;
        let k = b / life;
        let sz = (3.2 * (1.0 - k)).max(0.8);
        let col = match j % 4 {
            0 => MAGENTA,
            1 => Color32::WHITE,
            _ => CYAN,
        };
        let flick = if k > 0.4 { (hash(j + (tf * 20.0) as u32) > 0.3) as u8 as f32 } else { 1.0 };
        p.rect_filled(Rect::from_center_size(q, vec2(sz, sz)), 0.0, alpha(col, (1.0 - k) * flick));
    }

    // データ文字が流れ出て消える
    const GLYPHS: [&str; 6] = ["0", "1", "#", "/", "<", ">"];
    for j in 0..36u32 {
        let start = 0.1 + 0.4 * hash(j * 13);
        let t = b - start;
        if !(0.0..1.4).contains(&t) {
            continue;
        }
        let ang = hash(j * 17) * TAU;
        let q = c + vec2(ang.cos(), ang.sin() * 0.8) * (60.0 + 160.0 * ease(t / 1.4));
        let g = GLYPHS[(hash(j * 19 + (tf * 10.0) as u32) * 6.0) as usize % 6];
        p.text(q, Align2::CENTER_CENTER, g, FontId::monospace(11.0), alpha(CYAN, 1.0 - t / 1.4));
    }
}
