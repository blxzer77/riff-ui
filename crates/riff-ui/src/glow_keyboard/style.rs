//! Exact 2200×1200 artboard geometry, 79-key ISO-DE QWERTZ layout, morphing
//! gradient floor parameters, keypress wave curve, and theme palette for
//! [`super::GlowKeyboard`].

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use gpui_kit::Hsla;
use gpui_kit::base::Easing;
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const STAGE_W: f32 = 2200.0;
pub(crate) const STAGE_H: f32 = 1200.0;
pub(crate) const ASPECT_H_OVER_W: f32 = STAGE_H / STAGE_W;
pub(crate) const DEFAULT_WIDTH: f32 = 720.0;

pub const DEFAULT_LABEL: &str = "AI chat input above a glass keyboard and a moving colour gradient";
pub const DEFAULT_PLACEHOLDER: &str = "Ask AI anything...";
pub const DEFAULT_PROMPTS: [&str; 3] = [
    "Find a quiet hike near Zermatt",
    "Plan a sunrise climb for Saturday",
    "What should I pack for two days?",
];

/* ---------- Floor morphing, drift & rising keypress waves ---------- */

pub(crate) const FLOOR_CYCLE_MS: f32 = 6000.0;
pub(crate) const WAVE_RISE_MS: f32 = 160.0;
pub(crate) const WAVE_SETTLE_MS: f32 = 1200.0;
pub(crate) const WAVE_TOTAL_MS: f32 = WAVE_RISE_MS + WAVE_SETTLE_MS;
pub(crate) const MAX_WAVES: usize = 14;

pub(crate) const CARET_BLINK_MS: f32 = 1060.0;
pub(crate) const MID_GLOW_PERIOD_MS: f32 = 4000.0;
pub(crate) const HARD_GLOW_PERIOD_MS: f32 = 6000.0;

pub(crate) const DEMO_START_MS: f32 = 1700.0;
pub(crate) const DEMO_KEY_HOLD_MS: f32 = 120.0;
pub(crate) const KEY_PRESS_HOLD_MS: f32 = 150.0;
pub(crate) const FLASH_DURATION_MS: f32 = 420.0;

#[derive(Clone, Copy)]
pub(crate) struct FloorLayerGeom {
    pub v1: (f32, f32),
    pub c: (f32, f32),
    pub l: (f32, f32),
    pub bottom: f32,
    pub r: (f32, f32),
    pub v4: (f32, f32),
    pub v3: (f32, f32),
    pub m2: (f32, f32),
    pub m1: (f32, f32),
    pub v2: (f32, f32),
    pub k: f32,
    pub box_left: f32,
    pub box_top: f32,
    pub box_w: f32,
    pub box_h: f32,
    pub vb_w: f32,
    pub vb_h: f32,
    pub blur_u: f32,
}

pub(crate) const COLOR_GEOM: FloorLayerGeom = FloorLayerGeom {
    v1: (926.8, 565.8),
    c: (302.1, 297.3),
    l: (291.3, 291.3),
    bottom: 1222.8,
    r: (3155.8, 361.3),
    v4: (2493.8, 565.8),
    v3: (2189.3, 565.8),
    m2: (1898.8, 428.8),
    m1: (1510.8, 428.8),
    v2: (1230.8, 565.8),
    k: 1.0,
    box_left: -290.0,
    box_top: 753.0,
    box_w: 2864.5,
    box_h: 931.5,
    vb_w: 3447.1,
    vb_h: 1514.1,
    blur_u: 145.65,
};

pub(crate) const LIGHT_GEOM: FloorLayerGeom = FloorLayerGeom {
    v1: (781.039, 476.815),
    c: (254.588, 250.543),
    l: (245.486, 245.486),
    bottom: 1030.49,
    r: (2659.48, 304.477),
    v4: (2101.59, 476.815),
    v3: (1844.98, 476.815),
    m2: (1600.17, 361.361),
    m1: (1273.19, 361.361),
    v2: (1037.23, 476.815),
    k: 0.8427,
    box_left: -65.0,
    box_top: 922.0,
    box_w: 2414.0,
    box_h: 785.0,
    vb_w: 2904.96,
    vb_h: 1275.97,
    blur_u: 122.74,
};

#[derive(Clone, Copy)]
struct DriftKey {
    t: f32,
    tx_u: f32,
    ty_u: f32,
    sx: f32,
    sy: f32,
}

const COLOR_DRIFT: [DriftKey; 4] = [
    DriftKey {
        t: 0.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
    DriftKey {
        t: 0.33,
        tx_u: -120.0,
        ty_u: -20.0,
        sx: 1.05,
        sy: 1.08,
    },
    DriftKey {
        t: 0.66,
        tx_u: 100.0,
        ty_u: 12.0,
        sx: 0.98,
        sy: 0.96,
    },
    DriftKey {
        t: 1.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
];

const LIGHT_DRIFT: [DriftKey; 4] = [
    DriftKey {
        t: 0.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
    DriftKey {
        t: 0.33,
        tx_u: -100.0,
        ty_u: -10.0,
        sx: 1.03,
        sy: 1.00,
    },
    DriftKey {
        t: 0.66,
        tx_u: 85.0,
        ty_u: 10.0,
        sx: 0.98,
        sy: 0.94,
    },
    DriftKey {
        t: 1.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
];

/// Evaluates the 6s ease-in-out floor drift `(tx_u, ty_u, sx, sy)` in artboard units.
pub(crate) fn sample_drift(elapsed_ms: f32, is_light: bool) -> (f32, f32, f32, f32) {
    let phase = (elapsed_ms / FLOOR_CYCLE_MS).rem_euclid(1.0);
    let keys = if is_light { &LIGHT_DRIFT } else { &COLOR_DRIFT };
    for pair in keys.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if phase <= b.t || b.t >= 1.0 {
            let span = (b.t - a.t).max(1e-5);
            let local = ((phase - a.t) / span).clamp(0.0, 1.0);
            let e = Easing::EaseInOut.sample(local);
            return (
                a.tx_u + (b.tx_u - a.tx_u) * e,
                a.ty_u + (b.ty_u - a.ty_u) * e,
                a.sx + (b.sx - a.sx) * e,
                a.sy + (b.sy - a.sy) * e,
            );
        }
    }
    (0.0, 0.0, 1.0, 1.0)
}

/// Computes the 6s morph angle `t` in radians.
#[inline]
pub(crate) fn morph_angle(elapsed_ms: f32) -> f32 {
    (elapsed_ms / FLOOR_CYCLE_MS).rem_euclid(1.0) * TAU
}

/// Builds the animated floor wave SVG path matching `glow-keyboard.tsx`
/// (`60`/`45` morph amplitudes scaled by `geom.k`).
pub(crate) fn build_wave_path(geom: &FloorLayerGeom, angle: f32) -> String {
    let k = geom.k;
    let dl = 60.0 * angle.sin() * k;
    let dm = -60.0 * (angle + 0.5).sin() * k;
    let dr = 60.0 * (angle + 1.0).sin() * k;
    let dv_l = 45.0 * (angle + FRAC_PI_2 + 0.25).sin() * k;
    let dv_r = 45.0 * (angle - FRAC_PI_2 + 0.75).sin() * k;

    format!(
        "M {v1x:.3} {v1y:.3} C {v1x:.3} {v1y:.3} {cx:.3} {cy:.3} {lx:.3} {ly:.3} \
         V {bot:.3} H {rx:.3} V {ry:.3} L {v4x:.3} {v4y:.3} H {v3x:.3} V {v3y:.3} \
         L {m2x:.3} {m2y:.3} H {m1x:.3} V {m1y:.3} L {v2x:.3} {v2y:.3} H {v1x:.3} V {v1y:.3} Z",
        v1x = geom.v1.0,
        v1y = geom.v1.1 + dv_l,
        cx = geom.c.0,
        cy = geom.c.1 + dl,
        lx = geom.l.0,
        ly = geom.l.1 + dl,
        bot = geom.bottom,
        rx = geom.r.0,
        ry = geom.r.1 + dr,
        v4x = geom.v4.0,
        v4y = geom.v4.1 + dv_r,
        v3x = geom.v3.0,
        v3y = geom.v3.1 + dv_r,
        m2x = geom.m2.0,
        m2y = geom.m2.1 + dm,
        m1x = geom.m1.0,
        m1y = geom.m1.1 + dm,
        v2x = geom.v2.0,
        v2y = geom.v2.1 + dv_l,
    )
}

/// Evaluates the keypress wave rise curve `ee(dt_ms)`:
/// `160ms` sine rise followed by `1200ms` cosine settle.
#[inline]
pub(crate) fn wave_rise(dt_ms: f32) -> Option<f32> {
    if dt_ms < 0.0 || dt_ms >= WAVE_TOTAL_MS {
        return None;
    }
    if dt_ms < WAVE_RISE_MS {
        Some((FRAC_PI_2 * dt_ms / WAVE_RISE_MS).sin())
    } else {
        Some(0.5 * (1.0 + (PI * (dt_ms - WAVE_RISE_MS) / WAVE_SETTLE_MS).cos()))
    }
}

/// Vertical 3-stop floor gradient `#FF7700 (0%) -> #FF0055 (30.2885%) -> #0073FF (67.3077%)`.
#[inline]
pub(crate) fn sample_crest_gradient(y_svg: f32) -> [f32; 3] {
    const C0: [f32; 3] = [1.0, 119.0 / 255.0, 0.0];
    const C1: [f32; 3] = [1.0, 0.0, 85.0 / 255.0];
    const C2: [f32; 3] = [0.0, 115.0 / 255.0, 1.0];
    const S1: f32 = 0.302885;
    const S2: f32 = 0.673077;

    let t = ((y_svg - 423.3) / (894.3 - 423.3)).clamp(0.0, 1.0);
    if t <= S1 {
        let f = (t / S1).clamp(0.0, 1.0);
        [
            C0[0] + (C1[0] - C0[0]) * f,
            C0[1] + (C1[1] - C0[1]) * f,
            C0[2] + (C1[2] - C0[2]) * f,
        ]
    } else if t <= S2 {
        let f = ((t - S1) / (S2 - S1)).clamp(0.0, 1.0);
        [
            C1[0] + (C2[0] - C1[0]) * f,
            C1[1] + (C2[1] - C1[1]) * f,
            C1[2] + (C2[2] - C1[2]) * f,
        ]
    } else {
        C2
    }
}

/* ---------- Composer & keyboard geometry (in 2200×1200 artboard units) ---------- */

pub(crate) const COMPOSER_LEFT: f32 = 576.99;
pub(crate) const COMPOSER_TOP: f32 = 230.0;
pub(crate) const COMPOSER_W: f32 = 1046.09;
pub(crate) const COMPOSER_H: f32 = 152.94;
pub(crate) const COMPOSER_BORDER: f32 = 1.37;
pub(crate) const COMPOSER_PAD: f32 = 27.31;
pub(crate) const COMPOSER_GAP: f32 = 20.59;
pub(crate) const ORB_SIZE: f32 = 95.59;
pub(crate) const CARET_W: f32 = 2.73;
pub(crate) const CARET_H: f32 = 60.08;
pub(crate) const INPUT_FS: f32 = 46.43;

/// Tightly cropped glow canvas surrounding the composer (`420..1780 × 70..540`).
pub(crate) const GLOW_BOX_LEFT: f32 = 420.0;
pub(crate) const GLOW_BOX_TOP: f32 = 70.0;
pub(crate) const GLOW_BOX_W: f32 = 1360.0;
pub(crate) const GLOW_BOX_H: f32 = 470.0;

pub(crate) const BOARD_LEFT: f32 = 312.5;
pub(crate) const BOARD_TOP: f32 = 440.0;
pub(crate) const BOARD_W: f32 = 1575.0;
pub(crate) const BOARD_H: f32 = 634.0;
pub(crate) const BOARD_BORDER: f32 = 1.5;
pub(crate) const BOARD_RADIUS: f32 = 52.0;

pub(crate) const KEY_DOWN_DY: f32 = 3.0;
pub(crate) const KEY_DOWN_SCALE: f32 = 0.90;
pub(crate) const TOUCHID_DIAM: f32 = 30.0;
pub(crate) const TOUCHID_BORDER: f32 = 2.0;

/* ---------- 79-key ISO-DE QWERTZ layout ---------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyKind {
    Normal,
    Mod,
    ModSm,
    FKey,
    TouchId,
    ModEnter,
    Space,
    ModArrow,
    ModArrowHalf,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeySpec {
    pub id: &'static str,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: KeyKind,
}

impl KeySpec {
    pub const fn radius(self) -> f32 {
        match self.kind {
            KeyKind::FKey | KeyKind::TouchId => 14.0,
            KeyKind::ModArrowHalf => 12.0,
            _ => 20.0,
        }
    }

    pub const fn font_size(self) -> f32 {
        match self.kind {
            KeyKind::Normal | KeyKind::Space => 44.0,
            KeyKind::Mod | KeyKind::ModEnter => 36.0,
            KeyKind::ModSm => 26.0,
            KeyKind::FKey | KeyKind::ModArrowHalf | KeyKind::TouchId => 22.0,
            KeyKind::ModArrow => 28.0,
        }
    }

    /// Horizontal center normalized across the keyboard width (`0.0..=1.0`).
    #[inline]
    pub fn norm_x(self) -> f32 {
        ((self.x + self.w * 0.5) / BOARD_W).clamp(0.0, 1.0)
    }
}

const fn k(
    id: &'static str,
    label: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    kind: KeyKind,
) -> KeySpec {
    KeySpec {
        id,
        label,
        x,
        y,
        w,
        h,
        kind,
    }
}

/// Complete 79-key ISO-DE QWERTZ glass keyboard specification.
pub(crate) const KEYS: [KeySpec; 79] = [
    // Row 0 (y = 24, h = 56): esc, F1..F12, TouchID (14 keys)
    k("Escape", "esc", 24.0, 24.0, 149.0, 56.0, KeyKind::ModSm),
    k("F1", "F1", 183.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F2", "F2", 289.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F3", "F3", 395.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F4", "F4", 501.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F5", "F5", 607.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F6", "F6", 713.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F7", "F7", 819.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F8", "F8", 925.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F9", "F9", 1031.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F10", "F10", 1137.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F11", "F11", 1243.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("F12", "F12", 1349.0, 24.0, 96.0, 56.0, KeyKind::FKey),
    k("TouchId", "", 1455.0, 24.0, 96.0, 56.0, KeyKind::TouchId),
    // Row 1 (y = 90, h = 96): ^ 1..0 ß ´ ⌫ (14 keys)
    k("^", "^", 24.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("1", "1", 130.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("2", "2", 236.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("3", "3", 342.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("4", "4", 448.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("5", "5", 554.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("6", "6", 660.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("7", "7", 766.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("8", "8", 872.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("9", "9", 978.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("0", "0", 1084.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("ß", "ß", 1190.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("´", "´", 1296.0, 90.0, 96.0, 96.0, KeyKind::Normal),
    k("Backspace", "⌫", 1402.0, 90.0, 149.0, 96.0, KeyKind::Mod),
    // Row 2 (y = 196, h = 96): ⇥ q..p ü + ↩ (14 keys, Enter h = 202)
    k("Tab", "⇥", 24.0, 196.0, 149.0, 96.0, KeyKind::Mod),
    k("q", "q", 183.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("w", "w", 289.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("e", "e", 395.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("r", "r", 501.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("t", "t", 607.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("z", "z", 713.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("u", "u", 819.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("i", "i", 925.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("o", "o", 1031.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("p", "p", 1137.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("ü", "ü", 1243.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("+", "+", 1349.0, 196.0, 96.0, 96.0, KeyKind::Normal),
    k("Enter", "↩", 1455.0, 196.0, 96.0, 202.0, KeyKind::ModEnter),
    // Row 3 (y = 302, h = 96): ⇪ a..l ö ä # (13 keys)
    k("CapsLock", "⇪", 24.0, 302.0, 149.0, 96.0, KeyKind::Mod),
    k("a", "a", 183.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("s", "s", 289.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("d", "d", 395.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("f", "f", 501.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("g", "g", 607.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("h", "h", 713.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("j", "j", 819.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("k", "k", 925.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("l", "l", 1031.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("ö", "ö", 1137.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("ä", "ä", 1243.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    k("#", "#", 1349.0, 302.0, 96.0, 96.0, KeyKind::Normal),
    // Row 4 (y = 408, h = 96): ⇧ < y..m , . - ⇧ (13 keys)
    k("ShiftLeft", "⇧", 24.0, 408.0, 122.5, 96.0, KeyKind::Mod),
    k("<", "<", 156.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("y", "y", 262.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("x", "x", 368.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("c", "c", 474.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("v", "v", 580.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("b", "b", 686.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("n", "n", 792.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("m", "m", 898.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k(",", ",", 1004.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k(".", ".", 1110.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("-", "-", 1216.5, 408.0, 96.0, 96.0, KeyKind::Normal),
    k("ShiftRight", "⇧", 1322.5, 408.0, 228.5, 96.0, KeyKind::Mod),
    // Row 5 (y = 514, h = 96): fn ⌃ ⌥ ⌘ Space ⌘ ⌥ ← ↑↓ → (11 keys)
    k("Fn", "fn", 24.0, 514.0, 96.0, 96.0, KeyKind::ModSm),
    k("ControlLeft", "⌃", 130.0, 514.0, 96.0, 96.0, KeyKind::Mod),
    k("AltLeft", "⌥", 236.0, 514.0, 96.0, 96.0, KeyKind::Mod),
    k("MetaLeft", "⌘", 342.0, 514.0, 122.5, 96.0, KeyKind::Mod),
    k("Space", "", 474.5, 514.0, 520.0, 96.0, KeyKind::Space),
    k("MetaRight", "⌘", 1004.5, 514.0, 122.5, 96.0, KeyKind::Mod),
    k("AltRight", "⌥", 1137.0, 514.0, 96.0, 96.0, KeyKind::Mod),
    k(
        "ArrowLeft",
        "←",
        1243.0,
        514.0,
        96.0,
        96.0,
        KeyKind::ModArrow,
    ),
    k(
        "ArrowUp",
        "↑",
        1349.0,
        514.0,
        96.0,
        45.5,
        KeyKind::ModArrowHalf,
    ),
    k(
        "ArrowDown",
        "↓",
        1349.0,
        564.5,
        96.0,
        45.5,
        KeyKind::ModArrowHalf,
    ),
    k(
        "ArrowRight",
        "→",
        1455.0,
        514.0,
        96.0,
        96.0,
        KeyKind::ModArrow,
    ),
];

/// Looks up a key index by exact `id` or case-insensitive `id` / `label`.
pub(crate) fn find_key_index(token: &str) -> Option<usize> {
    if let Some(idx) = KEYS.iter().position(|k| k.id == token) {
        return Some(idx);
    }
    let low = token.to_lowercase();
    KEYS.iter().position(|k| {
        k.id.to_lowercase() == low || (!k.label.is_empty() && k.label.to_lowercase() == low)
    })
}

/// Maps a typed character to the keycap indices that should depress on the ISO-DE board.
pub(crate) fn keys_for_char(ch: char) -> SmallVec<[usize; 2]> {
    let mut out = SmallVec::new();
    match ch {
        ' ' => {
            if let Some(i) = find_key_index("Space") {
                out.push(i);
            }
        }
        '\n' | '\r' => {
            if let Some(i) = find_key_index("Enter") {
                out.push(i);
            }
        }
        '?' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index("ß") {
                out.push(i);
            }
        }
        '!' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index("1") {
                out.push(i);
            }
        }
        ':' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index(".") {
                out.push(i);
            }
        }
        ';' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index(",") {
                out.push(i);
            }
        }
        '_' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index("-") {
                out.push(i);
            }
        }
        '>' => {
            if let Some(s) = find_key_index("ShiftLeft") {
                out.push(s);
            }
            if let Some(i) = find_key_index("<") {
                out.push(i);
            }
        }
        other => {
            if other.is_uppercase()
                && let Some(s) = find_key_index("ShiftLeft")
            {
                out.push(s);
            }
            let low: String = other.to_lowercase().collect();
            if let Some(i) = find_key_index(&low) {
                out.push(i);
            }
        }
    }
    out
}

/* ---------- Theme tokens ---------- */

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub bg: Hsla,
    pub composer_bg: Hsla,
    pub composer_border: Hsla,
    pub caret: Hsla,
    pub text: Hsla,
    pub placeholder: Hsla,
    pub board_bg: Hsla,
    pub board_border: Hsla,
    pub board_inner: Hsla,
    pub board_shadow: Hsla,
    pub key_bg: Hsla,
    pub key_border: Hsla,
    pub key_shadow: Hsla,
    pub key_text: Hsla,
    pub key_down_bg: Hsla,
    pub key_down_border: Hsla,
    pub key_down_text: Hsla,
    pub touchid: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                dark: true,
                bg: hex(0x111113),
                composer_bg: rgba(24, 24, 27, 0.88),
                composer_border: rgba(255, 255, 255, 0.14),
                caret: rgba(255, 255, 255, 0.30),
                text: hex(0xE4E4E7),
                placeholder: hex(0x737378),
                board_bg: rgba(14, 14, 16, 0.50),
                board_border: rgba(255, 255, 255, 0.08),
                board_inner: rgba(255, 255, 255, 0.03),
                board_shadow: rgba(0, 0, 0, 0.50),
                key_bg: rgba(32, 32, 35, 0.86),
                key_border: rgba(255, 255, 255, 0.08),
                key_shadow: rgba(0, 0, 0, 0.60),
                key_text: rgba(235, 235, 245, 0.60),
                key_down_bg: rgba(56, 56, 62, 0.97),
                key_down_border: rgba(255, 255, 255, 0.14),
                key_down_text: rgba(255, 255, 255, 0.95),
                touchid: rgba(235, 235, 245, 0.22),
            }
        } else {
            Self {
                dark: false,
                bg: hex(0xFAFAFA),
                composer_bg: rgba(255, 255, 255, 0.90),
                composer_border: hex(0xFFFFFF),
                caret: rgba(175, 175, 175, 0.40),
                text: hex(0x676767),
                placeholder: hex(0xAFAFAF),
                board_bg: rgba(255, 255, 255, 0.16),
                board_border: rgba(255, 255, 255, 0.55),
                board_inner: rgba(255, 255, 255, 0.50),
                board_shadow: rgba(0, 0, 0, 0.05),
                key_bg: rgba(255, 255, 255, 0.72),
                key_border: rgba(255, 255, 255, 0.60),
                key_shadow: rgba(0, 0, 0, 0.05),
                key_text: rgba(20, 20, 30, 0.50),
                key_down_bg: rgba(206, 206, 214, 0.97),
                key_down_border: rgba(255, 255, 255, 0.40),
                key_down_text: rgba(20, 20, 30, 0.90),
                touchid: rgba(20, 20, 30, 0.25),
            }
        }
    }
}
