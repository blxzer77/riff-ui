use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, OnceLock};

use gpui_kit::{
    AnyElement, Bounds, BoxShadow, Hsla, ImageSource, IntoElement as _, ObjectFit, PathBuilder,
    Pixels, Point, RenderImage, Styled as _, StyledImage as _, Window, canvas, img, point, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, paint_circle, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_WIDTH: Pixels = px(720.);
pub(crate) const NARROW_BP: f32 = 520.0;
pub(crate) const DEFAULT_HEAT_WINDOW_MS: i64 = 20_000;
pub(crate) const IDLE_THRESHOLD_MS: i64 = 6_000;
pub(crate) const CALLS_PER_MIN_WINDOW_MS: i64 = 60_000;
pub(crate) const CORNER_RADIUS: f32 = 8.0;
pub(crate) const SPIN_PERIOD_MS: f32 = 1200.0;
pub(crate) const BREATHE_PERIOD_MS: f32 = 2200.0;
pub(crate) const PULSE_PERIOD_MS: f32 = 1400.0;

/// Built-in crisp brand / tool icons matching `tools/reference/adapters/agent-graph.jsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphNodeIcon {
    Claude,
    OpenAi,
    Gemini,
    GitHub,
    Notion,
    Slack,
    Linear,
    Search,
    Db,
}

/// Resolved light/dark palette, radii, and elevation shadows for [`super::AgentGraph`].
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub link: Hsla,
    pub pulse: Hsla,
    pub glow: Hsla,
    pub user_bg: Hsla,
    pub user_fg: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub tray_radius: Pixels,
    pub panel_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub node_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let node_shadow = vec![css_shadow(
            2.,
            6.,
            0.,
            rgba(0, 0, 0, if dark { 0.36 } else { 0.06 }),
        )];

        if dark {
            Self {
                dark,
                tray: theme.subtle,
                panel: theme.surface,
                card: hex(0x2a2a2e),
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                chip: theme.subtle,
                link: theme.info,
                pulse: theme.blue,
                glow: rgba(79, 176, 254, 0.12),
                user_bg: hex(0xededed),
                user_fg: hex(0x141416),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok: hex(0x3db16c),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                warn: hex(0xe6c24d),
                warn_bg: hex(0x3a2610),
                warn_fg: hex(0xffb35c),
                danger: hex(0xff6b5f),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                tray_radius: theme.radius_lg + px(4.),
                panel_radius: theme.radius_lg,
                card_shadow: theme.shadow_card.clone(),
                node_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                dark,
                tray: theme.subtle,
                panel: theme.surface,
                card: hex(0xffffff),
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                chip: theme.subtle,
                link: hex(0x83c7fe),
                pulse: theme.blue,
                glow: rgba(79, 176, 254, 0.10),
                user_bg: hex(0x171717),
                user_fg: hex(0xffffff),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok: hex(0x1e8a4f),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                warn: hex(0xe8b000),
                warn_bg: hex(0xfff1e0),
                warn_fg: hex(0xb25e00),
                danger: hex(0xf04438),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                tray_radius: theme.radius_lg + px(4.),
                panel_radius: theme.radius_lg,
                card_shadow: theme.shadow_card.clone(),
                node_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

/// Cached soft radial elliptical halo image (`--ui-agg-glow -> transparent`).
pub(crate) fn center_halo_image(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        const W: usize = 160;
        const H: usize = 120;
        let max_a = if dark { 0.12f32 } else { 0.10f32 };
        let mut bgra = vec![0u8; W * H * 4];
        let cx = W as f32 * 0.5;
        let cy = H as f32 * 0.5;
        for y in 0..H {
            let dy = (y as f32 + 0.5 - cy) / cy;
            for x in 0..W {
                let dx = (x as f32 + 0.5 - cx) / cx;
                let r = (dx * dx + dy * dy).sqrt();
                if r >= 1.0 {
                    continue;
                }
                let falloff = (1.0 - r).powi(2);
                let a = (falloff * max_a * 255.0).round().clamp(0.0, 255.0) as u8;
                let p = (y * W + x) * 4;
                // #4fb0fe in BGRA
                bgra[p] = 0xfe;
                bgra[p + 1] = 0xb0;
                bgra[p + 2] = 0x4f;
                bgra[p + 3] = a;
            }
        }
        let img = RgbaImage::from_raw(W as u32, H as u32, bgra).expect("valid halo buffer");
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    })
    .clone()
}

// --- Rasterized brand marks (swash::zeno via parse_svg_path) -----------------

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const SLACK_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z",
        [0x36 as f32 / 255., 0xc5 as f32 / 255., 0xf0 as f32 / 255.],
    ),
    (
        "M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z",
        [0x2e as f32 / 255., 0xb6 as f32 / 255., 0x7d as f32 / 255.],
    ),
    (
        "M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z",
        [0xec as f32 / 255., 0xb2 as f32 / 255., 0x2e as f32 / 255.],
    ),
    (
        "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z",
        [0xe0 as f32 / 255., 0x1e as f32 / 255., 0x5a as f32 / 255.],
    ),
];

const LINEAR_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M2.6 14.3L9.7 21.4A10.2 10.2 0 0 1 2.6 14.3Z",
        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
    ),
    (
        "M1.8 11.4L12.6 22.2A10.5 10.5 0 0 1 10.5 22.1L1.9 13.5A10.5 10.5 0 0 1 1.8 11.4Z",
        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
    ),
    (
        "M2.3 8.6L15.4 21.7A10.5 10.5 0 0 1 13.8 22.1L1.9 10.2A10.5 10.5 0 0 1 2.3 8.6Z",
        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
    ),
    (
        "M3.7 5.8A10.2 10.2 0 0 1 18.2 20.3L3.7 5.8Z",
        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
    ),
];

#[inline]
fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn raster_multi(paths: &[(&str, [f32; 3])], view_w: f32, view_h: f32) -> Arc<RenderImage> {
    const N: u32 = 48;
    let s = N as f32;
    let scale = (s / view_w).min(s / view_h);
    let dx = (s - view_w * scale) * 0.5;
    let dy = (s - view_h * scale) * 0.5;
    let xform = Transform::scale(scale, scale).then(&Transform::translation(dx, dy));
    let mut pm = vec![[0.0f32; 4]; (N * N) as usize];
    let mut mask = vec![0u8; (N * N) as usize];

    for &(d, rgb) in paths {
        mask.fill(0);
        let cmds = parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(N, N)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }

    let mut bgra = vec![0u8; pm.len() * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let p = i * 4;
        bgra[p] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(N, N, bgra).expect("valid icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn brand_image(icon: GraphNodeIcon, dark: bool) -> Option<Arc<RenderImage>> {
    match icon {
        GraphNodeIcon::Slack => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&SLACK_PATHS, 24.0, 24.0))
                    .clone(),
            )
        }
        GraphNodeIcon::Linear => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&LINEAR_PATHS, 24.0, 24.0))
                    .clone(),
            )
        }
        GraphNodeIcon::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_multi(&[(GITHUB_PATH, rgb)], 24.0, 24.0))
                    .clone(),
            )
        }
        GraphNodeIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_multi(&[(NOTION_PATH, rgb)], 24.0, 24.0))
                    .clone(),
            )
        }
        _ => None,
    }
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

/// Renders a [`GraphNodeIcon`] sized to `icon_size`.
pub(crate) fn node_icon_el(
    icon: GraphNodeIcon,
    icon_size: Pixels,
    fg: Hsla,
    dark: bool,
) -> AnyElement {
    if let Some(im) = brand_image(icon, dark) {
        return img(ImageSource::Render(im))
            .flex_none()
            .size(icon_size)
            .object_fit(ObjectFit::Contain)
            .into_any_element();
    }

    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 20., x, y);
            let sw = b.size.width * (1.65 / 20.0);
            match icon {
                GraphNodeIcon::Claude => {
                    let col = hex(0xd97757);
                    let c = b.center();
                    let r_in = b.size.width * 0.14;
                    let r_out = b.size.width * 0.44;
                    for i in 0..8 {
                        let a = i as f32 * (TAU / 8.0) + 0.2;
                        let mut ray = PathBuilder::stroke(sw);
                        ray.move_to(point(c.x + r_in * a.cos(), c.y + r_in * a.sin()));
                        ray.line_to(point(c.x + r_out * a.cos(), c.y + r_out * a.sin()));
                        if let Ok(path) = ray.build() {
                            window.paint_path(path, col);
                        }
                    }
                    paint_circle(c, b.size.width * 0.13, col, window);
                }
                GraphNodeIcon::OpenAi => {
                    let c = b.center();
                    let r = b.size.width * 0.34;
                    let mut hex_ring = PathBuilder::stroke(sw);
                    for i in 0..6 {
                        let a = -FRAC_PI_2 + i as f32 * (TAU / 6.0);
                        let pt = point(c.x + r * a.cos(), c.y + r * a.sin());
                        if i == 0 {
                            hex_ring.move_to(pt);
                        } else {
                            hex_ring.line_to(pt);
                        }
                    }
                    hex_ring.close();
                    if let Ok(path) = hex_ring.build() {
                        window.paint_path(path, fg);
                    }
                    paint_circle(c, b.size.width * 0.12, fg, window);
                }
                GraphNodeIcon::Gemini => {
                    let col = hex(0x4fb0fe);
                    let mut pb = PathBuilder::fill();
                    pb.move_to(p(10.0, 1.5));
                    pb.cubic_bezier_to(p(18.5, 10.0), p(10.8, 7.2), p(12.8, 9.2));
                    pb.cubic_bezier_to(p(10.0, 18.5), p(12.8, 10.8), p(10.8, 12.8));
                    pb.cubic_bezier_to(p(1.5, 10.0), p(9.2, 12.8), p(7.2, 10.8));
                    pb.cubic_bezier_to(p(10.0, 1.5), p(7.2, 9.2), p(9.2, 7.2));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, col);
                    }
                }
                GraphNodeIcon::Search => {
                    let r = b.size.width * (5.2 / 20.0);
                    let c = p(8.8, 8.8);
                    let mut circle = PathBuilder::stroke(sw);
                    circle.move_to(point(c.x + r, c.y));
                    circle.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
                    circle.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
                    if let Ok(path) = circle.build() {
                        window.paint_path(path, fg);
                    }
                    let mut handle = PathBuilder::stroke(sw);
                    handle.move_to(p(12.8, 12.8));
                    handle.line_to(p(17.2, 17.2));
                    if let Ok(path) = handle.build() {
                        window.paint_path(path, fg);
                    }
                }
                GraphNodeIcon::Db => {
                    let rx = b.size.width * (6.0 / 20.0);
                    let ry = b.size.height * (2.2 / 20.0);
                    let radii = point(rx, ry);
                    let mut top = PathBuilder::stroke(sw);
                    top.move_to(p(4.0, 5.2));
                    top.arc_to(radii, px(0.), false, true, p(16.0, 5.2));
                    top.arc_to(radii, px(0.), false, true, p(4.0, 5.2));
                    if let Ok(path) = top.build() {
                        window.paint_path(path, fg);
                    }
                    for y in [10.0, 14.8] {
                        let mut arc = PathBuilder::stroke(sw);
                        arc.move_to(p(4.0, y));
                        arc.arc_to(radii, px(0.), false, false, p(16.0, y));
                        if let Ok(path) = arc.build() {
                            window.paint_path(path, fg);
                        }
                    }
                    for x in [4.0, 16.0] {
                        let mut side = PathBuilder::stroke(sw);
                        side.move_to(p(x, 5.2));
                        side.line_to(p(x, 14.8));
                        if let Ok(path) = side.build() {
                            window.paint_path(path, fg);
                        }
                    }
                }
                GraphNodeIcon::GitHub
                | GraphNodeIcon::Notion
                | GraphNodeIcon::Slack
                | GraphNodeIcon::Linear => {}
            }
        },
    )
    .flex_none()
    .size(icon_size)
    .into_any_element()
}

/// 16×16 network emblem shown at the left of `.ui-agg__bar`.
pub(crate) fn icon_network(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.35 / 16.0);
            let center = p(8.0, 8.0);
            let sats = [p(8.0, 2.8), p(12.8, 11.4), p(3.2, 11.4)];
            for sat in sats {
                let mut ln = PathBuilder::stroke(sw);
                ln.move_to(center);
                ln.line_to(sat);
                if let Ok(path) = ln.build() {
                    window.paint_path(path, color.opacity(0.65));
                }
            }
            paint_circle(center, b.size.width * (2.3 / 16.0), color, window);
            for sat in sats {
                paint_circle(sat, b.size.width * (1.6 / 16.0), color, window);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

/// Person outline icon shown for `User` nodes when no custom icon is set.
pub(crate) fn icon_person(icon_size: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.5 / 16.0);
            let r = b.size.width * (2.6 / 16.0);
            let head_c = p(8.0, 5.4);
            let mut head = PathBuilder::stroke(sw);
            head.move_to(point(head_c.x + r, head_c.y));
            head.arc_to(
                point(r, r),
                px(0.),
                false,
                true,
                point(head_c.x - r, head_c.y),
            );
            head.arc_to(
                point(r, r),
                px(0.),
                false,
                true,
                point(head_c.x + r, head_c.y),
            );
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
            let mut shoulders = PathBuilder::stroke(sw);
            shoulders.move_to(p(3.0, 13.6));
            shoulders.cubic_bezier_to(p(13.0, 13.6), p(3.8, 9.6), p(12.2, 9.6));
            if let Ok(path) = shoulders.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(icon_size)
    .into_any_element()
}

/// 12×12 close `×` icon for the detail dialog.
pub(crate) fn icon_close(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.5 / 12.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(3.0, 3.0));
            a.line_to(p(9.0, 9.0));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(9.0, 3.0));
            c.line_to(p(3.0, 9.0));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

/// Paints the 16×16 circular status badge glyph (spinner / check / `!` / `×`).
pub(crate) fn paint_badge_glyph(
    kind: BadgeGlyph,
    b: Bounds<Pixels>,
    fg: Hsla,
    spin_angle: f32,
    window: &mut Window,
) {
    let p = |x: f32, y: f32| p_box(b, 16., x, y);
    let sw = b.size.width * (1.7 / 16.0);
    match kind {
        BadgeGlyph::Spinner => {
            let c = b.center();
            let r = b.size.width * (3.8 / 16.0);
            let radii = point(r, r);
            let start = -FRAC_PI_2 + spin_angle;
            let pt = |a: f32| point(c.x + r * a.cos(), c.y + r * a.sin());
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2.0 * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2.8 * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, fg);
            }
        }
        BadgeGlyph::Check => {
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(4.6, 8.2));
            pb.line_to(p(6.9, 10.5));
            pb.line_to(p(11.4, 5.6));
            if let Ok(path) = pb.build() {
                window.paint_path(path, fg);
            }
        }
        BadgeGlyph::Bang => {
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(8.0, 4.4));
            stem.line_to(p(8.0, 8.9));
            if let Ok(path) = stem.build() {
                window.paint_path(path, fg);
            }
            paint_circle(p(8.0, 11.4), b.size.width * (0.95 / 16.0), fg, window);
        }
        BadgeGlyph::Cross => {
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(5.4, 5.4));
            a.line_to(p(10.6, 10.6));
            if let Ok(path) = a.build() {
                window.paint_path(path, fg);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(10.6, 5.4));
            c.line_to(p(5.4, 10.6));
            if let Ok(path) = c.build() {
                window.paint_path(path, fg);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BadgeGlyph {
    Spinner,
    Check,
    Bang,
    Cross,
}
