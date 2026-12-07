use std::ops::Range;
use std::sync::Arc;

use gpui_kit::base::Easing;
use gpui_kit::{FontWeight, Hsla, Pixels, RenderImage, ShapedLine, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render as SwashRender, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Format, Vector};

pub(crate) const DEFAULT_STAGGER_MS: f32 = 40.0;
pub(crate) const DEFAULT_DELAY_MS: f32 = 0.0;
pub(crate) const DEFAULT_DURATION_MS: f32 = 700.0;
pub(crate) const RISE_EM: f32 = 0.35;
pub(crate) const BLUR_LIGHT_PX: f32 = 8.0;
pub(crate) const BLUR_DARK_PX: f32 = 6.0;

pub(crate) fn blur_max_px(dark: bool) -> f32 {
    if dark { BLUR_DARK_PX } else { BLUR_LIGHT_PX }
}

/// Timing parameters for [`crate::text_reveal::TextReveal`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionTiming {
    pub delay_ms: f32,
    pub stagger_ms: f32,
    pub duration_ms: f32,
}

/// Per-piece visual state at a point in the reveal curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PieceMotion {
    pub opacity: f32,
    pub rise_px: f32,
    pub blur_px: f32,
}

/// Evaluates opacity, vertical rise (`0.35em`), and Gaussian blur sigma
/// for piece `index` at `elapsed_ms` along `cubic-bezier(0.2, 0.7, 0.2, 1)`.
pub(crate) fn piece_motion(
    index: usize,
    elapsed_ms: f32,
    timing: MotionTiming,
    font_size_px: f32,
    dark: bool,
    reduce_motion: bool,
) -> PieceMotion {
    if reduce_motion || timing.duration_ms <= 0.0 {
        return PieceMotion {
            opacity: 1.0,
            rise_px: 0.0,
            blur_px: 0.0,
        };
    }
    let start = timing.delay_ms + index as f32 * timing.stagger_ms;
    let u = ((elapsed_ms - start) / timing.duration_ms).clamp(0.0, 1.0);
    let ease = Easing::cubic_bezier(0.2, 0.7, 0.2, 1.0).expect("valid cubic bezier");
    let e = ease.sample(u);
    PieceMotion {
        opacity: e,
        rise_px: font_size_px * RISE_EM * (1.0 - e),
        blur_px: blur_max_px(dark) * (1.0 - e),
    }
}

/// Elapsed time (in ms) when the final piece settles to `u = 1.0`.
pub(crate) fn total_duration_ms(piece_count: usize, timing: MotionTiming) -> f32 {
    if piece_count == 0 {
        0.0
    } else {
        timing.delay_ms + (piece_count - 1) as f32 * timing.stagger_ms + timing.duration_ms
    }
}

/// Inputs for rasterizing one Gaussian-blurred piece into a straight-BGRA `RenderImage`.
pub(crate) struct BlurPieceSpec<'a> {
    pub line: &'a ShapedLine,
    pub byte_range: Range<usize>,
    pub font_size: Pixels,
    pub weight: FontWeight,
    pub baseline_rel: Pixels,
    pub color: Hsla,
    pub opacity: f32,
    pub blur_px: f32,
    pub scale_factor: f32,
}

/// Rasterized blurred glyph patch with its CSS-pixel offset & dimensions
/// relative to the word box's top-left corner.
#[derive(Clone)]
pub(crate) struct BlurredPatch {
    pub image: Arc<RenderImage>,
    pub rel_left: Pixels,
    pub rel_top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
}

struct PlacedGlyph {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

/// Rasterizes all glyphs of `spec.line` within `spec.byte_range` using `swash`,
/// blurs their alpha coverage with a separable Gaussian of standard deviation
/// `spec.blur_px * spec.scale_factor` (matching CSS `filter: blur(r)`), and
/// packs a straight-BGRA `RenderImage`.
pub(crate) fn rasterize_blurred_piece(spec: &BlurPieceSpec<'_>) -> Option<BlurredPatch> {
    let sf = spec.scale_factor.max(1.0);
    let font_bytes = crate::inter_font_bytes(spec.weight);
    let font = FontRef::from_index(font_bytes, 0)?;

    let mut ctx = ScaleContext::new();
    let mut scaler = ctx
        .builder(font)
        .size(spec.font_size.as_f32() * sf)
        .hint(true)
        .build();
    let mut glyph_img = SwashImage::new();
    let sources = [Source::Outline];

    let mut placed: Vec<PlacedGlyph> = Vec::new();
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;

    for run in &spec.line.runs {
        for glyph in &run.glyphs {
            if !spec.byte_range.contains(&glyph.index) || glyph.is_emoji {
                continue;
            }
            let gid = u16::try_from(glyph.id.0).unwrap_or(0);
            let gx = glyph.position.x.as_f32() * sf;
            let gy = (spec.baseline_rel + glyph.position.y).as_f32() * sf;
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
            min_x = min_x.min(left);
            min_y = min_y.min(top);
            max_x = max_x.max(left + gw);
            max_y = max_y.max(top + gh);
            placed.push(PlacedGlyph {
                left,
                top,
                width: gw,
                height: gh,
                data: glyph_img.data.clone(),
            });
        }
    }

    if placed.is_empty() || min_x >= max_x || min_y >= max_y {
        return None;
    }

    let sigma_dev = (spec.blur_px * sf).max(0.25);
    let pad = (sigma_dev * 3.0).ceil().max(2.0) as i32;
    let origin_x = min_x - pad;
    let origin_y = min_y - pad;
    let img_w = (max_x - min_x + pad * 2).max(1) as u32;
    let img_h = (max_y - min_y + pad * 2).max(1) as u32;

    let mut alpha = vec![0u8; (img_w * img_h) as usize];
    for g in &placed {
        let off_x = g.left - origin_x;
        let off_y = g.top - origin_y;
        for row in 0..g.height {
            let dy = off_y + row;
            if dy < 0 || dy >= img_h as i32 {
                continue;
            }
            for col in 0..g.width {
                let dx = off_x + col;
                if dx < 0 || dx >= img_w as i32 {
                    continue;
                }
                let src = g.data[(row * g.width + col) as usize];
                if src == 0 {
                    continue;
                }
                let idx = (dy as u32 * img_w + dx as u32) as usize;
                let dst = alpha[idx];
                let combined = 255 - ((255 - u16::from(src)) * (255 - u16::from(dst)) / 255);
                alpha[idx] = combined as u8;
            }
        }
    }

    let blurred = crate::map_render::gaussian_blur_alpha(&alpha, img_w, img_h, sigma_dev);
    let rgba = spec.color.to_rgb();
    let r_u8 = (rgba.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g_u8 = (rgba.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b_u8 = (rgba.b * 255.0).round().clamp(0.0, 255.0) as u8;
    let a_scale = (rgba.a * spec.opacity).clamp(0.0, 1.0);

    let mut bgra = vec![0u8; (img_w * img_h * 4) as usize];
    for (i, &cov) in blurred.iter().enumerate() {
        if cov == 0 {
            continue;
        }
        let out_a = ((cov as f32) * a_scale).round().clamp(0.0, 255.0) as u8;
        if out_a == 0 {
            continue;
        }
        let p = i * 4;
        bgra[p] = b_u8;
        bgra[p + 1] = g_u8;
        bgra[p + 2] = r_u8;
        bgra[p + 3] = out_a;
    }

    let img = RgbaImage::from_raw(img_w, img_h, bgra)?;
    let render_img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
    Some(BlurredPatch {
        image: render_img,
        rel_left: px(origin_x as f32 / sf),
        rel_top: px(origin_y as f32 / sf),
        width: px(img_w as f32 / sf),
        height: px(img_h as f32 / sf),
    })
}
