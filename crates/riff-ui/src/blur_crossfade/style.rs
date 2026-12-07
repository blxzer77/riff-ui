//! Timing curves, morph/element enums, and multi-sample Gaussian blur taps
//! for [`super::BlurCrossfade`].

use std::f32::consts::{FRAC_PI_4, TAU};
use std::time::Duration;

use gpui_kit::base::Easing;

pub(crate) const DEFAULT_DURATION: Duration = Duration::from_millis(420);
pub(crate) const DEFAULT_BLUR_PX: f32 = 10.0;
pub(crate) const OUTGOING_DURATION_RATIO: f32 = 0.8;
pub(crate) const OUTGOING_SCALE_END: f32 = 1.02;
pub(crate) const INCOMING_SCALE_START: f32 = 0.98;

/// Which dimensions [`super::BlurCrossfade`] smoothly morphs during a swap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlurCrossfadeMorph {
    /// Block box morphing height from previous to next content (default).
    #[default]
    Height,
    /// Inline-block / max-content box morphing both width and height.
    Both,
    /// Crossfade in place without locking or morphing box dimensions.
    None,
}

/// Semantic wrapper kind matching `as` in riff-uiux `BlurCrossfade`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlurCrossfadeAs {
    #[default]
    Div,
    Span,
}

/// Evaluated layer parameters at a normalized transition progress in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfadeFrame {
    pub busy: bool,
    pub out_opacity: f32,
    pub out_scale: f32,
    pub out_blur: f32,
    pub in_opacity: f32,
    pub in_scale: f32,
    pub in_blur: f32,
    pub morph_t: f32,
}

impl CrossfadeFrame {
    /// Resting frame: incoming at full opacity/scale/sharpness, outgoing gone.
    pub fn resting() -> Self {
        Self {
            busy: false,
            out_opacity: 0.0,
            out_scale: OUTGOING_SCALE_END,
            out_blur: 0.0,
            in_opacity: 1.0,
            in_scale: 1.0,
            in_blur: 0.0,
            morph_t: 1.0,
        }
    }
}

/// Evaluates outgoing/incoming opacity, scale, blur radius, and box morph curve
/// at normalized `progress` (`elapsed / duration`).
pub(crate) fn eval_frame(progress: f32, blur_px: f32, ease: &Easing) -> CrossfadeFrame {
    if !progress.is_finite() || progress >= 1.0 {
        return CrossfadeFrame::resting();
    }
    let p = progress.clamp(0.0, 1.0);
    let blur = blur_px.max(0.0);

    // Outgoing copy fades over 0.8 * duration with CSS `ease-in`:
    // opacity 1 -> 0, scale 1 -> 1.02, blur 0 -> blur.
    let t_out = (p / OUTGOING_DURATION_RATIO).clamp(0.0, 1.0);
    let e_out = Easing::EaseIn.sample(t_out);
    let out_opacity = (1.0 - e_out).clamp(0.0, 1.0);
    let out_scale = 1.0 + (OUTGOING_SCALE_END - 1.0) * e_out;
    let out_blur = blur * e_out;

    // Incoming copy & box morph run over full duration with `--riff-ease`
    // (`cubic-bezier(0.22, 1, 0.36, 1)`): opacity 0 -> 1, scale 0.98 -> 1, blur -> 0.
    let e_in = ease.sample(p);
    let in_opacity = e_in.clamp(0.0, 1.0);
    let in_scale = INCOMING_SCALE_START + (1.0 - INCOMING_SCALE_START) * e_in;
    let in_blur = blur * (1.0 - e_in);

    CrossfadeFrame {
        busy: true,
        out_opacity,
        out_scale,
        out_blur,
        in_opacity,
        in_scale,
        in_blur,
        morph_t: e_in.clamp(0.0, 1.0),
    }
}

/// One offset sample in a multi-sample Gaussian blur approximation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlurSample {
    pub dx: f32,
    pub dy: f32,
    pub weight: f32,
}

/// Generates a compact 13-tap polar Gaussian kernel (center + 4 inner + 8 outer)
/// with weights normalized to `1.0`. Returns a single unit tap when `sigma <= 0.25`.
pub(crate) fn blur_samples(sigma: f32) -> Vec<BlurSample> {
    if !sigma.is_finite() || sigma <= 0.25 {
        return vec![BlurSample {
            dx: 0.0,
            dy: 0.0,
            weight: 1.0,
        }];
    }
    let gauss = |rel: f32| (-0.5 * rel * rel).exp();
    let center_r = 0.275_f32;
    let center_area = center_r * center_r;

    let mut taps = Vec::with_capacity(13);
    taps.push(BlurSample {
        dx: 0.0,
        dy: 0.0,
        weight: center_area * gauss(0.0),
    });

    // Inner ring: 4 taps rotated 45 deg at 0.55 * sigma
    let inner_r = 0.55_f32;
    let inner_area = (0.85_f32 * 0.85 - center_area) / 4.0;
    let inner_w = inner_area * gauss(inner_r);
    for k in 0..4 {
        let angle = FRAC_PI_4 + (k as f32) * (TAU / 4.0);
        taps.push(BlurSample {
            dx: inner_r * sigma * angle.cos(),
            dy: inner_r * sigma * angle.sin(),
            weight: inner_w,
        });
    }

    // Outer ring: 8 taps at 1.15 * sigma
    let outer_r = 1.15_f32;
    let outer_area = (1.55_f32 * 1.55 - 0.85_f32 * 0.85) / 8.0;
    let outer_w = outer_area * gauss(outer_r);
    for k in 0..8 {
        let angle = (k as f32) * (TAU / 8.0);
        taps.push(BlurSample {
            dx: outer_r * sigma * angle.cos(),
            dy: outer_r * sigma * angle.sin(),
            weight: outer_w,
        });
    }

    let total: f32 = taps.iter().map(|t| t.weight).sum();
    for tap in &mut taps {
        tap.weight /= total;
    }
    taps
}
