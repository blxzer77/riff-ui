//! Geometry, typing/send/spread/hold/reset choreography, blurred gradient halo,
//! dashed connector curves, and 5 brand tool marks for riff-uiux `AgentTeam`.

use std::sync::{Arc, OnceLock};

use gpui_kit::base::Easing;
use gpui_kit::{
    BorderStyle, Bounds, BoxShadow, Corners, Edges, Hsla, PathBuilder, Pixels, RenderImage, Window,
    point, px, quad, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, paint_circle, paint_rounded, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const VIEW_W: f32 = 600.0;
pub(crate) const VIEW_H: f32 = 400.0;
pub(crate) const DEFAULT_PROMPT: &str = "Build a team to work my inbound pipeline";

pub(crate) const TYPE_MS_PER_CHAR: f32 = 22.0;
pub(crate) const SEND_MS: f32 = 420.0;
pub(crate) const SPREAD_MS: f32 = 700.0;
pub(crate) const STAGGER_MS: f32 = 160.0;
pub(crate) const HOLD_MS: f32 = 2600.0;
pub(crate) const RESET_MS: f32 = 600.0;

pub(crate) const AGENT_XS: [f32; 3] = [102.0, 300.0, 498.0];
pub(crate) const AGENT_TOP: f32 = 196.0;
pub(crate) const NODE_SIZE: f32 = 84.0;
pub(crate) const NODE_PAD: f32 = 5.0;

/// Tool brand icon shown in overlapping circles inside each member's role pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentTool {
    LinkedIn,
    HubSpot,
    Slack,
    Gmail,
    Salesforce,
}

impl AgentTool {
    pub const ALL: [Self; 5] = [
        Self::LinkedIn,
        Self::HubSpot,
        Self::Slack,
        Self::Gmail,
        Self::Salesforce,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::LinkedIn => "linkedin",
            Self::HubSpot => "hubspot",
            Self::Slack => "slack",
            Self::Gmail => "gmail",
            Self::Salesforce => "salesforce",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "linkedin" => Some(Self::LinkedIn),
            "hubspot" => Some(Self::HubSpot),
            "slack" => Some(Self::Slack),
            "gmail" => Some(Self::Gmail),
            "salesforce" => Some(Self::Salesforce),
            _ => None,
        }
    }
}

/// High-level choreography stage of [`crate::agent_team::AgentTeam`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentTeamPhase {
    Typing,
    Sent,
    Team,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub surface: Hsla,
    pub ink: Hsla,
    pub ring: Hsla,
    pub send_bg: Hsla,
    pub dot_border: Hsla,
    pub dot_fill: Hsla,
    pub dot_halo: Hsla,
    pub tool_bg: Hsla,
    pub tool_ring: Hsla,
    pub fallback_bg: Hsla,
    pub fallback_ink: Hsla,
    pub dark: bool,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                surface: hex(0x232326),
                ink: hex(0xededed),
                ring: rgba(255, 255, 255, 0.08),
                send_bg: hex(0x2f6bff),
                dot_border: hex(0x24392c),
                dot_fill: hex(0x3fd17a),
                dot_halo: rgba(63, 209, 122, 0.12),
                tool_bg: hex(0xf4f4f5),
                tool_ring: rgba(255, 255, 255, 0.12),
                fallback_bg: hex(0x2e2e32),
                fallback_ink: hex(0xa1a1a6),
                dark,
            }
        } else {
            Self {
                surface: hex(0xffffff),
                ink: hex(0x171717),
                ring: rgba(10, 10, 10, 0.06),
                send_bg: hex(0x2f6bff),
                dot_border: hex(0xe2f6e9),
                dot_fill: hex(0x34c46a),
                dot_halo: rgba(52, 196, 106, 0.10),
                tool_bg: hex(0xffffff),
                tool_ring: hex(0xe5e5e5),
                fallback_bg: hex(0xefeff2),
                fallback_ink: hex(0x525252),
                dark,
            }
        }
    }

    pub fn node_shadows(&self, u: f32) -> Vec<BoxShadow> {
        let (a1, a2) = if self.dark {
            (0.40, 0.30)
        } else {
            (0.07, 0.05)
        };
        vec![
            css_shadow(10.0 * u, 24.0 * u, 0.0, rgba(0, 0, 0, a1)),
            css_shadow(2.0 * u, 5.0 * u, 0.0, rgba(0, 0, 0, a2)),
            BoxShadow {
                color: self.ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.0 * u),
                inset: true,
            },
        ]
    }

    pub fn role_shadows(&self, u: f32) -> Vec<BoxShadow> {
        let (a1, a2) = if self.dark {
            (0.35, 0.25)
        } else {
            (0.06, 0.04)
        };
        vec![
            css_shadow(6.0 * u, 16.0 * u, 0.0, rgba(0, 0, 0, a1)),
            css_shadow(1.0 * u, 3.0 * u, 0.0, rgba(0, 0, 0, a2)),
            BoxShadow {
                color: self.ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.0 * u),
                inset: true,
            },
        ]
    }

    pub fn tool_shadows(&self, u: f32) -> Vec<BoxShadow> {
        let a = if self.dark { 0.28 } else { 0.08 };
        vec![
            css_shadow(1.0 * u, 3.0 * u, 0.0, rgba(0, 0, 0, a)),
            BoxShadow {
                color: self.tool_ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.0 * u),
                inset: true,
            },
        ]
    }
}

/// Instantaneous animated state of the prompt, halo, lines, and 3 agents.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoreographyFrame {
    #[cfg_attr(not(test), allow(dead_code))]
    pub phase: AgentTeamPhase,
    pub typed_chars: usize,
    pub show_caret: bool,
    pub halo_opacity: f32,
    pub lines_opacity: f32,
    pub agent_opacities: [f32; 3],
    pub agent_y_offsets: [f32; 3],
    pub dot_scales: [f32; 3],
}

pub(crate) fn sample_choreography(
    prompt_chars: usize,
    elapsed_ms: f32,
    settled: bool,
) -> ChoreographyFrame {
    if settled {
        return ChoreographyFrame {
            phase: AgentTeamPhase::Team,
            typed_chars: prompt_chars,
            show_caret: true,
            halo_opacity: 1.0,
            lines_opacity: 1.0,
            agent_opacities: [1.0; 3],
            agent_y_offsets: [0.0; 3],
            dot_scales: [1.0; 3],
        };
    }

    let type_end = (prompt_chars as f32) * TYPE_MS_PER_CHAR;
    let send_end = type_end + SEND_MS;
    let spread_end = send_end + SPREAD_MS + STAGGER_MS * 2.0;
    let hold_end = spread_end + HOLD_MS;
    let total = (hold_end + RESET_MS).max(1.0);
    let t = elapsed_ms.rem_euclid(total);

    if t < type_end {
        let typed = ((t / TYPE_MS_PER_CHAR).floor() as usize).min(prompt_chars);
        let blink_on = ((t / 530.0).floor() as u32).is_multiple_of(2);
        return ChoreographyFrame {
            phase: AgentTeamPhase::Typing,
            typed_chars: typed,
            show_caret: blink_on,
            halo_opacity: 0.0,
            lines_opacity: 0.0,
            agent_opacities: [0.0; 3],
            agent_y_offsets: [12.0; 3],
            dot_scales: [0.0; 3],
        };
    }

    if t < send_end {
        let f = Easing::EaseInOut.sample(((t - type_end) / SEND_MS).clamp(0.0, 1.0));
        return ChoreographyFrame {
            phase: AgentTeamPhase::Sent,
            typed_chars: prompt_chars,
            show_caret: false,
            halo_opacity: f,
            lines_opacity: (f * 0.6).clamp(0.0, 1.0),
            agent_opacities: [0.0; 3],
            agent_y_offsets: [12.0; 3],
            dot_scales: [0.0; 3],
        };
    }

    if t < hold_end {
        let elapsed_spread = t - send_end;
        let lines_f = Easing::EaseInOut.sample((elapsed_spread / 360.0).clamp(0.0, 1.0));
        let mut opacities = [0.0f32; 3];
        let mut offsets = [12.0f32; 3];
        let mut dots = [0.0f32; 3];
        for i in 0..3 {
            let start = i as f32 * STAGGER_MS;
            let a = Easing::EaseOut.sample(((elapsed_spread - start) / 420.0).clamp(0.0, 1.0));
            opacities[i] = a;
            offsets[i] = (1.0 - a) * 12.0;
            let dot_t = ((elapsed_spread - start - 260.0) / 220.0).clamp(0.0, 1.0);
            dots[i] = if dot_t <= 0.0 {
                0.0
            } else if dot_t <= 0.65 {
                1.18 * Easing::EaseOut.sample(dot_t / 0.65)
            } else {
                1.18 - 0.18 * Easing::EaseInOut.sample((dot_t - 0.65) / 0.35)
            };
        }
        return ChoreographyFrame {
            phase: AgentTeamPhase::Team,
            typed_chars: prompt_chars,
            show_caret: true,
            halo_opacity: 1.0,
            lines_opacity: (0.6 + 0.4 * lines_f).clamp(0.0, 1.0),
            agent_opacities: opacities,
            agent_y_offsets: offsets,
            dot_scales: dots,
        };
    }

    let fade = 1.0 - Easing::EaseInOut.sample(((t - hold_end) / RESET_MS).clamp(0.0, 1.0));
    ChoreographyFrame {
        phase: AgentTeamPhase::Team,
        typed_chars: prompt_chars,
        show_caret: false,
        halo_opacity: fade,
        lines_opacity: fade,
        agent_opacities: [fade; 3],
        agent_y_offsets: [0.0; 3],
        dot_scales: [fade; 3],
    }
}

fn pm_to_render_image(pm: &[[f32; 4]], w: u32, h: u32) -> Arc<RenderImage> {
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let idx = i * 4;
        bgra[idx] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(w, h, bgra).expect("exact BGRA agent-team buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn gaussian_blur_pm(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    let rad = (sigma * 3.0).ceil() as usize;
    let ksize = rad * 2 + 1;
    let mut kernel = vec![0.0f32; ksize];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut ksum = 0.0f32;
    for (i, slot) in kernel.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        ksum += v;
    }
    for v in &mut kernel {
        *v /= ksum;
    }

    let mut horiz = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = src[row + x + k - rad];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            horiz[row + x] = acc;
        }
    }

    let mut out = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = horiz[(y + k - rad) * w + x];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

/// Cached blurred gradient halo behind the prompt pill (`top=52u, w=400u, h=68u`,
/// Gaussian blur `22u`).
pub(crate) fn halo_image(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let w = 300usize;
        let h = 200usize;
        let scale = 0.5f32; // 300×200 covers 600×400
        let left = 100.0 * scale;
        let top = 52.0 * scale;
        let pw = 400.0 * scale;
        let ph = 68.0 * scale;
        let pr = ph * 0.5;

        let (c0, c1, alpha) = if dark {
            (
                [244.0 / 255.0, 114.0 / 255.0, 182.0 / 255.0],
                [167.0 / 255.0, 139.0 / 255.0, 250.0 / 255.0],
                0.16f32,
            )
        } else {
            (
                [221.0 / 255.0, 6.0 / 255.0, 116.0 / 255.0],
                [94.0 / 255.0, 62.0 / 255.0, 224.0 / 255.0],
                0.18f32,
            )
        };

        let cx = left + pw * 0.5;
        let cy = top + ph * 0.5;
        let hx = pw * 0.5 - pr;
        let hy = ph * 0.5 - pr;

        let mut raw = vec![[0.0f32; 4]; w * h];
        for y in 0..h {
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - hy;
            let row = y * w;
            for x in 0..w {
                let px_f = x as f32 + 0.5;
                let qx = (px_f - cx).abs() - hx;
                let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - pr;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let t = ((px_f - left) / pw).clamp(0.0, 1.0);
                    let r = c0[0] + (c1[0] - c0[0]) * t;
                    let g = c0[1] + (c1[1] - c0[1]) * t;
                    let b = c0[2] + (c1[2] - c0[2]) * t;
                    let a = alpha * cov;
                    raw[row + x] = [r * a, g * a, b * a, a];
                }
            }
        }

        let blurred = gaussian_blur_pm(&raw, w, h, 22.0 * scale);
        pm_to_render_image(&blurred, w as u32, h as u32)
    })
    .clone()
}

/// Cached 2× (`1200×800`) dashed connector lines connecting the prompt pill to
/// the three agent avatar nodes (`stroke-width: 2.4`, `stroke-dasharray: 6 7.23`,
/// `stroke-linecap: round`).
pub(crate) fn lines_image(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let w = 1200usize;
        let h = 800usize;
        let scale = 2.0f32;
        let half_w = 1.2f32 * scale; // stroke-width 2.4u -> radius 1.2u
        let dash_len = 6.0f32;
        let period = 6.0f32 + 7.23f32;

        // Dense polyline samples for each of the 3 SVG curves in 600×400 design units.
        let mut polylines: Vec<Vec<(f32, f32)>> = Vec::with_capacity(3);
        let sample_cubic = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
            let steps = 256usize;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let u = 1.0 - t;
                let x = u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0;
                let y = u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1;
                pts.push((x, y));
            }
            pts
        };
        polylines.push(sample_cubic(
            (300.0, 110.0),
            (300.0, 162.0),
            (102.0, 152.0),
            (102.0, 196.0),
        ));
        polylines.push(vec![(300.0, 110.0), (300.0, 196.0)]);
        polylines.push(sample_cubic(
            (300.0, 110.0),
            (300.0, 162.0),
            (498.0, 152.0),
            (498.0, 196.0),
        ));

        // Slice each polyline by arc length into `[start..end]` dash segments.
        let mut dashes: Vec<Vec<(f32, f32)>> = Vec::new();
        for poly in &polylines {
            let mut cum = vec![0.0f32; poly.len()];
            for i in 1..poly.len() {
                let dx = poly[i].0 - poly[i - 1].0;
                let dy = poly[i].1 - poly[i - 1].1;
                cum[i] = cum[i - 1] + dx.hypot(dy);
            }
            let total = *cum.last().unwrap_or(&0.0);
            let eval_at = |s: f32| -> (f32, f32) {
                let s = s.clamp(0.0, total);
                let idx = cum.partition_point(|&v| v < s).saturating_sub(1);
                let next = (idx + 1).min(poly.len() - 1);
                let span = (cum[next] - cum[idx]).max(1e-6);
                let frac = ((s - cum[idx]) / span).clamp(0.0, 1.0);
                (
                    poly[idx].0 + (poly[next].0 - poly[idx].0) * frac,
                    poly[idx].1 + (poly[next].1 - poly[idx].1) * frac,
                )
            };
            let mut pos = 0.0f32;
            while pos < total {
                let end = (pos + dash_len).min(total);
                let mut seg = Vec::new();
                let sub = 8usize;
                for k in 0..=sub {
                    let s = pos + (end - pos) * (k as f32 / sub as f32);
                    let (x, y) = eval_at(s);
                    seg.push((x * scale, y * scale));
                }
                dashes.push(seg);
                pos += period;
            }
        }

        // Rasterize crisp anti-aliased round-capped SDF for each dash segment.
        let mut cov_buf = vec![0.0f32; w * h];
        let pad = half_w + 1.5;
        for dash in &dashes {
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for &(x, y) in dash {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
            let x0 = ((min_x - pad).floor().max(0.0) as usize).min(w - 1);
            let x1 = ((max_x + pad).ceil().max(0.0) as usize).min(w - 1);
            let y0 = ((min_y - pad).floor().max(0.0) as usize).min(h - 1);
            let y1 = ((max_y + pad).ceil().max(0.0) as usize).min(h - 1);

            for y in y0..=y1 {
                let py = y as f32 + 0.5;
                let row = y * w;
                for x in x0..=x1 {
                    let px_f = x as f32 + 0.5;
                    let mut best_d2 = f32::INFINITY;
                    for pair in dash.windows(2) {
                        let (ax, ay) = pair[0];
                        let (bx, by) = pair[1];
                        let abx = bx - ax;
                        let aby = by - ay;
                        let len2 = abx * abx + aby * aby;
                        let t = if len2 > 1e-6 {
                            (((px_f - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let dx = px_f - (ax + abx * t);
                        let dy = py - (ay + aby * t);
                        best_d2 = best_d2.min(dx * dx + dy * dy);
                    }
                    let dist = best_d2.sqrt() - half_w;
                    let c = (0.5 - dist).clamp(0.0, 1.0);
                    if c > cov_buf[row + x] {
                        cov_buf[row + x] = c;
                    }
                }
            }
        }

        let (rgb, base_a) = if dark {
            ([1.0f32, 1.0, 1.0], 0.14f32)
        } else {
            (
                [
                    0xe4 as f32 / 255.0,
                    0xe7 as f32 / 255.0,
                    0xec as f32 / 255.0,
                ],
                1.0f32,
            )
        };

        let mut pm = vec![[0.0f32; 4]; w * h];
        for (dst, &cov) in pm.iter_mut().zip(cov_buf.iter()) {
            if cov > 0.0 {
                let a = cov * base_a;
                *dst = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            }
        }
        pm_to_render_image(&pm, w as u32, h as u32)
    })
    .clone()
}

/// Paints the white up-arrow inside the send button (`M12 18.5v-13M6.5 11 12 5.5l5.5 5.5`).
pub(crate) fn paint_send_arrow(b: Bounds<Pixels>, window: &mut Window) {
    let pt = |x: f32, y: f32| {
        point(
            b.origin.x + b.size.width * (x / 24.0),
            b.origin.y + b.size.height * (y / 24.0),
        )
    };
    let sw = b.size.width * (2.2 / 24.0);
    let white = hex(0xffffff);

    let mut stem = PathBuilder::stroke(sw);
    stem.move_to(pt(12.0, 18.5));
    stem.line_to(pt(12.0, 5.5));
    if let Ok(p) = stem.build() {
        window.paint_path(p, white);
    }

    let mut head = PathBuilder::stroke(sw);
    head.move_to(pt(6.5, 11.0));
    head.line_to(pt(12.0, 5.5));
    head.line_to(pt(17.5, 11.0));
    if let Ok(p) = head.build() {
        window.paint_path(p, white);
    }
}

/// Paints one of the 5 brand tool icons inside `b` (`14u × 14u`).
pub(crate) fn paint_tool_icon(
    tool: AgentTool,
    b: Bounds<Pixels>,
    tool_bg: Hsla,
    window: &mut Window,
) {
    let w = b.size.width;
    let h = b.size.height;
    let pt = |x: f32, y: f32| point(b.origin.x + w * (x / 24.0), b.origin.y + h * (y / 24.0));
    let r24 = |v: f32| w * (v / 24.0);

    match tool {
        AgentTool::LinkedIn => {
            let blue = hex(0x0a66c2);
            let white = hex(0xffffff);
            paint_rounded(
                Bounds::new(pt(1.5, 1.5), size(r24(21.0), r24(21.0))),
                r24(3.6),
                blue,
                window,
            );
            // "i" dot & stem
            paint_circle(pt(7.2, 7.2), r24(1.45), white, window);
            paint_rounded(
                Bounds::new(pt(5.9, 10.2), size(r24(2.6), r24(8.3))),
                r24(0.5),
                white,
                window,
            );
            // "n" left stem & arch
            paint_rounded(
                Bounds::new(pt(10.4, 10.2), size(r24(2.5), r24(8.3))),
                r24(0.5),
                white,
                window,
            );
            let mut arch = PathBuilder::stroke(r24(2.4));
            arch.move_to(pt(12.2, 12.6));
            arch.cubic_bezier_to(pt(17.2, 13.4), pt(13.2, 10.4), pt(16.8, 10.4));
            arch.line_to(pt(17.2, 18.2));
            if let Ok(p) = arch.build() {
                window.paint_path(p, white);
            }
        }
        AgentTool::HubSpot => {
            let orange = hex(0xff7a59);
            let mut seg = |x0: f32, y0: f32, x1: f32, y1: f32| {
                let mut pb = PathBuilder::stroke(r24(2.1));
                pb.move_to(pt(x0, y0));
                pb.line_to(pt(x1, y1));
                if let Ok(p) = pb.build() {
                    window.paint_path(p, orange);
                }
            };
            seg(15.8, 4.2, 15.8, 11.8);
            seg(5.4, 5.4, 12.8, 11.4);
            seg(12.6, 15.8, 8.2, 20.0);
            paint_circle(pt(15.8, 3.8), r24(2.2), orange, window);
            paint_circle(pt(5.0, 5.0), r24(2.4), orange, window);
            paint_circle(pt(8.0, 20.2), r24(2.0), orange, window);
            paint_circle(pt(15.8, 13.6), r24(5.2), orange, window);
            paint_circle(pt(15.8, 13.6), r24(2.5), tool_bg, window);
        }
        AgentTool::Slack => {
            let mut pill = |x: f32, y: f32, pw: f32, ph: f32, col: u32| {
                let pb = Bounds::new(
                    point(b.origin.x + w * x, b.origin.y + h * y),
                    size(w * pw, h * ph),
                );
                let r = (w * pw).min(h * ph) * 0.5;
                paint_rounded(pb, r, hex(col), window);
            };
            pill(0.03, 0.28, 0.44, 0.20, 0x36c5f0);
            pill(0.27, 0.03, 0.20, 0.20, 0x36c5f0);
            pill(0.53, 0.03, 0.20, 0.44, 0x2eb67d);
            pill(0.77, 0.27, 0.20, 0.20, 0x2eb67d);
            pill(0.27, 0.53, 0.20, 0.44, 0xe01e5a);
            pill(0.03, 0.53, 0.20, 0.20, 0xe01e5a);
            pill(0.53, 0.53, 0.44, 0.20, 0xecb22e);
            pill(0.53, 0.77, 0.20, 0.20, 0xecb22e);
        }
        AgentTool::Gmail => {
            // Official 5-color Gmail M mark (#4285F4, #34A853, #FBBC05, #EA4335, #C5221F)
            let leg_r = r24(1.8);
            // Left blue leg
            window.paint_quad(quad(
                Bounds::new(pt(1.6, 8.2), size(r24(4.8), r24(11.8))),
                Corners {
                    top_left: px(0.),
                    top_right: px(0.),
                    bottom_right: px(0.),
                    bottom_left: leg_r,
                },
                hex(0x4285f4),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
            // Right green leg
            window.paint_quad(quad(
                Bounds::new(pt(17.6, 8.2), size(r24(4.8), r24(11.8))),
                Corners {
                    top_left: px(0.),
                    top_right: px(0.),
                    bottom_right: leg_r,
                    bottom_left: px(0.),
                },
                hex(0x34a853),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
            // Left dark-red shoulder
            paint_circle(pt(4.0, 6.8), r24(2.4), hex(0xc5221f), window);
            // Right yellow shoulder
            paint_circle(pt(20.0, 6.8), r24(2.4), hex(0xfbbc05), window);
            // Center red left diagonal
            let mut left_v = PathBuilder::stroke(r24(4.4));
            left_v.move_to(pt(4.2, 6.9));
            left_v.line_to(pt(12.0, 13.0));
            if let Ok(p) = left_v.build() {
                window.paint_path(p, hex(0xea4335));
            }
            // Center yellow right diagonal
            let mut right_v = PathBuilder::stroke(r24(4.4));
            right_v.move_to(pt(12.0, 13.0));
            right_v.line_to(pt(19.8, 6.9));
            if let Ok(p) = right_v.build() {
                window.paint_path(p, hex(0xfbbc05));
            }
        }
        AgentTool::Salesforce => {
            let cloud = hex(0x00a1e0);
            paint_circle(pt(5.8, 14.0), r24(4.2), cloud, window);
            paint_circle(pt(9.8, 9.6), r24(5.1), cloud, window);
            paint_circle(pt(15.2, 10.6), r24(4.5), cloud, window);
            paint_circle(pt(18.8, 14.2), r24(3.6), cloud, window);
            paint_circle(pt(12.4, 15.0), r24(4.4), cloud, window);
            paint_rounded(
                Bounds::new(pt(5.8, 13.8), size(r24(13.0), r24(4.4))),
                r24(2.0),
                cloud,
                window,
            );
            // Crisp white minimalist wave/wordmark silhouette inside cloud
            let mut mark = PathBuilder::stroke(r24(1.4));
            mark.move_to(pt(7.2, 13.2));
            mark.line_to(pt(16.8, 13.2));
            if let Ok(p) = mark.build() {
                window.paint_path(p, rgba(255, 255, 255, 0.92));
            }
        }
    }
}
