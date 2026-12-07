use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(900.);
pub(crate) const NARROW_BP: Pixels = px(680.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub surface: Hsla,
    pub overlay: Hsla,
    pub node_card: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub inset: Hsla,
    pub subtle: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_soft_hover: Hsla,
    pub accent_fin_active: Hsla,
    pub good: Hsla,
    pub bad: Hsla,
    pub mark_bg: Hsla,
    pub hover: Hsla,
    pub track: Hsla,
    pub thumb: Hsla,
    pub btn_top: Hsla,
    pub btn_bottom: Hsla,
    pub btn_ring: Hsla,
    pub btn_text: Hsla,
    pub sync_ok: Hsla,
    pub sync_ok_halo: Hsla,
    pub sync_busy: Hsla,
    pub sync_busy_halo: Hsla,
    pub toggle_off: Hsla,
    pub toggle_knob: Hsla,
    pub mark_inset: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub kpi_radius: Pixels,
    pub menu_radius: Pixels,
    pub menu_item_radius: Pixels,
    pub chip_radius: Pixels,
    pub seg_thumb_radius: Pixels,
    pub note_radius: Pixels,
    pub kbd_radius: Pixels,
    pub primary_radius: Pixels,
    pub file_chip_radius: Pixels,
    pub mention_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub chip_shadow: Vec<BoxShadow>,
    pub chip_active_shadow: Vec<BoxShadow>,
    pub kpi_active_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
    pub node_shadow: Vec<BoxShadow>,
    pub node_integration_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let accent = theme.blue;
        let line_strong = if dark {
            rgba(255, 255, 255, 0.14)
        } else {
            hex(0xdcdcdc)
        };
        let ui_shadow = css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }));
        let ring = |color: Hsla, spread: f32| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };

        let chip_shadow = vec![ring(theme.border, 1.), ui_shadow.clone()];
        let chip_active_shadow = vec![ring(accent, 1.), ui_shadow.clone()];
        let kpi_active_shadow = vec![ring(accent, 1.5), ui_shadow];
        let thumb_shadow = vec![
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.08)),
            ring(rgba(0, 0, 0, 0.04), 1.),
        ];
        let node_shadow = vec![ring(line_strong, 1.), ring(theme.surface, 5.)];
        let node_integration_shadow = vec![ring(theme.surface, 5.)];

        Self {
            tray: theme.subtle,
            surface: theme.surface,
            overlay: theme.overlay,
            node_card: if dark { hex(0x232326) } else { hex(0xffffff) },
            line: theme.border,
            line_strong,
            inset: if dark { hex(0x1c1c1f) } else { hex(0xf6f6f6) },
            subtle: theme.subtle,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent,
            accent_soft: mix(Hsla::transparent_black(), accent, 0.10),
            accent_soft_hover: mix(Hsla::transparent_black(), accent, 0.16),
            accent_fin_active: mix(Hsla::transparent_black(), accent, 0.06),
            good: if dark { theme.green } else { theme.success },
            bad: if dark { theme.danger } else { hex(0xc21f78) },
            mark_bg: mix(
                Hsla::transparent_black(),
                theme.blue,
                if dark { 0.28 } else { 0.16 },
            ),
            hover: theme.subtle,
            track: theme.subtle,
            thumb: theme.surface,
            btn_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            btn_bottom: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            btn_ring: if dark {
                rgba(0, 0, 0, 0.6)
            } else {
                hex(0x0d0d0d)
            },
            btn_text: if dark { hex(0x121213) } else { hex(0xffffff) },
            sync_ok: hex(0x29be6d),
            sync_ok_halo: mix(Hsla::transparent_black(), theme.green, 0.16),
            sync_busy: theme.amber,
            sync_busy_halo: mix(Hsla::transparent_black(), theme.amber, 0.18),
            toggle_off: theme.border_strong,
            toggle_knob: if dark { hex(0xededed) } else { hex(0xffffff) },
            mark_inset: if dark {
                rgba(255, 255, 255, 0.1)
            } else {
                rgba(0, 0, 0, 0.08)
            },
            tray_radius: theme.radius_lg + px(8.),
            card_radius: theme.radius_lg + px(4.),
            kpi_radius: theme.radius_lg,
            menu_radius: (theme.radius_lg - px(2.)).max(px(4.)),
            menu_item_radius: theme.radius_sm + px(2.),
            chip_radius: theme.radius,
            seg_thumb_radius: (theme.radius - px(3.)).max(px(2.)),
            note_radius: (theme.radius_lg - px(4.)).max(px(4.)),
            kbd_radius: (theme.radius_sm - px(2.)).max(px(2.)),
            primary_radius: (theme.radius - px(1.)).max(px(3.)),
            file_chip_radius: theme.radius_sm + px(1.),
            mention_radius: (theme.radius_sm - px(1.)).max(px(2.)),
            card_shadow: theme.shadow_card.clone(),
            chip_shadow,
            chip_active_shadow,
            kpi_active_shadow,
            thumb_shadow,
            popover_shadow: theme.shadow_popover.clone(),
            node_shadow,
            node_integration_shadow,
        }
    }
}
