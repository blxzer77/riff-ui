//! Exact geometry, blob table, SVG paths, palettes, and cycle timeline for
//! [`super::IntegrationFlow`].

use std::f32::consts::TAU;

use gpui_kit::Hsla;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const STAGE_W: f32 = 2400.0;
pub(crate) const STAGE_H: f32 = 1490.0;
pub(crate) const ASPECT_H_OVER_W: f32 = STAGE_H / STAGE_W;

pub(crate) const ART_W: f32 = 1800.0;
pub(crate) const ART_TOP_STAGE: f32 = -55.0;
pub(crate) const ART_TO_STAGE: f32 = 4.0 / 3.0;
pub(crate) const DEFAULT_WIDTH: f32 = 720.0;

pub const DEFAULT_LABEL: &str =
    "Integrations like Slack, Okta and Snowflake sending data into a central data analysis hub";
pub(crate) const DEFAULT_ITEM_TITLE: &str = "API Integration";
pub(crate) const HUB_TITLE: &str = "Data Analysis";
pub(crate) const HUB_SUBTITLE: &str = "Centralized Data Processing";

/* ---------- Coral cloud blobs (in 1800×1200 artboard space) ---------- */

pub(crate) const BLOBS_LEFT: f32 = -886.5361;
pub(crate) const BLOBS_TOP: f32 = -811.2378;
pub(crate) const BLOB_DRIFT_PERIOD_SECS: f32 = 16.0;
pub(crate) const BLOB_RAST_W: u32 = 480;
pub(crate) const BLOB_RAST_H: u32 = 298;

/// Exact 10-stop CSS radial falloff curve sampled at `r = 0.0, 0.1, ..., 1.0`.
const BLOB_FALLOFF: [f32; 11] = [
    1.000, 0.966, 0.867, 0.723, 0.560, 0.403, 0.270, 0.167, 0.095, 0.050, 0.000,
];

#[inline]
pub(crate) fn sample_blob_falloff(r: f32) -> f32 {
    if r >= 1.0 {
        return 0.0;
    }
    if r <= 0.0 {
        return 1.0;
    }
    let f = r * 10.0;
    let idx = (f as usize).min(9);
    let t = f - idx as f32;
    BLOB_FALLOFF[idx] + (BLOB_FALLOFF[idx + 1] - BLOB_FALLOFF[idx]) * t
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BlobSpec {
    pub left: f32,
    pub top: f32,
    pub w: f32,
    pub h: f32,
    pub rot_deg: f32,
    pub dx: f32,
    pub dy: f32,
    pub r1_deg: f32,
    pub delay_s: f32,
    pub o_lo: f32,
    pub o_hi: f32,
    pub fdur_s: f32,
    pub fdelay_s: f32,
    pub rgb: [u8; 3],
    pub peak_a: f32,
    pub hide_in_dark: bool,
}

pub(crate) const BLOBS: [BlobSpec; 14] = [
    // 283
    BlobSpec {
        left: 311.0,
        top: 264.6,
        w: 1931.3,
        h: 2152.1,
        rot_deg: -19.45,
        dx: 237.0,
        dy: -187.0,
        r1_deg: 16.0,
        delay_s: -3.0,
        o_lo: 0.82,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -2.0,
        rgb: [255, 155, 74],
        peak_a: 0.534,
        hide_in_dark: false,
    },
    // 292
    BlobSpec {
        left: 220.8,
        top: 437.4,
        w: 1277.4,
        h: 1421.8,
        rot_deg: -19.45,
        dx: -204.0,
        dy: 253.0,
        r1_deg: -19.0,
        delay_s: -5.0,
        o_lo: 0.80,
        o_hi: 0.98,
        fdur_s: 16.0,
        fdelay_s: -4.0,
        rgb: [255, 155, 74],
        peak_a: 0.835,
        hide_in_dark: false,
    },
    // 291
    BlobSpec {
        left: 1461.9,
        top: 542.4,
        w: 2011.2,
        h: 1925.0,
        rot_deg: -19.45,
        dx: 270.0,
        dy: 204.0,
        r1_deg: 14.0,
        delay_s: -8.0,
        o_lo: 0.84,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -6.0,
        rgb: [255, 155, 74],
        peak_a: 0.465,
        hide_in_dark: false,
    },
    // 287
    BlobSpec {
        left: 194.0,
        top: -179.4,
        w: 1931.3,
        h: 2152.1,
        rot_deg: -19.45,
        dx: -248.0,
        dy: -165.0,
        r1_deg: -15.0,
        delay_s: -6.0,
        o_lo: 0.86,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -3.0,
        rgb: [255, 155, 74],
        peak_a: 0.534,
        hide_in_dark: false,
    },
    // 288
    BlobSpec {
        left: -163.0,
        top: -179.4,
        w: 1931.3,
        h: 2152.1,
        rot_deg: -19.45,
        dx: 187.0,
        dy: 264.0,
        r1_deg: 18.0,
        delay_s: -11.0,
        o_lo: 0.82,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -8.0,
        rgb: [255, 134, 134],
        peak_a: 0.534,
        hide_in_dark: false,
    },
    // 284
    BlobSpec {
        left: 551.0,
        top: -182.4,
        w: 1931.3,
        h: 2152.1,
        rot_deg: -19.45,
        dx: -280.0,
        dy: 182.0,
        r1_deg: -17.0,
        delay_s: -9.0,
        o_lo: 0.84,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -5.0,
        rgb: [255, 98, 98],
        peak_a: 0.534,
        hide_in_dark: false,
    },
    // 289
    BlobSpec {
        left: 737.5,
        top: 384.6,
        w: 1913.4,
        h: 2152.1,
        rot_deg: -39.83,
        dx: 209.0,
        dy: -258.0,
        r1_deg: 20.0,
        delay_s: -2.0,
        o_lo: 0.86,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -7.0,
        rgb: [255, 80, 72],
        peak_a: 0.520,
        hide_in_dark: false,
    },
    // 293 (white highlight blob — hidden in dark mode)
    BlobSpec {
        left: 977.3,
        top: 245.8,
        w: 1913.4,
        h: 2152.1,
        rot_deg: -39.83,
        dx: -226.0,
        dy: 220.0,
        r1_deg: -13.0,
        delay_s: -7.0,
        o_lo: 0.80,
        o_hi: 1.0,
        fdur_s: 8.0,
        fdelay_s: -3.0,
        rgb: [255, 255, 255],
        peak_a: 0.520,
        hide_in_dark: true,
    },
    // 290
    BlobSpec {
        left: 1662.3,
        top: -188.5,
        w: 1790.4,
        h: 2279.7,
        rot_deg: -19.45,
        dx: 258.0,
        dy: -204.0,
        r1_deg: 16.0,
        delay_s: -4.0,
        o_lo: 0.82,
        o_hi: 0.98,
        fdur_s: 16.0,
        fdelay_s: -4.0,
        rgb: [255, 153, 151],
        peak_a: 0.443,
        hide_in_dark: false,
    },
    // 285
    BlobSpec {
        left: 1122.1,
        top: -196.0,
        w: 1876.8,
        h: 2311.5,
        rot_deg: -19.45,
        dx: -182.0,
        dy: -242.0,
        r1_deg: -18.0,
        delay_s: -10.0,
        o_lo: 0.86,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -9.0,
        rgb: [245, 89, 86],
        peak_a: 0.536,
        hide_in_dark: false,
    },
    // 286
    BlobSpec {
        left: 835.8,
        top: -412.0,
        w: 1596.4,
        h: 2186.1,
        rot_deg: -84.58,
        dx: 292.0,
        dy: 165.0,
        r1_deg: 12.0,
        delay_s: -5.0,
        o_lo: 0.84,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -3.0,
        rgb: [245, 89, 86],
        peak_a: 0.766,
        hide_in_dark: false,
    },
    // 294
    BlobSpec {
        left: 144.7,
        top: 959.3,
        w: 1596.4,
        h: 2186.1,
        rot_deg: 37.72,
        dx: -215.0,
        dy: -226.0,
        r1_deg: -21.0,
        delay_s: -7.0,
        o_lo: 0.82,
        o_hi: 1.0,
        fdur_s: 8.0,
        fdelay_s: -6.0,
        rgb: [245, 89, 86],
        peak_a: 0.766,
        hide_in_dark: false,
    },
    // 296
    BlobSpec {
        left: 1553.2,
        top: 914.1,
        w: 1596.4,
        h: 2186.1,
        rot_deg: -63.15,
        dx: 242.0,
        dy: 198.0,
        r1_deg: 14.0,
        delay_s: -12.0,
        o_lo: 0.80,
        o_hi: 0.98,
        fdur_s: 16.0,
        fdelay_s: -11.0,
        rgb: [223, 43, 43],
        peak_a: 0.766,
        hide_in_dark: false,
    },
    // 295
    BlobSpec {
        left: 539.4,
        top: 719.0,
        w: 1596.4,
        h: 2515.3,
        rot_deg: 37.72,
        dx: -264.0,
        dy: 176.0,
        r1_deg: -16.0,
        delay_s: -8.0,
        o_lo: 0.86,
        o_hi: 1.0,
        fdur_s: 16.0,
        fdelay_s: -5.0,
        rgb: [251, 112, 56],
        peak_a: 0.770,
        hide_in_dark: false,
    },
];

/* ---------- Dashed orbit arc, beam link, hub & pills ---------- */

pub(crate) const ORBIT_LEFT: f32 = 1100.25;
pub(crate) const ORBIT_TOP: f32 = -178.5;
pub(crate) const ORBIT_W: f32 = 1519.5;
pub(crate) const ORBIT_H: f32 = 1557.75;
pub(crate) const ORBIT_STROKE_W: f32 = 4.5;
pub(crate) const ORBIT_DASH: f32 = 15.0;
pub(crate) const ORBIT_GAP: f32 = 15.0;
pub(crate) const ORBIT_FADE_RADIUS: f32 = 650.0;

pub(crate) const LINK_LEFT: f32 = 779.639;
pub(crate) const LINK_TOP: f32 = 597.0;
pub(crate) const LINK_W: f32 = 240.361;
pub(crate) const LINK_H: f32 = 3.0;
pub(crate) const LINK_STATIC_X: f32 = 45.0;
pub(crate) const LINK_BEAM_W: f32 = 150.0;

pub(crate) const HUB_LEFT: f32 = 137.0;
pub(crate) const HUB_TOP: f32 = 520.6797;
pub(crate) const PILL_H: f32 = 158.639;
pub(crate) const BADGE_SIZE: f32 = 118.639;
pub(crate) const BADGE_ICON_SIZE: f32 = 60.0;

pub(crate) const HUB_PAD_L: f32 = 60.0;
pub(crate) const HUB_PAD_R: f32 = 20.0;
pub(crate) const HUB_GAP: f32 = 20.0;
pub(crate) const HUB_LABEL_W: f32 = 424.0;
pub(crate) const HUB_W: f32 = HUB_PAD_L + HUB_LABEL_W + HUB_GAP + BADGE_SIZE + HUB_PAD_R;

pub(crate) const PILL_BASE_LEFT: f32 = 1020.0;
pub(crate) const PILL_BASE_TOP: f32 = 520.6797;
pub(crate) const PILL_PAD_L: f32 = 20.0;
pub(crate) const PILL_PAD_R: f32 = 80.0;
pub(crate) const PILL_GAP: f32 = 20.0;
pub(crate) const PILL_LABEL_W: f32 = 254.0;
pub(crate) const PILL_W: f32 = PILL_PAD_L + BADGE_SIZE + PILL_GAP + PILL_LABEL_W + PILL_PAD_R;

pub(crate) const TITLE_FS: f32 = 37.0;
pub(crate) const TITLE_LH: f32 = 40.0;
pub(crate) const SUB_FS: f32 = 33.5;
pub(crate) const SUB_LH: f32 = 36.0;

pub(crate) const FADE_BOTTOM_STAGE: f32 = -12.0;
pub(crate) const FADE_H_STAGE: f32 = 612.0;

/// Seven orbital phase slots `(dx, dy, opacity)` in 1800×1200 artboard pixels.
pub(crate) const PHASES: [(f32, f32, f32); 7] = [
    (480.0, -845.68, 0.0),
    (240.0, -562.68, 1.0),
    (80.0, -279.68, 1.0),
    (0.0, 0.0, 1.0),
    (80.0, 279.32, 1.0),
    (240.0, 558.32, 1.0),
    (480.0, 838.32, 0.0),
];

/* ---------- Cycle state machine ---------- */

pub(crate) const INITIAL_DELAY_MS: f32 = 700.0;
pub(crate) const CHARGE_OUT_MS: f32 = 620.0;
pub(crate) const BEAM_SWEEP_MS: f32 = 1100.0;
pub(crate) const ROTATE_STEP_MS: f32 = 900.0;
pub(crate) const PAUSE_MS: f32 = 1220.0;
pub(crate) const CYCLE_TOTAL_MS: f32 = CHARGE_OUT_MS + BEAM_SWEEP_MS + ROTATE_STEP_MS + PAUSE_MS;

#[inline]
pub(crate) fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CycleFrame {
    pub step: usize,
    pub rotate_u: f32,
    pub pill_charge: f32,
    pub beam_u: Option<f32>,
    pub static_beam: bool,
    pub hub_charge: f32,
}

/// Evaluates the continuous deterministic animation state at `elapsed_ms`.
///
/// At `elapsed_ms == 0.0` (when `frozen` is true, or before `700ms`), returns
/// the exact initial resting frame (`step = 0`, no charge glow, no beam).
pub(crate) fn evaluate_cycle(elapsed_ms: f32, reduced_motion: bool, frozen: bool) -> CycleFrame {
    if reduced_motion && !frozen {
        return CycleFrame {
            step: 0,
            rotate_u: 0.0,
            pill_charge: 0.0,
            beam_u: None,
            static_beam: true,
            hub_charge: 0.0,
        };
    }

    if elapsed_ms < INITIAL_DELAY_MS {
        return CycleFrame {
            step: 0,
            rotate_u: 0.0,
            pill_charge: 0.0,
            beam_u: None,
            static_beam: false,
            hub_charge: 0.0,
        };
    }

    let cycle_t = elapsed_ms - INITIAL_DELAY_MS;
    let step = (cycle_t / CYCLE_TOTAL_MS).floor() as usize;
    let local = cycle_t.rem_euclid(CYCLE_TOTAL_MS);

    let t_beam_end = CHARGE_OUT_MS + BEAM_SWEEP_MS;
    let t_rotate_end = t_beam_end + ROTATE_STEP_MS;

    if local < CHARGE_OUT_MS {
        let u = (local / CHARGE_OUT_MS).clamp(0.0, 1.0);
        let pill_charge = (u * std::f32::consts::FRAC_PI_2).sin();
        CycleFrame {
            step,
            rotate_u: 0.0,
            pill_charge,
            beam_u: None,
            static_beam: false,
            hub_charge: 0.0,
        }
    } else if local < t_beam_end {
        let u = ((local - CHARGE_OUT_MS) / BEAM_SWEEP_MS).clamp(0.0, 1.0);
        let pill_charge = (1.0 - (u * 2.2).min(1.0)).powi(2);
        let hub_charge = if u > 0.30 {
            let hu = ((u - 0.30) / 0.70).clamp(0.0, 1.0);
            (hu * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        CycleFrame {
            step,
            rotate_u: 0.0,
            pill_charge,
            beam_u: Some(u),
            static_beam: false,
            hub_charge,
        }
    } else if local < t_rotate_end {
        let u = ((local - t_beam_end) / ROTATE_STEP_MS).clamp(0.0, 1.0);
        let hub_charge = (1.0 - (u * 3.5).min(1.0)).powi(2) * 0.25;
        CycleFrame {
            step,
            rotate_u: ease_in_out_cubic(u),
            pill_charge: 0.0,
            beam_u: None,
            static_beam: false,
            hub_charge,
        }
    } else {
        CycleFrame {
            step: step + 1,
            rotate_u: 0.0,
            pill_charge: 0.0,
            beam_u: None,
            static_beam: false,
            hub_charge: 0.0,
        }
    }
}

/// Maps orbital phase slot `phase` (`0..6`) at rotation step `step` into the
/// item slice of length `count` (`>= 1`).
///
/// At `step == 0`: phase 1 → item 0, phase 2 → item 1, phase 3 (center) → item 2,
/// phase 4 → item 3, phase 5 → item 4.
#[inline]
pub(crate) fn item_index_for_slot(phase: usize, step: usize, count: usize) -> usize {
    let n = count.max(1) as isize;
    (phase as isize - 1 - step as isize).rem_euclid(n) as usize
}

/// Evaluates blob drift `(dx, dy, rot_rad)` and opacity at elapsed time `t_secs`.
#[inline]
pub(crate) fn blob_kinematics(blob: &BlobSpec, t_secs: f32) -> (f32, f32, f32, f32) {
    let p_drift = ((t_secs - blob.delay_s) / BLOB_DRIFT_PERIOD_SECS).rem_euclid(1.0);
    let w_drift = 0.5 - 0.5 * (p_drift * TAU).cos();
    let dx = blob.dx * w_drift;
    let dy = blob.dy * w_drift;
    let rot_rad = (blob.rot_deg + blob.r1_deg * w_drift).to_radians();

    let p_op = ((t_secs - blob.fdelay_s) / blob.fdur_s).rem_euclid(1.0);
    let w_op = 0.5 - 0.5 * (p_op * TAU).cos();
    let op = blob.o_lo + (blob.o_hi - blob.o_lo) * w_op;
    (dx, dy, rot_rad, op)
}

/* ---------- Built-in integration icons ---------- */

/// Built-in vector brand icon for [`super::IntegrationFlowItem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntegrationFlowIcon {
    Okta,
    Snowflake,
    Slack,
    ClickUp,
    Zendesk,
    GitHub,
    Notion,
    HubSpot,
    Stripe,
    Linear,
}

impl IntegrationFlowIcon {
    pub fn id(self) -> &'static str {
        match self {
            Self::Okta => "okta",
            Self::Snowflake => "snowflake",
            Self::Slack => "slack",
            Self::ClickUp => "clickup",
            Self::Zendesk => "zendesk",
            Self::GitHub => "github",
            Self::Notion => "notion",
            Self::HubSpot => "hubspot",
            Self::Stripe => "stripe",
            Self::Linear => "linear",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "okta" => Some(Self::Okta),
            "snowflake" => Some(Self::Snowflake),
            "slack" => Some(Self::Slack),
            "clickup" => Some(Self::ClickUp),
            "zendesk" => Some(Self::Zendesk),
            "github" => Some(Self::GitHub),
            "notion" => Some(Self::Notion),
            "hubspot" => Some(Self::HubSpot),
            "stripe" => Some(Self::Stripe),
            "linear" => Some(Self::Linear),
            _ => None,
        }
    }

    pub fn default_mono(self) -> bool {
        matches!(
            self,
            Self::Okta | Self::Zendesk | Self::GitHub | Self::Notion
        )
    }
}

pub(crate) const OKTA_PATH: &str = "M12 0C5.389 0 0 5.35 0 12s5.35 12 12 12 12-5.35 12-12S18.611 0 12 0zm0 18c-3.325 0-6-2.675-6-6s2.675-6 6-6 6 2.675 6 6-2.675 6-6 6z";

pub(crate) const ZENDESK_PATHS: [&str; 4] = [
    "M0 3.5H11.1A5.55 5.55 0 0 1 0 3.5Z",
    "M11.1 9.07V20.5H0L11.1 9.07Z",
    "M12.9 14.93V3.5H24L12.9 14.93Z",
    "M24 20.5H12.9A5.55 5.55 0 0 1 24 20.5Z",
];

pub(crate) const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

pub(crate) const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

pub(crate) const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

pub(crate) const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

pub(crate) const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";

pub(crate) const CLICKUP_BOTTOM_PATH: &str = "M2 18.439l3.69-2.828c1.961 2.56 4.044 3.739 6.363 3.739 2.307 0 4.33-1.166 6.203-3.704L22 18.405C19.298 22.065 15.941 24 12.053 24 8.178 24 4.788 22.078 2 18.439Z";
pub(crate) const CLICKUP_TOP_PATH: &str =
    "M12.04 6.15l-6.568 5.66-3.036-3.52L12.055 0l9.543 8.296-3.05 3.509L12.04 6.15Z";

pub(crate) const SLACK_VB_W: f32 = 49.883;
pub(crate) const SLACK_VB_H: f32 = 49.877;

#[inline]
const fn rgb_u8(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub(crate) const SLACK_BLUE: [f32; 3] = rgb_u8(0x36, 0xC5, 0xF0);
pub(crate) const SLACK_GREEN: [f32; 3] = rgb_u8(0x2E, 0xB6, 0x7D);
pub(crate) const SLACK_RED: [f32; 3] = rgb_u8(0xE0, 0x1E, 0x5A);
pub(crate) const SLACK_YELLOW: [f32; 3] = rgb_u8(0xEC, 0xB2, 0x2E);
pub(crate) const SNOWFLAKE_BLUE: [f32; 3] = rgb_u8(0x29, 0xB5, 0xE8);
pub(crate) const HUBSPOT_ORANGE: [f32; 3] = rgb_u8(0xFF, 0x7A, 0x59);
pub(crate) const STRIPE_INDIGO: [f32; 3] = rgb_u8(0x63, 0x5B, 0xFF);
pub(crate) const LINEAR_PURPLE: [f32; 3] = rgb_u8(0x5E, 0x6A, 0xD2);

/* ---------- Theme palette ---------- */

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub bg: Hsla,
    pub fade: Hsla,
    pub orbit: Hsla,
    pub active_card_top: Hsla,
    pub active_card_bot: Hsla,
    pub active_card_border: Hsla,
    pub active_card_shadow: Hsla,
    pub ghost_card_top: Hsla,
    pub ghost_card_bot: Hsla,
    pub ghost_card_border: Hsla,
    pub active_badge_top: Hsla,
    pub active_badge_bot: Hsla,
    pub active_badge_border: Hsla,
    pub active_badge_shadow: Hsla,
    pub ghost_badge_top: Hsla,
    pub ghost_badge_bot: Hsla,
    pub ghost_badge_border: Hsla,
    pub active_title: Hsla,
    pub active_sub: Hsla,
    pub ghost_title: Hsla,
    pub ghost_sub: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                dark: true,
                bg: hex(0x1F1F21),
                fade: hex(0x1F1F21),
                orbit: rgba(255, 217, 204, 0.6),
                active_card_top: rgba(38, 38, 41, 0.86),
                active_card_bot: rgba(38, 38, 41, 0.62),
                active_card_border: rgba(255, 255, 255, 0.08),
                active_card_shadow: rgba(0, 0, 0, 0.28),
                ghost_card_top: rgba(255, 255, 255, 0.10),
                ghost_card_bot: rgba(255, 255, 255, 0.04),
                ghost_card_border: rgba(255, 255, 255, 0.08),
                active_badge_top: rgba(54, 54, 58, 0.94),
                active_badge_bot: rgba(36, 36, 40, 0.84),
                active_badge_border: rgba(255, 255, 255, 0.10),
                active_badge_shadow: rgba(0, 0, 0, 0.28),
                ghost_badge_top: rgba(255, 255, 255, 0.14),
                ghost_badge_bot: rgba(255, 255, 255, 0.06),
                ghost_badge_border: rgba(255, 255, 255, 0.10),
                active_title: rgba(255, 255, 255, 0.92),
                active_sub: rgba(255, 255, 255, 0.50),
                ghost_title: rgba(255, 255, 255, 0.80),
                ghost_sub: rgba(255, 255, 255, 0.40),
            }
        } else {
            Self {
                dark: false,
                bg: hex(0xFFFFFF),
                fade: hex(0xFFFFFF),
                orbit: rgba(255, 255, 255, 0.6),
                active_card_top: rgba(255, 255, 255, 0.80),
                active_card_bot: rgba(255, 255, 255, 0.40),
                active_card_border: rgba(255, 255, 255, 0.10),
                active_card_shadow: rgba(0, 0, 0, 0.06),
                ghost_card_top: rgba(255, 255, 255, 0.16),
                ghost_card_bot: rgba(255, 255, 255, 0.08),
                ghost_card_border: rgba(255, 255, 255, 0.12),
                active_badge_top: rgba(255, 255, 255, 0.96),
                active_badge_bot: rgba(255, 255, 255, 0.72),
                active_badge_border: rgba(255, 255, 255, 0.50),
                active_badge_shadow: rgba(0, 0, 0, 0.06),
                ghost_badge_top: rgba(255, 255, 255, 0.22),
                ghost_badge_bot: rgba(255, 255, 255, 0.10),
                ghost_badge_border: rgba(255, 255, 255, 0.14),
                active_title: rgba(0, 0, 0, 0.80),
                active_sub: rgba(0, 0, 0, 0.40),
                ghost_title: rgba(255, 255, 255, 0.80),
                ghost_sub: rgba(255, 255, 255, 0.40),
            }
        }
    }
}
