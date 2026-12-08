//! Shared visual primitives for Agent screen templates (pixel identicon mark,
//! Fieldwork workspace navigation, brand app tiles, model badges, and colors).

use gpui_kit::{
    AnyElement, FontWeight, Hsla, IntoElement, ParentElement as _, Rgba, SharedString, Styled as _,
    div, px, svg,
};

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellGroup, ShellNavItem};

pub(crate) fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

pub(crate) fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

/// Deterministic 3x3 symmetric pixel pattern matching upstream `me(id)`.
pub(crate) fn pixel_bits(id: &str) -> [bool; 9] {
    let mut t: u32 = 0;
    for b in id.bytes() {
        t = t.wrapping_mul(31).wrapping_add(b as u32);
    }
    for step in 0..64u32 {
        let n = (t >> (step % 26)) & 63;
        let mut r = [false; 9];
        let mut count = 0usize;
        for row in 0..3 {
            let side = ((n >> (row * 2)) & 1) != 0;
            let mid = ((n >> (row * 2 + 1)) & 1) != 0;
            r[row * 3] = side;
            r[row * 3 + 1] = mid;
            r[row * 3 + 2] = side;
            if side {
                count += 2;
            }
            if mid {
                count += 1;
            }
        }
        if count >= 5 {
            return r;
        }
        t = t.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    }
    [true, false, true, false, true, false, true, false, true]
}

/// Renders a crisp 3x3 symmetric pixel identicon mark inside a rounded tile.
pub(crate) fn pixel_mark(id: &str, color: Hsla, box_size: f32, look: &ShellLook) -> AnyElement {
    let bits = pixel_bits(id);
    let cell = (box_size * 0.19).max(3.);
    let gap = (box_size * 0.06).max(1.5);
    let dim_cell = Hsla { a: 0.14, ..color };
    let bg = if look.is_dark {
        rgba(255, 255, 255, 0.05)
    } else {
        rgba(0, 0, 0, 0.03)
    };
    let mut rows = div().flex().flex_col().gap(px(gap));
    for r in 0..3 {
        let mut row = div().flex().gap(px(gap));
        for c in 0..3 {
            let on = bits[r * 3 + c];
            row = row.child(
                div()
                    .size(px(cell))
                    .rounded(px((cell * 0.25).max(1.)))
                    .bg(if on { color } else { dim_cell }),
            );
        }
        rows = rows.child(row);
    }
    div()
        .size(px(box_size))
        .flex_none()
        .rounded(px((box_size * 0.26).clamp(5., 9.)))
        .bg(bg)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .child(rows)
        .into_any_element()
}

/// Renders an inline 3x3 pixel mark without outer tile border (for compact chips/labels).
pub(crate) fn pixel_mark_bare(id: &str, color: Hsla, cell: f32) -> AnyElement {
    let bits = pixel_bits(id);
    let gap = (cell * 0.35).max(1.);
    let dim_cell = Hsla { a: 0.18, ..color };
    let mut rows = div().flex_none().flex().flex_col().gap(px(gap));
    for r in 0..3 {
        let mut row = div().flex().gap(px(gap));
        for c in 0..3 {
            let on = bits[r * 3 + c];
            row = row.child(div().size(px(cell)).rounded(px(0.8)).bg(if on {
                color
            } else {
                dim_cell
            }));
        }
        rows = rows.child(row);
    }
    rows.into_any_element()
}

/// Brand-tinted mini app tile matching connected integrations (Gmail, Stripe, Slack, GitHub, etc.).
pub(crate) fn app_tile(app: &str, size: f32, look: &ShellLook) -> AnyElement {
    let key = app.to_lowercase();
    let (label, bg, fg): (&str, Hsla, Hsla) = match key.as_str() {
        "gmail" | "mail" => (
            "M",
            if look.is_dark {
                rgba(234, 67, 53, 0.2)
            } else {
                hex(0xffffff)
            },
            hex(0xea4335),
        ),
        "stripe" => ("S", hex(0x635bff), hex(0xffffff)),
        "slack" => (
            "#",
            if look.is_dark {
                rgba(224, 30, 90, 0.2)
            } else {
                hex(0xffffff)
            },
            hex(0xe01e5a),
        ),
        "github" => (
            "G",
            if look.is_dark {
                hex(0x2b3137)
            } else {
                hex(0x181717)
            },
            hex(0xffffff),
        ),
        "linear" => ("L", hex(0x5e6ad2), hex(0xffffff)),
        "calendar" | "google calendar" => (
            "31",
            if look.is_dark {
                rgba(66, 133, 244, 0.22)
            } else {
                hex(0xffffff)
            },
            hex(0x1a73e8),
        ),
        "drive" | "google drive" => (
            "Δ",
            if look.is_dark {
                rgba(52, 168, 83, 0.2)
            } else {
                hex(0xffffff)
            },
            hex(0x0f9d58),
        ),
        "notion" => (
            "N",
            if look.is_dark {
                hex(0x2a2a2e)
            } else {
                hex(0xffffff)
            },
            if look.is_dark {
                hex(0xf3f4f6)
            } else {
                hex(0x111111)
            },
        ),
        "postgres" | "database" => ("P", hex(0x336791), hex(0xffffff)),
        "hubspot" => (
            "H",
            if look.is_dark {
                rgba(255, 122, 89, 0.22)
            } else {
                hex(0xffffff)
            },
            hex(0xff7a59),
        ),
        "web" => ("W", look.subtle, look.muted),
        _ => {
            let ch = app.chars().next().unwrap_or('A');
            let s = SharedString::from(ch.to_uppercase().to_string());
            return div()
                .size(px(size))
                .flex_none()
                .rounded(px((size * 0.26).clamp(4., 8.)))
                .bg(look.subtle)
                .border_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px((size * 0.45).max(9.)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.muted)
                .child(s)
                .into_any_element();
        }
    };
    let filled = matches!(key.as_str(), "stripe" | "github" | "linear" | "postgres");
    let mut tile = div()
        .size(px(size))
        .flex_none()
        .rounded(px((size * 0.26).clamp(4., 8.)))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.44).max(9.)))
        .font_weight(FontWeight::BOLD)
        .text_color(fg)
        .child(label);
    if !filled {
        tile = tile.border_1().border_color(look.line);
    }
    tile.into_any_element()
}

/// Maker icon + model name chip (Opus/Sonnet terracotta, GPT neutral/green, Gemini blue).
pub(crate) fn model_chip(model: &str, look: &ShellLook) -> AnyElement {
    let lower = model.to_lowercase();
    let (icon, color) = if lower.contains("gpt") || lower.contains("openai") {
        (
            "icons/cpu.svg",
            if look.is_dark {
                hex(0xd1d5db)
            } else {
                hex(0x374151)
            },
        )
    } else if lower.contains("gemini") {
        ("icons/sparkles.svg", hex(0x2563eb))
    } else {
        ("icons/sparkles.svg", hex(0xd97757))
    };
    div()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .bg(look.subtle)
        .flex()
        .items_center()
        .gap(px(5.))
        .child(svg().path(icon).size(px(11.)).text_color(color))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .child(SharedString::from(model.to_owned())),
        )
        .into_any_element()
}

/// Standard Fieldwork agent suite sidebar navigation.
pub(crate) fn fieldwork_full_nav(
    inbox_count: Option<usize>,
) -> (Vec<ShellNavItem>, Vec<ShellGroup>) {
    let mut inbox = ShellNavItem::new("Inbox", "icons/inbox.svg");
    if let Some(n) = inbox_count {
        inbox = inbox.count(n);
    }
    let nav = vec![
        ShellNavItem::new("Thread", "icons/message-square.svg"),
        inbox,
        ShellNavItem::new("Agents", "icons/users.svg"),
        ShellNavItem::new("Tasks", "icons/list-todo.svg"),
        ShellNavItem::new("Memory", "icons/brain.svg"),
        ShellNavItem::new("Skills", "icons/sparkles.svg"),
    ];
    let groups = vec![ShellGroup::new(
        "Workspace",
        vec![
            ShellNavItem::new("Schedules", "icons/calendar.svg"),
            ShellNavItem::new("Activity", "icons/file-text.svg"),
            ShellNavItem::new("Usage", "icons/chart-bar.svg"),
            ShellNavItem::new("Permissions", "icons/shield.svg"),
            ShellNavItem::new("Settings", "icons/settings.svg"),
        ],
    )];
    (nav, groups)
}

/// Compact Fieldwork nav (without Agents/Skills) used by Activity / Usage / Schedules / Permissions.
pub(crate) fn fieldwork_compact_nav(
    inbox_count: Option<usize>,
) -> (Vec<ShellNavItem>, Vec<ShellGroup>) {
    let mut inbox = ShellNavItem::new("Inbox", "icons/inbox.svg");
    if let Some(n) = inbox_count {
        inbox = inbox.count(n);
    }
    let nav = vec![
        ShellNavItem::new("Thread", "icons/message-square.svg"),
        inbox,
        ShellNavItem::new("Tasks", "icons/list-todo.svg"),
        ShellNavItem::new("Memory", "icons/brain.svg"),
    ];
    let groups = vec![ShellGroup::new(
        "Workspace",
        vec![
            ShellNavItem::new("Schedules", "icons/calendar.svg"),
            ShellNavItem::new("Activity", "icons/file-text.svg"),
            ShellNavItem::new("Usage", "icons/chart-bar.svg"),
            ShellNavItem::new("Permissions", "icons/shield.svg"),
            ShellNavItem::new("Settings", "icons/settings.svg"),
        ],
    )];
    (nav, groups)
}

/// Key-value detail row in right-side inspector panels.
pub(crate) fn kv_row(label: &'static str, value: AnyElement, look: &ShellLook) -> AnyElement {
    div()
        .min_h(px(26.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .w(px(74.))
                .flex_none()
                .text_size(px(12.))
                .text_color(look.muted)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(value))
        .into_any_element()
}
