//! SF の HUD 風の見た目: 配色、背景のグリッド、角カッコ付きのパネル、レーダー。

use std::f32::consts::TAU;

use egui::{
    Color32, Context, CornerRadius, FontId, Frame, LayerId, Margin, Painter, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};

pub const BG: Color32 = Color32::from_rgb(4, 7, 12);
pub const PANEL: Color32 = Color32::from_rgb(8, 15, 26);
pub const FIELD_BG: Color32 = Color32::from_rgb(2, 5, 9);
pub const CYAN: Color32 = Color32::from_rgb(0, 229, 255);
pub const CYAN_DIM: Color32 = Color32::from_rgb(0, 96, 116);
pub const MAGENTA: Color32 = Color32::from_rgb(255, 46, 136);
pub const GREEN: Color32 = Color32::from_rgb(57, 255, 136);
pub const AMBER: Color32 = Color32::from_rgb(255, 176, 0);
pub const TEXT: Color32 = Color32::from_rgb(196, 238, 246);
pub const TEXT_DIM: Color32 = Color32::from_rgb(84, 128, 142);

pub fn alpha(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a)
}

/// egui 全体の見た目を HUD 風にする。文字はすべて等幅。
pub fn apply_theme(ctx: &Context) {
    ctx.style_mut(|style| {
        use egui::FontFamily::Monospace;
        style.text_styles = [
            (TextStyle::Heading, FontId::new(20.0, Monospace)),
            (TextStyle::Body, FontId::new(14.0, Monospace)),
            (TextStyle::Button, FontId::new(14.0, Monospace)),
            (TextStyle::Monospace, FontId::new(14.0, Monospace)),
            (TextStyle::Small, FontId::new(11.0, Monospace)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(12.0, 5.0);

        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = Color32::TRANSPARENT; // 背景のグリッドを見せる
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, CYAN);
        v.extreme_bg_color = FIELD_BG;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = alpha(CYAN, 0.35);
        v.selection.stroke = Stroke::new(1.0_f32, CYAN);
        v.text_cursor.stroke = Stroke::new(2.0_f32, CYAN);
        v.window_corner_radius = CornerRadius::same(2);

        let r = CornerRadius::same(2);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, CYAN_DIM);
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        for (state, fill, stroke) in [
            (&mut w.inactive, alpha(CYAN, 0.05), CYAN_DIM),
            (&mut w.hovered, alpha(CYAN, 0.14), CYAN),
            (&mut w.active, alpha(CYAN, 0.28), CYAN),
            (&mut w.open, alpha(CYAN, 0.14), CYAN),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0_f32, stroke);
            state.fg_stroke = Stroke::new(1.0_f32, TEXT);
            state.corner_radius = r;
            state.expansion = 0.0;
        }
    });
}

/// 画面の一番奥にグリッドと、上から下へ流れる走査線を描く。
pub fn paint_background(ctx: &Context, t: f64) {
    let painter = ctx.layer_painter(LayerId::background());
    let rect = ctx.content_rect();
    painter.rect_filled(rect, 0.0, BG);

    let step = 32.0;
    let grid = Stroke::new(1.0_f32, alpha(CYAN, 0.045));
    let mut x = rect.left();
    while x < rect.right() {
        painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], grid);
        x += step;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], grid);
        y += step;
    }

    // ゆっくり下りていく走査線
    let period = 6.0;
    let k = ((t % period) / period) as f32;
    let sy = rect.top() + k * rect.height();
    for i in 0..24 {
        let a = 0.06 * (1.0 - i as f32 / 24.0);
        let yy = sy - i as f32 * 2.0;
        painter.line_segment(
            [pos2(rect.left(), yy), pos2(rect.right(), yy)],
            Stroke::new(2.0_f32, alpha(CYAN, a)),
        );
    }
}

/// 四隅だけのカッコを描く。
pub fn paint_brackets(painter: &Painter, rect: Rect, color: Color32, len: f32) {
    let s = Stroke::new(2.0_f32, color);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    for (corner, dx, dy) in [
        (pos2(l, t), len, len),
        (pos2(r, t), -len, len),
        (pos2(l, b), len, -len),
        (pos2(r, b), -len, -len),
    ] {
        painter.line_segment([corner, corner + vec2(dx, 0.0)], s);
        painter.line_segment([corner, corner + vec2(0.0, dy)], s);
    }
}

/// 角カッコとタイトルの付いたパネル。
pub fn panel<R>(ui: &mut Ui, title: &str, accent: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new()
        .fill(Color32::from_rgba_unmultiplied(8, 15, 26, 200))
        .stroke(Stroke::new(1.0_f32, alpha(accent, 0.25)))
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 30,
            bottom: 14,
        });
    let inner = frame.show(ui, add);
    let rect = inner.response.rect;
    let painter = ui.painter();
    paint_brackets(painter, rect, accent, 16.0);
    // タイトル: 小さい四角 + 文字 + 右に伸びる線
    let p = rect.left_top() + vec2(16.0, 14.0);
    painter.rect_filled(Rect::from_center_size(p, vec2(6.0, 6.0)), 0.0, accent);
    let galley = painter.layout_no_wrap(title.to_owned(), FontId::monospace(12.0), accent);
    let text_pos = p + vec2(10.0, -galley.size().y / 2.0);
    let text_right = text_pos.x + galley.size().x;
    painter.galley(text_pos, galley, accent);
    painter.line_segment(
        [pos2(text_right + 10.0, p.y), pos2(rect.right() - 24.0, p.y)],
        Stroke::new(1.0_f32, alpha(accent, 0.35)),
    );
    inner.inner
}

/// 枠線付きのボタン。文字は [ LABEL ] の形。
pub fn button(ui: &mut Ui, label: &str, color: Color32, enabled: bool) -> Response {
    let text = RichText::new(format!("[ {label} ]")).color(if enabled { color } else { TEXT_DIM });
    let b = egui::Button::new(text)
        .fill(alpha(color, if enabled { 0.08 } else { 0.0 }))
        .stroke(Stroke::new(1.0_f32, if enabled { color } else { alpha(TEXT_DIM, 0.5) }));
    ui.add_enabled(enabled, b)
}

/// 押してほしいときのボタン。色が回り、光が脈打ち、波紋と矢印で呼び込み、ときどき震える。
pub fn hype_button(ui: &mut Ui, label: &str, t: f64) -> Response {
    let tf = t as f32;
    let size = vec2(190.0, 40.0);
    let (slot, response) = ui.allocate_exact_size(size, Sense::click());
    // 0.9 秒ごとに一瞬ガタガタ震える
    let shake = if (tf * 1.1).fract() < 0.12 {
        vec2((tf * 97.0).sin() * 3.0, (tf * 131.0).cos() * 2.0)
    } else {
        Vec2::ZERO
    };
    let rect = slot.translate(shake);
    let p = ui.painter().with_clip_rect(ui.ctx().content_rect());
    let hover = response.hovered();
    let press = response.is_pointer_button_down_on();

    // 色相をぐるぐる回す
    let hue = |off: f32| -> Color32 {
        egui::ecolor::Hsva::new((tf * 0.6 + off).fract(), 0.85, 1.0, 1.0).into()
    };
    let c = hue(0.0);
    let beat = 0.5 + 0.5 * (tf * 9.0).sin();
    let boost = if hover { 1.6 } else { 1.0 };

    // 何重にも重ねた外側の光
    for k in 1..=16 {
        let e = k as f32 * 2.2 * (0.7 + 0.7 * beat) * boost;
        p.rect_filled(rect.expand(e), 4.0 + e, alpha(c, 0.07 * (1.0 - k as f32 / 17.0) * boost));
    }
    // 拍ごとに一瞬、周りごと白く光る
    let strobe = ((tf * 2.0).fract() < 0.06) as u8 as f32;
    p.rect_filled(rect.expand(60.0), 30.0, alpha(Color32::WHITE, 0.10 * strobe));
    // 外へ広がる波紋
    for k in 0..4 {
        let ph = (tf * 1.6 + k as f32 / 4.0).fract();
        p.rect_stroke(
            rect.expand(4.0 + ph * 50.0),
            4.0 + ph * 14.0,
            Stroke::new(3.0 * (1.0 - ph), alpha(hue(k as f32 * 0.33), 1.0 - ph)),
            StrokeKind::Outside,
        );
    }
    // 本体
    let fill = if press { Color32::WHITE } else { alpha(c, 0.45 + 0.5 * beat * boost.min(1.3)) };
    p.rect_filled(rect, 4.0, fill);
    // 中を流れる斜めの光
    let sweep = rect.left() + (tf * 1.8).fract() * (rect.width() + 80.0) - 40.0;
    for (w, a) in [(22.0, 0.25), (8.0, 0.5)] {
        let pts = vec![
            pos2(sweep - w, rect.bottom()),
            pos2(sweep, rect.top()),
            pos2(sweep + w, rect.top()),
            pos2(sweep, rect.bottom()),
        ];
        p.with_clip_rect(rect).add(Shape::convex_polygon(pts, alpha(Color32::WHITE, a), Stroke::NONE));
    }
    // 枠の上を走る光の粒
    let perim = 2.0 * (rect.width() + rect.height());
    for k in 0..6 {
        let d = ((tf * 160.0 + k as f32 * perim / 6.0) % perim + perim) % perim;
        let q = if d < rect.width() {
            pos2(rect.left() + d, rect.top())
        } else if d < rect.width() + rect.height() {
            pos2(rect.right(), rect.top() + d - rect.width())
        } else if d < 2.0 * rect.width() + rect.height() {
            pos2(rect.right() - (d - rect.width() - rect.height()), rect.bottom())
        } else {
            pos2(rect.left(), rect.bottom() - (d - 2.0 * rect.width() - rect.height()))
        };
        p.circle_filled(q, 3.0, Color32::WHITE);
        p.circle_filled(q, 7.0, alpha(hue(0.5), 0.35));
    }
    p.rect_stroke(rect, 4.0, Stroke::new(2.0_f32, Color32::WHITE.lerp_to_gamma(c, 0.4)), StrokeKind::Inside);
    paint_brackets(&p, rect.expand(6.0 + 3.0 * beat), hue(0.25), 10.0);

    // 左右から寄ってくる矢印
    for k in 0..3 {
        let ph = (tf * 2.2 + k as f32 / 3.0).fract();
        let a = (1.0 - ph) * ph * 4.0;
        let dx = 18.0 + (1.0 - ph) * 34.0;
        let font = FontId::monospace(16.0);
        p.text(pos2(rect.left() - dx, rect.center().y), egui::Align2::RIGHT_CENTER, ">", font.clone(), alpha(hue(0.1 * k as f32), a));
        p.text(pos2(rect.right() + dx, rect.center().y), egui::Align2::LEFT_CENTER, "<", font, alpha(hue(0.1 * k as f32), a));
    }

    // 文字: 色ずれさせて重ねる
    let font = FontId::monospace(20.0);
    let text = format!("[ {label} ]");
    let ab = 1.5 + 2.5 * beat;
    p.text(rect.center() + vec2(-ab, 0.0), egui::Align2::CENTER_CENTER, &text, font.clone(), alpha(CYAN, 0.7));
    p.text(rect.center() + vec2(ab, 0.0), egui::Align2::CENTER_CENTER, &text, font.clone(), alpha(MAGENTA, 0.7));
    p.text(rect.center(), egui::Align2::CENTER_CENTER, &text, font, if press { BG } else { Color32::WHITE });

    // 下で点滅する呼び込み
    if (tf * 2.5).fract() < 0.6 {
        p.text(
            pos2(rect.center().x, rect.bottom() + 12.0),
            egui::Align2::CENTER_TOP,
            format!("!! PRESS TO {label} !!"),
            FontId::monospace(11.0),
            hue(0.5),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// レーダー上の点
pub struct Blip {
    pub angle: f32,
    pub dist: f32, // 0..1
    pub selected: bool,
    /// 応答が途絶えている
    pub lost: bool,
    /// 消滅アニメーションの進み具合（0..1）
    pub vanish: Option<f32>,
}

/// レーダー。scanning のときは速く回り、そうでないときはゆっくり回る。
pub fn radar(ui: &mut Ui, size: f32, t: f64, scanning: bool, blips: &[Blip]) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let r = size * 0.5 - 4.0;

    for k in 1..=4 {
        painter.circle_stroke(c, r * k as f32 / 4.0, Stroke::new(1.0_f32, alpha(CYAN, 0.22)));
    }
    painter.circle_stroke(c, r, Stroke::new(1.5_f32, alpha(CYAN, 0.6)));
    let cross = Stroke::new(1.0_f32, alpha(CYAN, 0.18));
    painter.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], cross);
    painter.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], cross);
    // 外周の目盛り
    for i in 0..72 {
        let a = i as f32 / 72.0 * TAU;
        let inner = if i % 6 == 0 { r - 8.0 } else { r - 4.0 };
        let d = vec2(a.cos(), a.sin());
        painter.line_segment([c + d * inner, c + d * r], Stroke::new(1.0_f32, alpha(CYAN, 0.35)));
    }

    // 掃引線と、その後ろに残る扇形の残像
    let speed = if scanning { 3.2 } else { 0.7 };
    let sweep = (t * speed) as f32 % TAU;
    let trail_len = 1.1;
    let steps = 28;
    for i in 0..steps {
        let a0 = sweep - trail_len * i as f32 / steps as f32;
        let a1 = sweep - trail_len * (i + 1) as f32 / steps as f32;
        let fade = (1.0 - i as f32 / steps as f32).powf(2.0) * if scanning { 0.35 } else { 0.18 };
        let pts = vec![c, c + vec2(a0.cos(), a0.sin()) * r, c + vec2(a1.cos(), a1.sin()) * r];
        painter.add(Shape::convex_polygon(pts, alpha(CYAN, fade), Stroke::NONE));
    }
    let tip = c + vec2(sweep.cos(), sweep.sin()) * r;
    painter.line_segment([c, tip], Stroke::new(2.0_f32, CYAN));

    if scanning {
        let tf = t as f32;
        // 中心から次々に広がる探信音の輪
        for k in 0..4 {
            let ph = (tf * 1.8 + k as f32 / 4.0).fract();
            painter.circle_stroke(c, r * ph, Stroke::new(2.5 * (1.0 - ph), alpha(AMBER, 1.0 - ph)));
        }
        // 逆回りの 2 本目の掃引線
        let back = -(t * 5.0) as f32 % TAU;
        painter.line_segment([c, c + vec2(back.cos(), back.sin()) * r], Stroke::new(1.5_f32, alpha(MAGENTA, 0.7)));
        // 外周の破線リングを回す
        for i in 0..24 {
            let a0 = i as f32 / 24.0 * TAU + tf * 1.5;
            let a1 = a0 + TAU / 48.0;
            let rr = r + 5.0;
            painter.line_segment(
                [c + vec2(a0.cos(), a0.sin()) * rr, c + vec2(a1.cos(), a1.sin()) * rr],
                Stroke::new(2.0_f32, alpha(AMBER, 0.8)),
            );
        }
        // 一瞬だけ映るノイズの点
        let frame = (t * 10.0) as u32;
        for j in 0..12u32 {
            let h = |n: u32| ((n.wrapping_mul(2654435761) ^ 0x9E37_79B9) >> 12 & 0xFFFF) as f32 / 65535.0;
            let a = h(j * 3 + frame * 101) * TAU;
            let d = h(j * 5 + frame * 37).sqrt() * r * 0.95;
            painter.circle_filled(c + vec2(a.cos(), a.sin()) * d, 1.5, alpha(AMBER, h(j + frame)));
        }
    }

    for b in blips {
        let p = c + vec2(b.angle.cos(), b.angle.sin()) * (r * (0.25 + 0.65 * b.dist));
        // 掃引線が通った直後ほど明るい
        let since = (sweep - b.angle).rem_euclid(TAU);
        let glow = (1.0 - since / TAU).powf(3.0);
        if let Some(k) = b.vanish {
            let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
            // 小さな黒い穴に、周りの粒が渦を巻いて吸い込まれる
            let hole = 6.0 * ease(k / 0.2) * (1.0 - ease((k - 0.8) / 0.2));
            for j in 0..18 {
                let h = ((j as u32).wrapping_mul(2654435761) >> 16) as f32 / 65535.0;
                let s = (k * 1.2 - h * 0.3).clamp(0.0, 1.0).powi(2);
                let r = (8.0 + 26.0 * h) * (1.0 - s);
                let a = j as f32 / 18.0 * TAU + 6.0 * s;
                let q = p + vec2(a.cos(), a.sin()) * r;
                painter.circle_filled(q, 1.6, alpha(if j % 2 == 0 { MAGENTA } else { CYAN }, 1.0 - s));
            }
            painter.circle_stroke(p, hole * 1.4, Stroke::new(1.5_f32, alpha(AMBER, 0.8)));
            painter.circle_filled(p, hole, Color32::BLACK);
            if k > 0.85 {
                let kk = (k - 0.85) / 0.15;
                painter.circle_stroke(p, 4.0 + 20.0 * kk, Stroke::new(2.0 * (1.0 - kk), alpha(MAGENTA, 1.0 - kk)));
            }
            continue;
        }
        if b.lost {
            // 途絶: 点滅する × 印
            let on = (t * 4.0).fract() < 0.5;
            let s = Stroke::new(2.0_f32, alpha(MAGENTA, if on { 1.0 } else { 0.25 }));
            painter.line_segment([p - vec2(5.0, 5.0), p + vec2(5.0, 5.0)], s);
            painter.line_segment([p - vec2(5.0, -5.0), p + vec2(5.0, -5.0)], s);
            if b.selected {
                paint_brackets(&painter, Rect::from_center_size(p, Vec2::splat(20.0)), alpha(MAGENTA, 0.5), 5.0);
            }
            continue;
        }
        let color = if b.selected { MAGENTA } else { GREEN };
        painter.circle_filled(p, 4.0, alpha(color, 0.5 + 0.5 * glow));
        painter.circle_stroke(p, 6.0 + 6.0 * (1.0 - glow), Stroke::new(1.0_f32, alpha(color, glow)));
        if b.selected {
            paint_brackets(&painter, Rect::from_center_size(p, Vec2::splat(20.0)), MAGENTA, 5.0);
        }
    }
    painter.circle_filled(c, 3.0, CYAN);
    response
}

/// スキャン中に画面全体へ重ねる演出: 探信音の波紋、走査帯、縁の脈動。
/// origin は波紋の中心（レーダーの中心）、age はスキャン開始からの秒数。
pub fn scan_overlay(ctx: &Context, origin: egui::Pos2, age: f32, t: f64) {
    let p = ctx.layer_painter(LayerId::new(egui::Order::Foreground, egui::Id::new("scan_fx")));
    let rect = ctx.content_rect();
    let tf = t as f32;
    let maxr = rect.width().hypot(rect.height());

    // 押した瞬間の白い衝撃波と、画面全体の閃光
    if age < 0.7 {
        let k = age / 0.7;
        p.circle_stroke(origin, k * maxr * 0.9, Stroke::new(8.0 * (1.0 - k), alpha(Color32::WHITE, 1.0 - k)));
        p.rect_filled(rect, 0.0, alpha(AMBER, 0.12 * (1.0 - k)));
    }
    // 画面いっぱいに広がる探信音の波紋
    for k in 0..3 {
        let ph = (age * 0.9 + k as f32 / 3.0).fract();
        let rr = ph * maxr;
        p.circle_stroke(origin, rr, Stroke::new(0.5 + 3.0 * (1.0 - ph), alpha(AMBER, 0.55 * (1.0 - ph))));
        p.circle_stroke(origin, (rr - 10.0).max(0.0), Stroke::new(1.0_f32, alpha(CYAN, 0.3 * (1.0 - ph))));
    }
    // 上から下へ走る走査帯（後ろに尾を引く）
    let y = rect.top() + (age * 0.8).fract() * rect.height();
    for i in 0..24 {
        let a = 0.16 * (1.0 - i as f32 / 24.0).powi(2);
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left(), y - (i + 1) as f32 * 3.0), vec2(rect.width(), 3.0)),
            0.0,
            alpha(AMBER, a),
        );
    }
    p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(2.0_f32, alpha(Color32::WHITE, 0.8)));
    // 画面の縁が脈打つ
    let beat = 0.5 + 0.5 * (tf * 7.0).sin();
    for i in 0..16 {
        p.rect_stroke(
            rect.shrink(i as f32 * 2.0),
            0.0,
            Stroke::new(2.0_f32, alpha(AMBER, 0.14 * beat * (1.0 - i as f32 / 16.0))),
            StrokeKind::Inside,
        );
    }
}

/// 小さな丸い状態ランプ（点滅可）
pub fn status_lamp(ui: &mut Ui, color: Color32, blink: bool, t: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let on = !blink || (t * 3.0).fract() < 0.6;
    let col = if on { color } else { alpha(color, 0.25) };
    ui.painter().circle_filled(rect.center(), 5.0, col);
    ui.painter()
        .circle_stroke(rect.center(), 7.0, Stroke::new(1.0_f32, alpha(color, 0.4)));
}

/// 文字の背後に薄い帯を敷いて強調する（警告などに使う）
pub fn banner(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(alpha(color, 0.10))
        .stroke(Stroke::new(1.0_f32, color))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(color).strong());
        });
}

/// 枠の外側に向かって薄く光らせる（選択中のカードなど）
pub fn glow_rect(painter: &Painter, rect: Rect, color: Color32) {
    for i in 1..=4 {
        let e = i as f32 * 2.0;
        painter.rect_stroke(
            rect.expand(e),
            CornerRadius::same(2),
            Stroke::new(1.0_f32, alpha(color, 0.18 / i as f32)),
            StrokeKind::Outside,
        );
    }
}
