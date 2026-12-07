//! Vector icons & brand marks for `ChatComposer` matching `chat-composer.tsx`.

use std::f32::consts::PI;

use gpui_kit::{
    AnyElement, BorderStyle, Bounds, Corners, Edges, Hsla, IntoElement as _, ParentElement as _,
    PathBuilder, Pixels, Point, Styled as _, Window, canvas, div, linear_color_stop,
    linear_gradient, point, px, quad, size,
};

use crate::paint::{hex, rgba};

/// Built-in model icons for [`crate::chat_composer::ChatModel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelLogo {
    Auto,
    Claude,
    ChatGpt,
}

/// Built-in connected app logos for [`crate::chat_composer::ChatApp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppLogo {
    Gmail,
    Slack,
    ClickUp,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ComposerIcon {
    Plus,
    Hand { angle_deg: f32 },
    ShieldAlert,
    Mic,
    Chevron { flipped: bool },
    SendUp,
    FolderColor,
    FolderOutline,
    Check,
    Close,
    Model(ModelLogo),
    App(AppLogo),
}

pub(crate) fn icon_el(icon: ComposerIcon, sz: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(sz)
        .h(sz)
        .child(
            canvas(
                move |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    paint_icon(icon, bounds, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn stroke_round(width: Pixels) -> PathBuilder {
    PathBuilder::stroke(width)
}

fn paint_icon(icon: ComposerIcon, b: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let w = b.size.width;
    let h = b.size.height;
    let pt24 = |x: f32, y: f32| point(b.origin.x + w * (x / 24.0), b.origin.y + h * (y / 24.0));
    let pt_vb = |x: f32, y: f32, vbw: f32, vbh: f32| {
        point(b.origin.x + w * (x / vbw), b.origin.y + h * (y / vbh))
    };

    match icon {
        ComposerIcon::Plus => {
            let mut pb = stroke_round(w * (4.26 / 68.155));
            pb.move_to(pt_vb(34.08, 11.36, 68.155, 68.155));
            pb.line_to(pt_vb(34.08, 56.80, 68.155, 68.155));
            pb.move_to(pt_vb(11.36, 34.08, 68.155, 68.155));
            pb.line_to(pt_vb(56.80, 34.08, 68.155, 68.155));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Hand { angle_deg } => {
            let rad = angle_deg.to_radians();
            let (sin_a, cos_a) = rad.sin_cos();
            let px_c = 34.0775f32;
            let py_c = 61.34f32; // transform-origin: 50% 90%
            let map = |x: f32, y: f32| -> Point<Pixels> {
                let dx = x - px_c;
                let dy = y - py_c;
                let rx = px_c + dx * cos_a - dy * sin_a;
                let ry = py_c + dx * sin_a + dy * cos_a;
                pt_vb(rx, ry, 68.155, 68.155)
            };

            let mut pb = stroke_round(w * (4.26 / 68.155));
            // Outer palm + thumb + pinky
            pb.move_to(map(52.53, 32.66));
            pb.line_to(map(52.53, 24.85));
            pb.cubic_bezier_to(map(57.50, 19.88), map(52.53, 22.10), map(54.76, 19.88));
            pb.cubic_bezier_to(map(62.47, 24.85), map(60.24, 19.88), map(62.47, 22.10));
            pb.line_to(map(62.47, 42.03));
            pb.cubic_bezier_to(map(42.02, 62.47), map(62.47, 53.32), map(53.32, 62.47));
            pb.line_to(map(34.07, 62.47));
            pb.cubic_bezier_to(map(16.41, 53.02), map(26.98, 62.47), map(20.35, 58.93));
            pb.line_to(map(6.59, 38.29));
            pb.cubic_bezier_to(map(5.67, 35.27), map(5.99, 37.39), map(5.67, 36.34));
            pb.cubic_bezier_to(map(11.12, 29.82), map(5.67, 32.26), map(8.11, 29.82));
            pb.line_to(map(11.51, 29.82));
            pb.cubic_bezier_to(map(15.94, 31.85), map(13.21, 29.82), map(14.83, 30.56));
            pb.line_to(map(22.71, 39.76));

            // Ring finger
            pb.move_to(map(52.53, 24.14));
            pb.line_to(map(52.53, 16.33));
            pb.cubic_bezier_to(map(47.56, 11.36), map(52.53, 13.58), map(50.31, 11.36));
            pb.cubic_bezier_to(map(42.59, 16.33), map(44.82, 11.36), map(42.59, 13.58));
            pb.line_to(map(42.59, 29.82));

            // Middle finger
            pb.move_to(map(42.60, 29.82));
            pb.line_to(map(42.60, 10.65));
            pb.cubic_bezier_to(map(37.63, 5.68), map(42.60, 7.91), map(40.37, 5.68));
            pb.cubic_bezier_to(map(32.66, 10.65), map(34.88, 5.68), map(32.66, 7.91));
            pb.line_to(map(32.66, 28.40));

            // Index finger
            pb.move_to(map(32.66, 28.40));
            pb.line_to(map(32.66, 16.33));
            pb.cubic_bezier_to(map(27.69, 11.36), map(32.66, 13.58), map(30.43, 11.36));
            pb.cubic_bezier_to(map(22.72, 16.33), map(24.94, 11.36), map(22.72, 13.58));
            pb.line_to(map(22.72, 39.76));

            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::ShieldAlert => {
            let orange = hex(0xF44900);
            let sw = w * (4.16 / 66.543);
            let map = |x: f32, y: f32| pt_vb(x, y, 66.543, 66.543);
            let mut pb = stroke_round(sw);
            // Shield outline
            pb.move_to(map(58.20, 31.01));
            pb.line_to(map(58.20, 22.96));
            pb.cubic_bezier_to(map(57.08, 14.66), map(58.20, 18.41), map(58.20, 16.14));
            pb.cubic_bezier_to(map(48.36, 11.01), map(55.96, 13.17), map(53.43, 12.45));
            pb.cubic_bezier_to(map(39.41, 7.76), map(44.90, 10.03), map(41.85, 8.84));
            pb.cubic_bezier_to(map(33.25, 5.55), map(36.09, 6.284), map(34.42, 5.55));
            pb.cubic_bezier_to(map(27.09, 7.76), map(32.07, 5.55), map(30.41, 6.284));
            pb.cubic_bezier_to(map(18.14, 11.01), map(24.65, 8.84), map(21.60, 10.03));
            pb.cubic_bezier_to(map(9.42, 14.66), map(13.07, 12.45), map(10.54, 13.17));
            pb.cubic_bezier_to(map(8.29, 22.96), map(8.29, 16.14), map(8.29, 18.41));
            pb.line_to(map(8.29, 31.01));
            pb.cubic_bezier_to(map(29.35, 59.67), map(8.29, 46.60), map(22.33, 55.96));
            pb.cubic_bezier_to(map(33.25, 61.00), map(31.03, 60.55), map(31.87, 61.00));
            pb.cubic_bezier_to(map(37.15, 59.67), map(34.62, 61.00), map(35.46, 60.55));
            pb.cubic_bezier_to(map(58.20, 31.01), map(44.16, 55.96), map(58.20, 46.60));
            // Exclamation stem
            pb.move_to(map(33.25, 22.18));
            pb.line_to(map(33.25, 33.27));
            // Exclamation dot
            pb.move_to(map(33.25, 43.40));
            pb.line_to(map(33.25, 43.90));
            if let Ok(p) = pb.build() {
                window.paint_path(p, orange);
            }
        }
        ComposerIcon::Mic => {
            let sw = w * (1.5 / 24.0);
            let mut pb = stroke_round(sw);
            // Capsule (7..16, 2..16, r=4.5)
            pb.move_to(pt24(7.0, 6.5));
            pb.cubic_bezier_to(pt24(11.5, 2.0), pt24(7.0, 4.01), pt24(9.01, 2.0));
            pb.cubic_bezier_to(pt24(16.0, 6.5), pt24(13.99, 2.0), pt24(16.0, 4.01));
            pb.line_to(pt24(16.0, 11.5));
            pb.cubic_bezier_to(pt24(11.5, 16.0), pt24(16.0, 13.99), pt24(13.99, 16.0));
            pb.cubic_bezier_to(pt24(7.0, 11.5), pt24(9.01, 16.0), pt24(7.0, 13.99));
            pb.line_to(pt24(7.0, 6.5));
            // Cradle arc & stand
            pb.move_to(pt24(4.0, 13.0));
            pb.cubic_bezier_to(pt24(11.5, 19.0), pt24(4.58, 16.46), pt24(7.57, 19.0));
            pb.cubic_bezier_to(pt24(19.0, 13.0), pt24(15.43, 19.0), pt24(18.42, 16.46));
            pb.move_to(pt24(11.5, 19.0));
            pb.line_to(pt24(11.5, 22.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Chevron { flipped } => {
            let map = |x: f32, y: f32| {
                if flipped {
                    pt24(x, 24.0 - y)
                } else {
                    pt24(x, y)
                }
            };
            let mut pb = stroke_round(w * (1.5 / 24.0));
            pb.move_to(map(18.0, 9.0));
            pb.cubic_bezier_to(map(12.0, 15.0), map(18.0, 9.0), map(13.58, 15.0));
            pb.cubic_bezier_to(map(6.0, 9.0), map(10.42, 15.0), map(6.0, 9.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::SendUp => {
            let mut pb = stroke_round(w * (1.75 / 24.0));
            pb.move_to(pt24(12.0, 5.5));
            pb.line_to(pt24(12.0, 19.0));
            pb.move_to(pt24(18.0, 11.0));
            pb.cubic_bezier_to(pt24(12.0, 5.0), pt24(18.0, 11.0), pt24(13.58, 5.0));
            pb.cubic_bezier_to(pt24(6.0, 11.0), pt24(10.42, 5.0), pt24(6.0, 11.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::FolderColor => {
            // Back tab (#00A1FF)
            let map = |x: f32, y: f32| pt_vb(x, y, 67.0, 67.0);
            let mut back = PathBuilder::fill();
            back.move_to(map(11.17, 15.35));
            back.line_to(map(11.17, 32.0));
            back.line_to(map(55.84, 32.0));
            back.line_to(map(55.84, 23.73));
            back.cubic_bezier_to(map(48.86, 16.75), map(55.84, 19.87), map(52.71, 16.75));
            back.line_to(map(33.50, 16.75));
            back.line_to(map(29.58, 10.86));
            back.cubic_bezier_to(map(24.93, 8.37), map(28.54, 9.31), map(26.80, 8.37));
            back.line_to(map(18.15, 8.37));
            back.cubic_bezier_to(map(11.17, 15.35), map(14.30, 8.37), map(11.17, 11.50));
            back.close();
            if let Ok(p) = back.build() {
                window.paint_path(p, hex(0x00A1FF));
            }
            // Front flap (#3CC7FF)
            let mut front = PathBuilder::fill();
            front.move_to(map(6.59, 42.38));
            front.cubic_bezier_to(map(6.82, 32.36), map(5.20, 35.40), map(5.50, 33.40));
            front.cubic_bezier_to(map(17.27, 30.71), map(8.48, 30.71), map(11.41, 30.71));
            front.line_to(map(49.73, 30.71));
            front.cubic_bezier_to(map(60.18, 32.36), map(55.59, 30.71), map(58.52, 30.71));
            front.cubic_bezier_to(map(60.41, 42.38), map(61.50, 33.40), map(61.80, 35.40));
            front.cubic_bezier_to(map(54.71, 56.49), map(58.90, 49.93), map(58.15, 53.71));
            front.cubic_bezier_to(map(39.05, 58.63), map(51.69, 58.63), map(47.48, 58.63));
            front.line_to(map(27.95, 58.63));
            front.cubic_bezier_to(map(12.30, 56.49), map(19.52, 58.63), map(15.31, 58.63));
            front.cubic_bezier_to(map(6.59, 42.38), map(8.85, 53.71), map(8.10, 49.93));
            front.close();
            if let Ok(p) = front.build() {
                window.paint_path(p, hex(0x3CC7FF));
            }
        }
        ComposerIcon::FolderOutline => {
            let mut pb = stroke_round(w * (1.5 / 24.0));
            pb.move_to(pt24(3.0, 7.5));
            pb.cubic_bezier_to(pt24(5.5, 5.0), pt24(3.0, 6.1), pt24(4.1, 5.0));
            pb.line_to(pt24(9.2, 5.0));
            pb.cubic_bezier_to(pt24(11.0, 5.8), pt24(9.9, 5.0), pt24(10.5, 5.3));
            pb.line_to(pt24(12.2, 7.0));
            pb.line_to(pt24(18.5, 7.0));
            pb.cubic_bezier_to(pt24(21.0, 9.5), pt24(19.9, 7.0), pt24(21.0, 8.1));
            pb.line_to(pt24(21.0, 16.5));
            pb.cubic_bezier_to(pt24(18.5, 19.0), pt24(21.0, 17.9), pt24(19.9, 19.0));
            pb.line_to(pt24(5.5, 19.0));
            pb.cubic_bezier_to(pt24(3.0, 16.5), pt24(4.1, 19.0), pt24(3.0, 17.9));
            pb.line_to(pt24(3.0, 7.5));
            pb.move_to(pt24(3.0, 10.0));
            pb.line_to(pt24(21.0, 10.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Check => {
            let mut pb = stroke_round(w * (1.75 / 24.0));
            pb.move_to(pt24(5.0, 14.0));
            pb.line_to(pt24(8.5, 17.5));
            pb.line_to(pt24(19.0, 6.5));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Close => {
            let mut pb = stroke_round(w * (1.5 / 24.0));
            pb.move_to(pt24(18.0, 6.0));
            pb.line_to(pt24(6.0, 18.0));
            pb.move_to(pt24(18.0, 18.0));
            pb.line_to(pt24(6.0, 6.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Model(ModelLogo::Auto) => {
            // Two four-point sparkles
            let mut pb = stroke_round(w * (1.5 / 24.0));
            // Large star centered (15, 9), radius 7
            pb.move_to(pt24(15.0, 2.0));
            pb.cubic_bezier_to(pt24(22.0, 9.0), pt24(16.0, 6.4), pt24(17.6, 8.0));
            pb.cubic_bezier_to(pt24(15.0, 16.0), pt24(17.6, 10.0), pt24(16.0, 11.6));
            pb.cubic_bezier_to(pt24(8.0, 9.0), pt24(14.0, 11.6), pt24(12.4, 10.0));
            pb.cubic_bezier_to(pt24(15.0, 2.0), pt24(12.4, 8.0), pt24(14.0, 6.4));
            // Small star centered (7, 17), radius 5
            pb.move_to(pt24(7.0, 12.0));
            pb.cubic_bezier_to(pt24(12.0, 17.0), pt24(7.7, 15.2), pt24(8.8, 16.3));
            pb.cubic_bezier_to(pt24(7.0, 22.0), pt24(8.8, 17.7), pt24(7.7, 18.8));
            pb.cubic_bezier_to(pt24(2.0, 17.0), pt24(6.3, 18.8), pt24(5.2, 17.7));
            pb.cubic_bezier_to(pt24(7.0, 12.0), pt24(5.2, 16.3), pt24(6.3, 15.2));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::Model(ModelLogo::Claude) => {
            // Claude 12-ray starburst in #D97757
            let cx = b.origin.x + w * 0.5;
            let cy = b.origin.y + h * 0.5;
            let r_outer = w * 0.46;
            let r_inner = w * 0.14;
            let mut pb = stroke_round(w * 0.088);
            for i in 0..12 {
                let angle = (i as f32) * (PI / 6.0) - 0.15;
                let len = if i % 2 == 0 { r_outer } else { r_outer * 0.88 };
                pb.move_to(point(
                    cx + r_inner * angle.cos(),
                    cy + r_inner * angle.sin(),
                ));
                pb.line_to(point(cx + len * angle.cos(), cy + len * angle.sin()));
            }
            if let Ok(p) = pb.build() {
                window.paint_path(p, hex(0xD97757));
            }
        }
        ComposerIcon::Model(ModelLogo::ChatGpt) => {
            // OpenAI hexagonal knot (6 interleaved rounded petals around a hollow hex)
            let cx = b.origin.x + w * 0.5;
            let cy = b.origin.y + h * 0.5;
            let r_hex = w * 0.15;
            let r_petal = w * 0.27;
            let r_offset = w * 0.21;
            let mut pb = stroke_round(w * 0.072);
            for i in 0..6 {
                let a = (i as f32) * (PI / 3.0) - PI / 6.0;
                let a_next = ((i + 1) as f32) * (PI / 3.0) - PI / 6.0;
                // Tangential inner chord
                let p0 = point(cx + r_hex * a.cos(), cy + r_hex * a.sin());
                let p1 = point(cx + r_hex * a_next.cos(), cy + r_hex * a_next.sin());
                // Outer lobe center
                let mid_a = (a + a_next) * 0.5;
                let lx = cx + r_offset * mid_a.cos();
                let ly = cy + r_offset * mid_a.sin();
                let steps = 10;
                let arc_start = mid_a - 0.72 * PI;
                let arc_end = mid_a + 0.52 * PI;
                pb.move_to(p0);
                pb.line_to(p1);
                for s in 0..=steps {
                    let t = arc_start + (arc_end - arc_start) * (s as f32 / steps as f32);
                    let pt = point(lx + r_petal * t.cos(), ly + r_petal * t.sin());
                    if s == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
            }
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        }
        ComposerIcon::App(AppLogo::Gmail) => {
            // Gmail M mark: vertical legs + colorful chevron top
            let pad_y = h * 0.10;
            let inner_h = h * 0.80;
            let leg_w = w * 0.215;
            let r = w * 0.07;

            // Left red leg
            window.paint_quad(quad(
                Bounds::new(
                    point(b.origin.x, b.origin.y + pad_y + inner_h * 0.13),
                    size(leg_w, inner_h * 0.87),
                ),
                Corners {
                    top_left: px(0.),
                    top_right: px(0.),
                    bottom_right: px(0.),
                    bottom_left: r,
                },
                hex(0xFC413D),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));

            // Right green-to-blue leg
            window.paint_quad(quad(
                Bounds::new(
                    point(b.origin.x + w - leg_w, b.origin.y + pad_y + inner_h * 0.13),
                    size(leg_w, inner_h * 0.87),
                ),
                Corners {
                    top_left: px(0.),
                    top_right: px(0.),
                    bottom_right: r,
                    bottom_left: px(0.),
                },
                linear_gradient(
                    180.,
                    linear_color_stop(hex(0x60D673), 0.),
                    linear_color_stop(hex(0x3186FF), 1.),
                ),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));

            // Top V stroke (red left -> warm yellow right)
            let mut left_v = stroke_round(w * 0.21);
            left_v.move_to(point(
                b.origin.x + w * 0.11,
                b.origin.y + pad_y + inner_h * 0.14,
            ));
            left_v.line_to(point(
                b.origin.x + w * 0.50,
                b.origin.y + pad_y + inner_h * 0.56,
            ));
            if let Ok(p) = left_v.build() {
                window.paint_path(p, hex(0xFC413D));
            }
            let mut right_v = stroke_round(w * 0.21);
            right_v.move_to(point(
                b.origin.x + w * 0.50,
                b.origin.y + pad_y + inner_h * 0.56,
            ));
            right_v.line_to(point(
                b.origin.x + w * 0.89,
                b.origin.y + pad_y + inner_h * 0.14,
            ));
            if let Ok(p) = right_v.build() {
                window.paint_path(p, hex(0xFEB10C));
            }
        }
        ComposerIcon::App(AppLogo::Slack) => {
            let mut pill = |x: f32, y: f32, pw: f32, ph: f32, col: u32| {
                let pb = Bounds::new(
                    point(b.origin.x + w * x, b.origin.y + h * y),
                    size(w * pw, h * ph),
                );
                let r = (w * pw).min(h * ph) * 0.5;
                window.paint_quad(quad(
                    pb,
                    Corners::all(r),
                    hex(col),
                    Edges::all(px(0.)),
                    Hsla::transparent_black(),
                    BorderStyle::Solid,
                ));
            };
            pill(0.02, 0.27, 0.45, 0.21, 0x36C5F0);
            pill(0.26, 0.02, 0.21, 0.21, 0x36C5F0);
            pill(0.53, 0.02, 0.21, 0.45, 0x2EB67D);
            pill(0.77, 0.26, 0.21, 0.21, 0x2EB67D);
            pill(0.26, 0.53, 0.21, 0.45, 0xE01E5A);
            pill(0.02, 0.53, 0.21, 0.21, 0xE01E5A);
            pill(0.53, 0.53, 0.45, 0.21, 0xECB22E);
            pill(0.53, 0.77, 0.21, 0.21, 0xECB22E);
        }
        ComposerIcon::App(AppLogo::ClickUp) => {
            // Top pink->amber chevron + bottom purple->cyan smile arc
            let mut top_l = stroke_round(w * 0.19);
            top_l.move_to(point(b.origin.x + w * 0.16, b.origin.y + h * 0.42));
            top_l.line_to(point(b.origin.x + w * 0.50, b.origin.y + h * 0.14));
            if let Ok(p) = top_l.build() {
                window.paint_path(p, hex(0xFF02F0));
            }
            let mut top_r = stroke_round(w * 0.19);
            top_r.move_to(point(b.origin.x + w * 0.50, b.origin.y + h * 0.14));
            top_r.line_to(point(b.origin.x + w * 0.84, b.origin.y + h * 0.42));
            if let Ok(p) = top_r.build() {
                window.paint_path(p, hex(0xFFC800));
            }

            let mut bot_l = stroke_round(w * 0.19);
            bot_l.move_to(point(b.origin.x + w * 0.14, b.origin.y + h * 0.72));
            bot_l.cubic_bezier_to(
                point(b.origin.x + w * 0.50, b.origin.y + h * 0.86),
                point(b.origin.x + w * 0.26, b.origin.y + h * 0.86),
                point(b.origin.x + w * 0.38, b.origin.y + h * 0.86),
            );
            if let Ok(p) = bot_l.build() {
                window.paint_path(p, hex(0x8930FD));
            }
            let mut bot_r = stroke_round(w * 0.19);
            bot_r.move_to(point(b.origin.x + w * 0.50, b.origin.y + h * 0.86));
            bot_r.cubic_bezier_to(
                point(b.origin.x + w * 0.86, b.origin.y + h * 0.72),
                point(b.origin.x + w * 0.62, b.origin.y + h * 0.86),
                point(b.origin.x + w * 0.74, b.origin.y + h * 0.86),
            );
            if let Ok(p) = bot_r.build() {
                window.paint_path(p, hex(0x49CCF9));
            }
        }
    }
}

pub(crate) fn discard_icon_color() -> Hsla {
    rgba(115, 115, 115, 1.0)
}
