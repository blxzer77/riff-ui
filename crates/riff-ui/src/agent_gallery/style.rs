use std::sync::Arc;

use gpui_kit::{BoxShadow, FontWeight, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render as SwashRender, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Format, Vector};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(760.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub page_ink: Hsla,
    pub page_muted: Hsla,
    pub base_top: Hsla,
    pub base_bottom: Hsla,
    pub screen: Hsla,
    pub page: Hsla,
    pub screen_line: Hsla,
    pub chip_line: Hsla,
    pub soft: Hsla,
    pub btn: Hsla,
    pub btn_hover: Hsla,
    pub btn_line: Hsla,
    pub shine: Hsla,
    pub red: Hsla,
    pub csv_green: Hsla,
    pub panel_radius: Pixels,
    pub arrows_radius: Pixels,
    pub screen_shadow: Vec<BoxShadow>,
    pub arrows_shadow: Vec<BoxShadow>,
    pub card_shadow: Vec<BoxShadow>,
    pub new_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let screen_line = if dark {
            rgba(255, 255, 255, 0.08)
        } else {
            hex(0xececec)
        };
        let chip_line = if dark {
            rgba(255, 255, 255, 0.08)
        } else {
            hex(0xe5e5e5)
        };

        let screen_shadow = vec![
            BoxShadow {
                color: screen_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, 0.18),
                offset: point(px(0.), px(20.)),
                blur_radius: px(50.),
                spread_radius: px(-20.),
                inset: false,
            },
        ];
        let arrows_shadow = vec![
            BoxShadow {
                color: theme.border,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, 0.05),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let card_shadow = vec![
            BoxShadow {
                color: chip_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            },
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let new_shadow = vec![
            BoxShadow {
                color: chip_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            },
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(1.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xc4c4c4) } else { hex(0x404040) },
            muted: hex(0x8f8f8f),
            page_ink: theme.ink,
            page_muted: theme.muted,
            base_top: if dark { hex(0x232326) } else { hex(0xf4f4f6) },
            base_bottom: if dark { hex(0x1a1a1c) } else { hex(0xe9e9ee) },
            screen: if dark { hex(0x232326) } else { hex(0xffffff) },
            page: if dark { hex(0x1c1c1f) } else { hex(0xfafafa) },
            screen_line,
            chip_line,
            soft: if dark { hex(0x2a2a2d) } else { hex(0xf5f5f5) },
            btn: theme.surface,
            btn_hover: theme.subtle,
            btn_line: theme.border,
            shine: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(255, 255, 255, 0.75)
            },
            red: theme.red,
            csv_green: hex(0x30a465),
            panel_radius: theme.radius_lg + px(4.),
            arrows_radius: theme.radius + px(2.),
            screen_shadow,
            arrows_shadow,
            card_shadow,
            new_shadow,
        }
    }
}

fn hsla_to_rgba_f32(c: Hsla) -> [f32; 4] {
    let rgba = c.to_rgb();
    [rgba.r, rgba.g, rgba.b, rgba.a]
}

fn over(dst: [f32; 3], src: [f32; 4]) -> [f32; 3] {
    let a = src[3].clamp(0.0, 1.0);
    [
        src[0] * a + dst[0] * (1.0 - a),
        src[1] * a + dst[1] * (1.0 - a),
        src[2] * a + dst[2] * (1.0 - a),
    ]
}

fn apply_saturate(rgb: [f32; 3], s: f32) -> [f32; 3] {
    if (s - 1.0).abs() < 1e-4 {
        return rgb;
    }
    // W3C Filter Effects `saturate(s)` matrix
    let r = rgb[0];
    let g = rgb[1];
    let b = rgb[2];
    let m00 = 0.213 + 0.787 * s;
    let m01 = 0.715 - 0.715 * s;
    let m02 = 0.072 - 0.072 * s;
    let m10 = 0.213 - 0.213 * s;
    let m11 = 0.715 + 0.285 * s;
    let m12 = 0.072 - 0.072 * s;
    let m20 = 0.213 - 0.213 * s;
    let m21 = 0.715 - 0.715 * s;
    let m22 = 0.072 + 0.928 * s;
    [
        (m00 * r + m01 * g + m02 * b).clamp(0.0, 1.0),
        (m10 * r + m11 * g + m12 * b).clamp(0.0, 1.0),
        (m20 * r + m21 * g + m22 * b).clamp(0.0, 1.0),
    ]
}

/// Rasterizes the exact 5-layer CSS gradient + saturation filter of `.ui-ag__art`.
pub(crate) fn rasterize_panel_art(
    size: (u32, u32),
    color_a: Hsla,
    color_b: Hsla,
    base_top: Hsla,
    base_bottom: Hsla,
    shine: Hsla,
    saturation: f32,
) -> Arc<RenderImage> {
    let w = size.0.max(4);
    let h = size.1.max(4);
    let ca = hsla_to_rgba_f32(color_a);
    let cb = hsla_to_rgba_f32(color_b);
    let bt = hsla_to_rgba_f32(base_top);
    let bb = hsla_to_rgba_f32(base_bottom);
    let sh = hsla_to_rgba_f32(shine);

    // 118deg CSS gradient direction vector: (sin(118°), -cos(118°))
    let rad = 118.0_f32.to_radians();
    let dx = rad.sin();
    let dy = -rad.cos();
    let wf = w as f32;
    let hf = h as f32;
    let grad_len = (wf * dx.abs() + hf * dy.abs()).max(1.0);

    let mut buf = vec![0u8; (w * h * 4) as usize];
    for py in 0..h {
        let v = (py as f32 + 0.5) / hf;
        let base_rgb = [
            bt[0] + (bb[0] - bt[0]) * v,
            bt[1] + (bb[1] - bt[1]) * v,
            bt[2] + (bb[2] - bt[2]) * v,
        ];
        let cy = py as f32 + 0.5 - hf * 0.5;
        for px_i in 0..w {
            let u = (px_i as f32 + 0.5) / wf;
            let mut rgb = base_rgb;

            // Layer 4 (bottom-up): radial-gradient(60% 50% at 30% 100%, a@28% 0%, transparent 70%)
            let d4 = (((u - 0.30) / 0.60).powi(2) + ((v - 1.0) / 0.50).powi(2)).sqrt();
            if d4 < 0.70 {
                let t = 1.0 - d4 / 0.70;
                rgb = over(rgb, [ca[0], ca[1], ca[2], 0.28 * t]);
            }

            // Layer 3: radial-gradient(90% 70% at 100% 100%, b 0%, transparent 72%)
            let d3 = (((u - 1.0) / 0.90).powi(2) + ((v - 1.0) / 0.70).powi(2)).sqrt();
            if d3 < 0.72 {
                let t = 1.0 - d3 / 0.72;
                rgb = over(rgb, [cb[0], cb[1], cb[2], cb[3] * t]);
            }

            // Layer 2: radial-gradient(110% 80% at 0% 0%, a@70% 0%, transparent 60%)
            let d2 = ((u / 1.10).powi(2) + (v / 0.80).powi(2)).sqrt();
            if d2 < 0.60 {
                let t = 1.0 - d2 / 0.60;
                rgb = over(rgb, [ca[0], ca[1], ca[2], 0.70 * t]);
            }

            // Layer 1 (top): linear-gradient(118deg, transparent 38%, shine 47%, transparent 57%)
            let cx = px_i as f32 + 0.5 - wf * 0.5;
            let proj = (cx * dx + cy * dy) / grad_len + 0.5;
            if proj > 0.38 && proj < 0.57 {
                let t = if proj < 0.47 {
                    (proj - 0.38) / (0.47 - 0.38)
                } else {
                    (0.57 - proj) / (0.57 - 0.47)
                };
                rgb = over(rgb, [sh[0], sh[1], sh[2], sh[3] * t]);
            }

            let final_rgb = apply_saturate(rgb, saturation);
            let idx = ((py * w + px_i) * 4) as usize;
            // GPUI RenderImage expects BGRA pixel bytes
            buf[idx] = (final_rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = (final_rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = (final_rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = 255;
        }
    }
    let img = RgbaImage::from_raw(w, h, buf).expect("exact art buffer size");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

/// Rasterizes horizontal text with `swash` and rotates 90° CCW (bottom-to-top,
/// matching CSS `writing-mode: vertical-rl; transform: rotate(180deg)`).
/// Returns `(image, css_width, css_height)`.
pub(crate) fn rasterize_vertical_label(
    text: &str,
    font_size_px: f32,
    letter_spacing_px: f32,
    color: Hsla,
    scale: f32,
) -> Option<(Arc<RenderImage>, Pixels, Pixels)> {
    let font_bytes = crate::inter_font_bytes(FontWeight::MEDIUM);
    let font = FontRef::from_index(font_bytes, 0)?;
    let metrics = font.metrics(&[]).scale(font_size_px * scale);
    let cmap = font.charmap();
    let glyph_metrics = font.glyph_metrics(&[]).scale(font_size_px * scale);

    let mut ctx = ScaleContext::new();
    let mut scaler = ctx
        .builder(font)
        .size(font_size_px * scale)
        .hint(true)
        .build();
    let mut glyph_img = SwashImage::new();
    let sources = [Source::Outline];

    let mut pen_x = 0.0f32;
    let mut positions: Vec<(u16, f32)> = Vec::new();
    let ls = letter_spacing_px * scale;
    let chars: Vec<char> = text.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        let gid = cmap.map(ch);
        positions.push((gid, pen_x));
        pen_x += glyph_metrics.advance_width(gid);
        if idx + 1 < chars.len() {
            pen_x += ls;
        }
    }

    let pad = (2.0 * scale).ceil();
    let h_w = (pen_x + pad * 2.0).ceil().max(4.0) as u32;
    let line_h = (metrics.ascent + metrics.descent + metrics.leading)
        .ceil()
        .max(font_size_px * scale);
    let h_h = (line_h + pad * 2.0).ceil().max(4.0) as u32;
    let baseline = pad + metrics.ascent;

    let mut alpha = vec![0u8; (h_w * h_h) as usize];
    for (gid, gx_rel) in positions {
        let gx = pad + gx_rel;
        let gy = baseline;
        let fx = gx - gx.floor();
        let fy = -(gy - gy.floor());
        glyph_img.clear();
        let ok = SwashRender::new(&sources)
            .format(Format::Alpha)
            .offset(Vector::new(fx, fy))
            .render_into(&mut scaler, gid, &mut glyph_img);
        if !ok || glyph_img.placement.width == 0 || glyph_img.placement.height == 0 {
            continue;
        }
        let left = gx.floor() as i32 + glyph_img.placement.left;
        let top = gy.floor() as i32 - glyph_img.placement.top;
        let gw = glyph_img.placement.width as i32;
        let gh = glyph_img.placement.height as i32;
        for r in 0..gh {
            let dy = top + r;
            if dy < 0 || dy >= h_h as i32 {
                continue;
            }
            for c in 0..gw {
                let dx = left + c;
                if dx < 0 || dx >= h_w as i32 {
                    continue;
                }
                let a = glyph_img.data[(r * gw + c) as usize];
                let dst = &mut alpha[(dy as u32 * h_w + dx as u32) as usize];
                *dst = (*dst).max(a);
            }
        }
    }

    // Rotate 90° CCW: (x, y) in horizontal (h_w × h_h) -> (y, h_w - 1 - x) in vertical (h_h × h_w)
    let vw = h_h;
    let vh = h_w;
    let rgba_f = hsla_to_rgba_f32(color);
    let b_u8 = (rgba_f[2] * 255.0).round().clamp(0.0, 255.0) as u8;
    let g_u8 = (rgba_f[1] * 255.0).round().clamp(0.0, 255.0) as u8;
    let r_u8 = (rgba_f[0] * 255.0).round().clamp(0.0, 255.0) as u8;

    let mut vbuf = vec![0u8; (vw * vh * 4) as usize];
    for y in 0..h_h {
        for x in 0..h_w {
            let a = alpha[(y * h_w + x) as usize];
            if a == 0 {
                continue;
            }
            let vx = y;
            let vy = h_w - 1 - x;
            let idx = ((vy * vw + vx) * 4) as usize;
            let final_a = ((a as f32 / 255.0) * rgba_f[3] * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            vbuf[idx] = b_u8;
            vbuf[idx + 1] = g_u8;
            vbuf[idx + 2] = r_u8;
            vbuf[idx + 3] = final_a;
        }
    }
    let img = RgbaImage::from_raw(vw, vh, vbuf)?;
    let render_img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
    Some((render_img, px(vw as f32 / scale), px(vh as f32 / scale)))
}
