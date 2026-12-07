use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, OnceLock};

use gpui_kit::{
    AnyElement, BorderStyle, Bounds, BoxShadow, ContentMask, Corners, Edges, Hsla, ImageSource,
    IntoElement as _, PathBuilder, Pixels, Point, RenderImage, Styled as _, Window, canvas,
    linear_color_stop, linear_gradient, point, px, quad, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{hex, mix, paint_circle, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_WIDTH: Pixels = px(680.);
pub(crate) const NARROW_480: Pixels = px(480.);
pub(crate) const NARROW_520: Pixels = px(520.);
pub(crate) const BAR_HEIGHT: f32 = 48.0;
pub(crate) const BLOCK_GAP: f32 = 18.0;
pub(crate) const TITLE_NEXT_GAP: f32 = 12.0;
pub(crate) const HEADING_EXTRA_TOP: f32 = 10.0;
pub(crate) const HEADING_NEXT_GAP: f32 = 8.0;
pub(crate) const LIST_ITEM_GAP: f32 = 4.0;
pub(crate) const LIST_INDENT: f32 = 20.0;
pub(crate) const TABLE_ROW_H: f32 = 40.0;
pub(crate) const TABLE_ADD_ROW_H: f32 = 44.0;
pub(crate) const POPOVER_W: f32 = 260.0;
pub(crate) const SPIN_PERIOD_MS: f32 = 2000.0;
pub(crate) const SHIMMER_PERIOD_MS: f32 = 1600.0;
pub(crate) const CARET_BLINK_MS: f32 = 1000.0;

/// Built-in crisp agent mark icon matching `tools/reference/adapters/agent-cursors.jsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CursorAgentIcon {
    Spark,
    Pen,
    Code,
    Image,
    Table,
    Comment,
}

/// Semantic pill tone for a [`super::DocTableCell`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableCellTone {
    Gray,
    Blue,
    Green,
    Amber,
}

/// Resolved palette, radii, and elevation shadows for [`super::AgentCursors`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub card: Hsla,
    pub paper: Hsla,
    pub tray: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub stroke: Hsla,
    pub chip: Hsla,
    pub shimmer: Hsla,
    pub shine: Hsla,
    pub code: Hsla,
    pub agent: Hsla,
    pub flag: Hsla,
    pub flag_ink: Hsla,
    pub flag_soft: Hsla,
    pub edge: [Hsla; 3],
    pub arrow_stroke: Hsla,
    pub handle_fill: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub overlay: Hsla,
    pub focus: Hsla,
    pub tab_bg: Hsla,
    pub sheet_radius: Pixels,
    pub paper_radius: Pixels,
    pub tab_radius: Pixels,
    pub code_radius: Pixels,
    pub pop_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
    pub tab_shadow: Vec<BoxShadow>,
    pub flag_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let edge = [hex(0xf06db5), hex(0xb98af0), hex(0x4fb0fe)];
        let tab_shadow = vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05))];
        let flag_shadow = vec![css_shadow(
            4.,
            12.,
            0.,
            rgba(0, 0, 0, if dark { 0.45 } else { 0.18 }),
        )];

        if dark {
            Self {
                dark,
                card: hex(0x1f1f22),
                paper: theme.surface,
                tray: theme.subtle,
                ink: hex(0xededed),
                text: theme.ink,
                muted: theme.muted,
                line: hex(0x2e2e33),
                grid: theme.border,
                stroke: theme.border,
                chip: theme.subtle,
                shimmer: hex(0x29292d),
                shine: hex(0x36363b),
                code: theme.subtle,
                agent: hex(0xe4e4e7),
                flag: hex(0xf4f4f5),
                flag_ink: hex(0x141416),
                flag_soft: rgba(0, 0, 0, 0.08),
                edge,
                arrow_stroke: hex(0x1f1f22),
                handle_fill: hex(0x1f1f22),
                primary: theme.primary,
                on_primary: theme.on_primary,
                overlay: theme.overlay,
                focus: theme.focus,
                tab_bg: rgba(255, 255, 255, 0.06),
                sheet_radius: theme.radius_lg + px(4.),
                paper_radius: theme.radius_lg,
                tab_radius: (theme.radius - px(1.)).max(px(0.)),
                code_radius: (theme.radius_lg - px(4.)).max(px(0.)),
                pop_radius: (theme.radius_lg - px(2.)).max(px(0.)),
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
                tab_shadow,
                flag_shadow,
            }
        } else {
            Self {
                dark,
                card: hex(0xffffff),
                paper: theme.surface,
                tray: theme.subtle,
                ink: hex(0x171717),
                text: theme.ink,
                muted: theme.muted,
                line: hex(0xececec),
                grid: theme.border,
                stroke: theme.border,
                chip: theme.subtle,
                shimmer: hex(0xf0f0f0),
                shine: hex(0xfafafa),
                code: theme.subtle,
                agent: hex(0x1f1f22),
                flag: hex(0x141416),
                flag_ink: hex(0xffffff),
                flag_soft: rgba(255, 255, 255, 0.14),
                edge,
                arrow_stroke: hex(0xffffff),
                handle_fill: hex(0xffffff),
                primary: theme.primary,
                on_primary: theme.on_primary,
                overlay: theme.overlay,
                focus: theme.focus,
                tab_bg: rgba(0, 0, 0, 0.05),
                sheet_radius: theme.radius_lg + px(4.),
                paper_radius: theme.radius_lg,
                tab_radius: (theme.radius - px(1.)).max(px(0.)),
                code_radius: (theme.radius_lg - px(4.)).max(px(0.)),
                pop_radius: (theme.radius_lg - px(2.)).max(px(0.)),
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
                tab_shadow,
                flag_shadow,
            }
        }
    }

    pub fn tone_colors(&self, tone: TableCellTone) -> (Hsla, Hsla) {
        if self.dark {
            match tone {
                TableCellTone::Gray => (rgba(255, 255, 255, 0.08), hex(0xa1a1a6)),
                TableCellTone::Blue => (hex(0x162b3f), hex(0x8bcbfe)),
                TableCellTone::Green => (hex(0x123020), hex(0x5fc88a)),
                TableCellTone::Amber => (hex(0x3a2610), hex(0xffb35c)),
            }
        } else {
            match tone {
                TableCellTone::Gray => (rgba(0, 0, 0, 0.05), hex(0x6b6b6b)),
                TableCellTone::Blue => (hex(0xeaf6ff), hex(0x0190fe)),
                TableCellTone::Green => (hex(0xe6f6ed), hex(0x1e8a4f)),
                TableCellTone::Amber => (hex(0xfff1e0), hex(0xb25e00)),
            }
        }
    }
}

pub(crate) fn color_key(c: Hsla) -> [u8; 4] {
    let r = c.to_rgb();
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [ch(r.r), ch(r.g), ch(r.b), ch(r.a)]
}

pub(crate) fn contrast_on(bg: Hsla) -> Hsla {
    let r = bg.to_rgb();
    let lum = 0.2126 * r.r + 0.7152 * r.g + 0.0722 * r.b;
    if lum > 0.62 {
        hex(0x141416)
    } else {
        hex(0xffffff)
    }
}

/// Rounded multiplayer pointer arrow in `viewBox="-2.186 -0.256 18.514 22.277"`
/// (rendered at 19×23 logical px, tip aligned to `(0, 0)` when placed at `(-2.3, -0.6)`).
const POINTER_ARROW_PATH: &str = "M 0.45 1.15 C 0.45 0.35 1.35 -0.05 1.98 0.48 L 14.35 11.45 C 15.05 12.08 14.68 13.22 13.75 13.34 L 7.82 14.08 C 7.35 14.14 6.92 14.38 6.62 14.75 L 2.88 19.35 C 2.28 20.08 1.08 19.68 1.04 18.74 L 0.45 1.15 Z";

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

fn pm_to_render_image(pm: &[[f32; 4]], w: u32, h: u32) -> Arc<RenderImage> {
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
    let img = RgbaImage::from_raw(w, h, bgra).expect("valid cursor sprite buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

/// Rasterizes the 19×23 pointer arrow at 2× (`38×46`) with rounded stroke halo + fill.
pub(crate) fn rasterize_pointer_arrow(fill: Hsla, stroke: Hsla) -> Arc<RenderImage> {
    const W: u32 = 38;
    const H: u32 = 46;
    let sx = W as f32 / 18.514;
    let sy = H as f32 / 22.277;
    let dx = 2.186 * sx;
    let dy = 0.256 * sy;
    let xform = Transform::scale(sx, sy).then(&Transform::translation(dx, dy));

    let cmds = parse_svg_path(POINTER_ARROW_PATH);
    let n = (W * H) as usize;
    let mut pm = vec![[0.0f32; 4]; n];
    let mut mask = vec![0u8; n];

    // Subtle shadow offset underneath
    let shadow_xform = Transform::scale(sx, sy).then(&Transform::translation(dx, dy + 1.8));
    Mask::new(cmds.as_slice())
        .size(W, H)
        .origin(Origin::TopLeft)
        .transform(Some(shadow_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);
    let f_rgba = fill.to_rgb();
    let s_rgba = stroke.to_rgb();
    let shadow_a = 0.16 * f_rgba.a;
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], [0.0, 0.0, 0.0], (cov as f32 / 255.0) * shadow_a);
        }
    }

    // 1.4px outer stroke halo (2.8 viewBox width centered -> 1.4px outward around fill)
    mask.fill(0);
    let mut st = Stroke::new(2.8);
    st.join(Join::Round).cap(Cap::Round);
    Mask::new(cmds.as_slice())
        .size(W, H)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(Style::Stroke(st))
        .render_into(&mut mask, None);
    let s_rgb = [s_rgba.r, s_rgba.g, s_rgba.b];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], s_rgb, (cov as f32 / 255.0) * s_rgba.a);
        }
    }

    // Agent-colored interior fill
    mask.fill(0);
    Mask::new(cmds.as_slice())
        .size(W, H)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);
    let f_rgb = [f_rgba.r, f_rgba.g, f_rgba.b];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], f_rgb, (cov as f32 / 255.0) * f_rgba.a);
        }
    }

    pm_to_render_image(&pm, W, H)
}

/// Paints the active 2px conic-gradient arc (`transparent 0..60deg -> color 360deg`)
/// around a circular agent face.
pub(crate) fn paint_conic_ring(
    bounds: Bounds<Pixels>,
    color: Hsla,
    spin_angle: f32,
    window: &mut Window,
) {
    let center = bounds.center();
    let sw = px(2.0);
    let r = (bounds.size.width * 0.5 - px(1.0)).max(px(1.0));
    const SEGS: usize = 36;
    let start_deg = 60.0f32.to_radians();
    let span = TAU - start_deg;
    let step = span / SEGS as f32;
    let radii = point(r, r);

    for i in 0..SEGS {
        let t = (i as f32 + 0.5) / SEGS as f32;
        let a0 = -FRAC_PI_2 + spin_angle + start_deg + i as f32 * step;
        let a1 = a0 + step + 0.02;
        let p0 = point(center.x + r * a0.cos(), center.y + r * a0.sin());
        let p1 = point(center.x + r * a1.cos(), center.y + r * a1.sin());
        let mut pb = PathBuilder::stroke(sw);
        pb.move_to(p0);
        pb.arc_to(radii, px(0.), false, true, p1);
        if let Ok(path) = pb.build() {
            window.paint_path(path, color.opacity(t));
        }
    }
}

/// Paints a loading image block with a smooth horizontal shimmer sweep.
pub(crate) fn paint_shimmer_rect(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    base: Hsla,
    shine: Hsla,
    phase: f32,
    window: &mut Window,
) {
    window.paint_quad(quad(
        bounds,
        Corners::all(radius),
        base,
        Edges::all(px(0.)),
        Hsla::transparent_black(),
        BorderStyle::Solid,
    ));
    let w = f32::from(bounds.size.width);
    let band_w = w * 0.55;
    let center = f32::from(bounds.left()) + w * (-0.35 + 1.7 * phase);
    let s = center - band_w * 0.5;
    let m = center;
    let e = center + band_w * 0.5;
    let transparent = Hsla { a: 0.0, ..shine };

    window.with_content_mask(Some(ContentMask { bounds }), |win| {
        let b1 = Bounds::new(
            point(px(s), bounds.top()),
            size(px(m - s), bounds.size.height),
        );
        win.paint_quad(quad(
            b1,
            Corners::all(px(0.)),
            linear_gradient(
                100.,
                linear_color_stop(transparent, 0.),
                linear_color_stop(shine, 1.),
            ),
            Edges::all(px(0.)),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
        let b2 = Bounds::new(
            point(px(m), bounds.top()),
            size(px(e - m), bounds.size.height),
        );
        win.paint_quad(quad(
            b2,
            Corners::all(px(0.)),
            linear_gradient(
                100.,
                linear_color_stop(shine, 0.),
                linear_color_stop(transparent, 1.),
            ),
            Edges::all(px(0.)),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
    });
}

/// Paints the 3-stop horizontal gradient bottom edge (`#f06db5 -> #b98af0 55% -> #4fb0fe`)
/// along the lower 1.5px rim of a cursor flag pill.
pub(crate) fn paint_flag_edge_gradient(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    edge: [Hsla; 3],
    opacity: f32,
    window: &mut Window,
) {
    let strip_h = px(2.0);
    let band = Bounds::from_corners(
        point(bounds.left(), bounds.bottom() - strip_h),
        bounds.bottom_right(),
    );
    let mid_x = bounds.left() + bounds.size.width * 0.55;
    let left_mask = Bounds::from_corners(band.origin, point(mid_x, band.bottom()));
    let right_mask = Bounds::from_corners(point(mid_x, band.top()), band.bottom_right());

    let c0 = edge[0].opacity(opacity);
    let c1 = edge[1].opacity(opacity);
    let c2 = edge[2].opacity(opacity);

    // Paint the rounded outer box clipped to the bottom 2px left/right halves so
    // the gradient follows the 10px rounded bottom corners cleanly.
    window.with_content_mask(Some(ContentMask { bounds: left_mask }), |win| {
        win.paint_quad(quad(
            bounds,
            Corners::all(radius),
            linear_gradient(90., linear_color_stop(c0, 0.), linear_color_stop(c1, 0.55)),
            Edges::all(px(0.)),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
    });
    window.with_content_mask(Some(ContentMask { bounds: right_mask }), |win| {
        win.paint_quad(quad(
            bounds,
            Corners::all(radius),
            linear_gradient(90., linear_color_stop(c1, 0.55), linear_color_stop(c2, 1.)),
            Edges::all(px(0.)),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
    });
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

/// 16×16 document outline icon shown at the left of `.ui-acu__bar`.
pub(crate) fn icon_doc(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.35 / 16.0);

            let mut page = PathBuilder::stroke(sw);
            page.move_to(p(4.0, 2.0));
            page.line_to(p(9.6, 2.0));
            page.line_to(p(12.8, 5.2));
            page.line_to(p(12.8, 13.5));
            page.line_to(p(4.0, 13.5));
            page.close();
            if let Ok(path) = page.build() {
                window.paint_path(path, color);
            }

            let mut fold = PathBuilder::stroke(sw);
            fold.move_to(p(9.4, 2.0));
            fold.line_to(p(9.4, 5.4));
            fold.line_to(p(12.8, 5.4));
            if let Ok(path) = fold.build() {
                window.paint_path(path, color);
            }

            for (y, x2) in [(8.4, 10.6), (10.8, 9.2)] {
                let mut ln = PathBuilder::stroke(sw);
                ln.move_to(p(6.0, y));
                ln.line_to(p(x2, y));
                if let Ok(path) = ln.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

/// 14×14 `+` icon for table's `Add row` footer button.
pub(crate) fn icon_plus(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.5 / 14.0);
            let mut h = PathBuilder::stroke(sw);
            h.move_to(p(3.0, 7.0));
            h.line_to(p(11.0, 7.0));
            if let Ok(path) = h.build() {
                window.paint_path(path, color);
            }
            let mut v = PathBuilder::stroke(sw);
            v.move_to(p(7.0, 3.0));
            v.line_to(p(7.0, 11.0));
            if let Ok(path) = v.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

/// 14×14 check icon for the comment resolve button.
pub(crate) fn icon_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 14.0));
            pb.move_to(p(3.0, 7.3));
            pb.line_to(p(5.8, 10.1));
            pb.line_to(p(11.2, 4.2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

/// Paints a built-in [`CursorAgentIcon`] into `bounds` (16×16 coordinate grid).
pub(crate) fn paint_agent_icon(
    icon: CursorAgentIcon,
    b: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let p = |x: f32, y: f32| p_box(b, 16., x, y);
    let sw = b.size.width * (1.45 / 16.0);

    match icon {
        CursorAgentIcon::Spark => {
            let mut pb = PathBuilder::fill();
            pb.move_to(p(8.0, 1.5));
            pb.cubic_bezier_to(p(14.5, 8.0), p(8.5, 5.8), p(10.2, 7.5));
            pb.cubic_bezier_to(p(8.0, 14.5), p(10.2, 8.5), p(8.5, 10.2));
            pb.cubic_bezier_to(p(1.5, 8.0), p(7.5, 10.2), p(5.8, 8.5));
            pb.cubic_bezier_to(p(8.0, 1.5), p(5.8, 7.5), p(7.5, 5.8));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        CursorAgentIcon::Pen => {
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(11.5, 2.5));
            pb.line_to(p(13.5, 4.5));
            pb.line_to(p(5.5, 12.5));
            pb.line_to(p(2.5, 13.5));
            pb.line_to(p(3.5, 10.5));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        CursorAgentIcon::Code => {
            let mut left = PathBuilder::stroke(sw);
            left.move_to(p(5.5, 4.5));
            left.line_to(p(2.0, 8.0));
            left.line_to(p(5.5, 11.5));
            if let Ok(path) = left.build() {
                window.paint_path(path, color);
            }
            let mut right = PathBuilder::stroke(sw);
            right.move_to(p(10.5, 4.5));
            right.line_to(p(14.0, 8.0));
            right.line_to(p(10.5, 11.5));
            if let Ok(path) = right.build() {
                window.paint_path(path, color);
            }
        }
        CursorAgentIcon::Image => {
            let frame = Bounds::from_corners(p(2.0, 2.5), p(14.0, 13.5));
            window.paint_quad(quad(
                frame,
                Corners::all(b.size.width * (2.0 / 16.0)),
                Hsla::transparent_black(),
                Edges::all(sw),
                color,
                BorderStyle::Solid,
            ));
            let mut mtn = PathBuilder::stroke(sw);
            mtn.move_to(p(2.6, 11.4));
            mtn.line_to(p(6.0, 8.0));
            mtn.line_to(p(9.0, 11.0));
            mtn.line_to(p(11.0, 9.0));
            mtn.line_to(p(13.4, 11.4));
            if let Ok(path) = mtn.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(10.5, 5.6), b.size.width * (1.0 / 16.0), color, window);
        }
        CursorAgentIcon::Table => {
            let frame = Bounds::from_corners(p(2.0, 2.5), p(14.0, 13.5));
            window.paint_quad(quad(
                frame,
                Corners::all(b.size.width * (2.0 / 16.0)),
                Hsla::transparent_black(),
                Edges::all(sw),
                color,
                BorderStyle::Solid,
            ));
            let mut h = PathBuilder::stroke(sw);
            h.move_to(p(2.0, 6.5));
            h.line_to(p(14.0, 6.5));
            if let Ok(path) = h.build() {
                window.paint_path(path, color);
            }
            let mut v = PathBuilder::stroke(sw);
            v.move_to(p(6.5, 6.5));
            v.line_to(p(6.5, 13.5));
            if let Ok(path) = v.build() {
                window.paint_path(path, color);
            }
        }
        CursorAgentIcon::Comment => {
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(3.0, 3.2));
            pb.line_to(p(13.0, 3.2));
            pb.line_to(p(13.8, 4.0));
            pb.line_to(p(13.8, 10.2));
            pb.line_to(p(13.0, 11.0));
            pb.line_to(p(6.5, 11.0));
            pb.line_to(p(3.5, 13.5));
            pb.line_to(p(3.5, 11.0));
            pb.line_to(p(2.2, 10.2));
            pb.line_to(p(2.2, 4.0));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// Crisp 320×200 geometric architecture diagram matching the inline SVG data URI
/// used by `tools/reference/adapters/agent-cursors.jsx` (`"preset:diagram"`).
#[doc(hidden)]
pub fn sample_diagram_image() -> ImageSource {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let render_img = IMG
        .get_or_init(|| {
            const W: u32 = 320;
            const H: u32 = 200;
            let mut pm = vec![[0.0f32; 4]; (W * H) as usize];

            let fill_rrect =
                |buf: &mut [[f32; 4]], x0: f32, y0: f32, rw: f32, rh: f32, r: f32, col: Hsla| {
                    let c = col.to_rgb();
                    let rgb = [c.r, c.g, c.b];
                    let min_x = (x0.floor() as i32).max(0) as u32;
                    let max_x = ((x0 + rw).ceil() as i32).min(W as i32) as u32;
                    let min_y = (y0.floor() as i32).max(0) as u32;
                    let max_y = ((y0 + rh).ceil() as i32).min(H as i32) as u32;
                    let cx = x0 + rw * 0.5;
                    let cy = y0 + rh * 0.5;
                    let hx = rw * 0.5 - r;
                    let hy = rh * 0.5 - r;
                    for y in min_y..max_y {
                        for x in min_x..max_x {
                            let dx = ((x as f32 + 0.5 - cx).abs() - hx).max(0.0);
                            let dy = ((y as f32 + 0.5 - cy).abs() - hy).max(0.0);
                            let dist = (dx * dx + dy * dy).sqrt() - r;
                            let cov = (0.5 - dist).clamp(0.0, 1.0);
                            if cov > 0.0 {
                                over_pm(&mut buf[(y * W + x) as usize], rgb, cov * c.a);
                            }
                        }
                    }
                };

            let fill_disc = |buf: &mut [[f32; 4]], cx: f32, cy: f32, r: f32, col: Hsla| {
                let c = col.to_rgb();
                let rgb = [c.r, c.g, c.b];
                let min_x = ((cx - r - 1.0).floor() as i32).max(0) as u32;
                let max_x = ((cx + r + 1.0).ceil() as i32).min(W as i32) as u32;
                let min_y = ((cy - r - 1.0).floor() as i32).max(0) as u32;
                let max_y = ((cy + r + 1.0).ceil() as i32).min(H as i32) as u32;
                for y in min_y..max_y {
                    for x in min_x..max_x {
                        let dx = x as f32 + 0.5 - cx;
                        let dy = y as f32 + 0.5 - cy;
                        let dist = (dx * dx + dy * dy).sqrt() - r;
                        let cov = (0.5 - dist).clamp(0.0, 1.0);
                        if cov > 0.0 {
                            over_pm(&mut buf[(y * W + x) as usize], rgb, cov * c.a);
                        }
                    }
                }
            };

            // Canvas backdrop
            fill_rrect(&mut pm, 0., 0., 320., 200., 0., hex(0xeef2f7));

            // Card 1 (left)
            fill_rrect(&mut pm, 21., 35., 86., 130., 11., hex(0xd8e0ec));
            fill_rrect(&mut pm, 22., 36., 84., 128., 10., hex(0xffffff));
            fill_rrect(&mut pm, 34., 52., 46., 8., 4., hex(0x93c5fd));
            fill_rrect(&mut pm, 34., 70., 60., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 34., 84., 48., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 34., 134., 38., 16., 8., hex(0xdbeafe));

            // Card 2 (middle)
            fill_rrect(&mut pm, 117., 23., 86., 154., 11., hex(0xc7d2fe));
            fill_rrect(&mut pm, 118., 24., 84., 152., 10., hex(0xffffff));
            fill_rrect(&mut pm, 130., 40., 52., 8., 4., hex(0xa78bfa));
            fill_rrect(&mut pm, 130., 58., 60., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 130., 72., 54., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 130., 86., 40., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 130., 126., 14., 34., 3., hex(0xc4b5fd));
            fill_rrect(&mut pm, 150., 114., 14., 46., 3., hex(0x818cf8));
            fill_rrect(&mut pm, 170., 134., 14., 26., 3., hex(0x93c5fd));

            // Card 3 (right)
            fill_rrect(&mut pm, 213., 35., 86., 130., 11., hex(0xd8e0ec));
            fill_rrect(&mut pm, 214., 36., 84., 128., 10., hex(0xffffff));
            fill_rrect(&mut pm, 226., 52., 44., 8., 4., hex(0x6ee7b7));
            fill_rrect(&mut pm, 226., 70., 60., 6., 3., hex(0xe2e8f0));
            fill_rrect(&mut pm, 226., 84., 50., 6., 3., hex(0xe2e8f0));
            fill_disc(&mut pm, 234., 142., 8., hex(0xbbf7d0));
            fill_rrect(
                &mut pm,
                248.,
                138.,
                36.,
                8.,
                4.,
                mix(hex(0xe2e8f0), hex(0x6ee7b7), 0.35),
            );

            pm_to_render_image(&pm, W, H)
        })
        .clone();
    ImageSource::Render(render_img)
}
