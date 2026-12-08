//! Shared layout primitives for all 9 `Settings / *` screens
//! (`.ui-sg` / `.ui-sp`).
//!
//! All Settings screens sit inside [`crate::app_shell::AppShell`] with a
//! `← Settings` back header, empty top nav, and the two standard sidebar
//! groups (`Personal` and `Workspace`).

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, hsla, px, svg,
};
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::{ShellLook, drop_shadow, ring_shadow};
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

/// Standard two-group Settings sidebar (`Personal` + `Workspace`).
pub fn settings_sidebar_groups() -> Vec<ShellGroup> {
    vec![
        ShellGroup::new(
            "Personal",
            vec![
                ShellNavItem::new("Profile", "icons/user.svg"),
                ShellNavItem::new("Preferences", "icons/sliders-horizontal.svg"),
                ShellNavItem::new("Notifications", "icons/bell.svg"),
                ShellNavItem::new("Privacy", "icons/lock.svg"),
            ],
        ),
        ShellGroup::new(
            "Workspace",
            vec![
                ShellNavItem::new("General", "icons/settings.svg"),
                ShellNavItem::new("Members", "icons/users.svg"),
                ShellNavItem::new("Models", "icons/sparkles.svg"),
                ShellNavItem::new("Security", "icons/shield.svg"),
                ShellNavItem::new("Billing", "icons/credit-card.svg"),
            ],
        ),
    ]
}

/// Builds a pre-configured [`AppShell`] for any Settings screen.
pub fn settings_shell(
    id: impl Into<ElementId>,
    active: impl Into<SharedString>,
    workspace: impl Into<SharedString>,
    user: ShellUser,
    layout: ShellLayout,
) -> AppShell {
    AppShell::new(id)
        .layout(layout)
        .active(active)
        .workspace(workspace)
        .user(user)
        .nav(Vec::new())
        .groups(settings_sidebar_groups())
        .back("Settings")
        .side_cards(false)
}

/// Centered `max-width: 760px` settings page wrapper (`.ui-as-page .ui-sg`).
#[derive(IntoElement)]
pub struct SettingsPage {
    title: SharedString,
    subtitle: Option<SharedString>,
    children: Vec<AnyElement>,
}

impl SettingsPage {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            children: Vec::new(),
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = AnyElement>) -> Self {
        self.children.extend(children);
        self
    }
}

impl RenderOnce for SettingsPage {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        div()
            .w_full()
            .pt(px(46.))
            .px(px(32.))
            .pb(px(56.))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(24.))
                            .line_height(px(32.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .child(self.title),
                    )
                    .when_some(self.subtitle, |el, sub| {
                        el.child(
                            div()
                                .mt(px(4.))
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(look.text)
                                .child(sub),
                        )
                    })
                    .children(self.children),
            )
    }
}

/// Section heading (`margin-top: 36px`, `h2 14px/20px`, `p 13px/20px muted`).
#[derive(IntoElement)]
pub struct SettingsSectionHead {
    title: SharedString,
    description: Option<SharedString>,
    margin_top: Pixels,
}

impl SettingsSectionHead {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            margin_top: px(36.),
        }
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn margin_top(mut self, mt: Pixels) -> Self {
        self.margin_top = mt;
        self
    }
}

impl RenderOnce for SettingsSectionHead {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        div()
            .mt(self.margin_top)
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .child(self.title),
            )
            .when_some(self.description, |el, desc| {
                el.child(
                    div()
                        .mt(px(2.))
                        .max_w(px(620.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.muted)
                        .child(desc),
                )
            })
    }
}

/// Rounded settings card (`.ui-sg-card`) dividing rows by top hairlines.
#[derive(IntoElement)]
pub struct SettingsCard {
    margin_top: Pixels,
    rows: Vec<AnyElement>,
}

impl SettingsCard {
    pub fn new() -> Self {
        Self {
            margin_top: px(12.),
            rows: Vec::new(),
        }
    }

    /// Top card directly under `.ui-as-page-sub` (`margin-top: 24px`).
    pub fn first() -> Self {
        Self::new().margin_top(px(24.))
    }

    pub fn margin_top(mut self, mt: Pixels) -> Self {
        self.margin_top = mt;
        self
    }

    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.extend(rows);
        self
    }
}

impl Default for SettingsCard {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for SettingsCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let line = look.line;
        div()
            .mt(self.margin_top)
            .w_full()
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(self.rows.into_iter().enumerate().map(|(idx, row)| {
                div()
                    .w_full()
                    .when(idx > 0, |s| s.border_t_1().border_color(line))
                    .child(row)
            }))
    }
}

/// One key-value row inside [`SettingsCard`] (`min-height: 60px`).
#[derive(IntoElement)]
pub struct SettingsRow {
    title: SharedString,
    note: Option<SharedString>,
    control: Option<AnyElement>,
}

impl SettingsRow {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            note: None,
            control: None,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        div()
            .w_full()
            .min_h(px(60.))
            .py(px(10.))
            .pl(px(16.))
            .pr(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .child(self.title),
                    )
                    .when_some(self.note, |el, note| {
                        el.child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(note),
                        )
                    }),
            )
            .when_some(self.control, |el, ctrl| {
                el.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(ctrl),
                )
            })
    }
}

/// Square `36×36` icon tile (`radius: 10px`, `.ui-sg-icon`) for workspace /
/// avatar rows.
#[derive(IntoElement)]
pub struct SettingsIconTile {
    label: SharedString,
}

impl SettingsIconTile {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

impl RenderOnce for SettingsIconTile {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        div()
            .size(px(36.))
            .flex_none()
            .rounded(px(10.))
            .bg(look.logo_bg)
            .shadow(vec![
                ring_shadow(look.line_strong, 0.5),
                drop_shadow(1., 2., 0., hsla(0., 0., 0., 0.06)),
            ])
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.ink)
            .child(self.label)
    }
}

/// Red danger button (`.ui-sg-danger` outlined or solid).
type ClickCallback = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SettingsDangerButton {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    solid: bool,
    disabled: bool,
    on_click: Option<ClickCallback>,
}

impl SettingsDangerButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            solid: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    pub fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SettingsDangerButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let danger = look.danger;
        let mut danger_border = danger;
        danger_border.a = 0.35;
        let mut danger_hover = danger;
        danger_hover.a = 0.06;
        let solid_hover = look.danger_solid_hover;

        div()
            .id(self.id)
            .h(px(30.))
            .flex_none()
            .pl(if self.icon.is_some() {
                px(10.)
            } else {
                px(12.)
            })
            .pr(px(12.))
            .rounded(px(8.))
            .when(self.solid, |s| {
                s.bg(danger)
                    .text_color(gpui_kit::white())
                    .when(!self.disabled, |s| s.hover(|h| h.bg(solid_hover)))
            })
            .when(!self.solid, |s| {
                s.border_1()
                    .border_color(danger_border)
                    .text_color(danger)
                    .when(!self.disabled, |s| s.hover(|h| h.bg(danger_hover)))
            })
            .when(self.disabled, |s| s.opacity(0.4))
            .when(!self.disabled, |s| s.cursor(CursorStyle::PointingHand))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .when_some(self.icon, |el, path| {
                el.child(svg().path(path).size(px(14.)).text_color(if self.solid {
                    gpui_kit::white()
                } else {
                    danger
                }))
            })
            .child(self.label)
            .when(!self.disabled, |el| {
                el.when_some(self.on_click, |el, cb| {
                    el.on_click(move |ev, window, cx| cb(ev, window, cx))
                })
            })
    }
}

/// Skeleton placeholder control sized to a standard `260×32` settings input.
pub fn settings_field_skeleton(freeze: Option<std::time::Duration>) -> AnyElement {
    let mut sk = Skeleton::new()
        .width(px(260.))
        .height(px(32.))
        .radius(px(8.));
    if let Some(at) = freeze {
        sk = sk.freeze_motion_at(at);
    }
    sk.into_any_element()
}

/// Skeleton placeholder sized to a switch (`32×20` pill).
pub fn settings_switch_skeleton(freeze: Option<std::time::Duration>) -> AnyElement {
    let mut sk = Skeleton::new()
        .width(px(32.))
        .height(px(20.))
        .radius(px(999.));
    if let Some(at) = freeze {
        sk = sk.freeze_motion_at(at);
    }
    sk.into_any_element()
}
