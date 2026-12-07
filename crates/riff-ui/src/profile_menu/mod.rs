//! riff-uiux `ProfileMenu`: account card framed in a gray tray with the
//! signed-in user, keyboard-navigable menu actions, optional pill badges, and
//! compact profile setup progress backed by `gpui-base::Progress`.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::base::Progress as BaseProgress;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, canvas, div, img,
    point, prelude::FluentBuilder as _, px, relative, svg,
};

use crate::button::ButtonIcon;
use crate::paint;
use crate::theme::RiffTheme;
use style::{
    AVATAR_SIZE, BADGE_FONT_SIZE, BADGE_LINE_HEIGHT, BADGE_PAD_X, BADGE_PAD_Y, CARD_PAD_BOTTOM,
    CARD_PAD_TOP, CARD_PAD_X, EMAIL_FONT_SIZE, EMAIL_LINE_HEIGHT, ITEM_FONT_SIZE, ITEM_GAP,
    ITEM_HEIGHT, ITEM_ICON_SIZE, ITEM_LINE_HEIGHT, ITEM_PAD_X, ITEMS_GAP, ITEMS_MAX_HEIGHT, Look,
    MAX_WIDTH, NAME_FONT_SIZE, NAME_LINE_HEIGHT, NEXT_ARROW_SIZE, NEXT_FONT_SIZE, NEXT_GAP,
    NEXT_LINE_HEIGHT, NEXT_MARGIN_TOP, NEXT_MARGIN_X, NEXT_PAD_X, NEXT_PAD_Y, SETUP_HEAD_FONT_SIZE,
    SETUP_HEAD_LINE_HEIGHT, SETUP_PAD_BOTTOM, SETUP_PAD_TOP, SETUP_PAD_X, TRACK_HEIGHT,
    TRACK_MARGIN_TOP, TRACK_RADIUS, TRAY_PAD, USER_GAP, USER_PAD_BOTTOM, USER_PAD_X,
};

pub type ActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Built-in 24×24 stroke icons exported by riff-uiux's `profile-menu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileBuiltinIcon {
    Settings,
    Language,
    Docs,
    Apps,
    Logout,
}

/// Icon rendered in the 20×20 leading slot of a [`ProfileMenuItem`].
#[derive(Clone)]
pub enum ProfileItemIcon {
    Builtin(ProfileBuiltinIcon),
    Asset(ButtonIcon),
}

impl From<ProfileBuiltinIcon> for ProfileItemIcon {
    fn from(icon: ProfileBuiltinIcon) -> Self {
        Self::Builtin(icon)
    }
}

impl From<ButtonIcon> for ProfileItemIcon {
    fn from(icon: ButtonIcon) -> Self {
        Self::Asset(icon)
    }
}

/// Avatar shown in the profile menu header.
pub enum ProfileAvatar {
    /// Default person silhouette centered on a 10%-opacity accent disc.
    Default,
    /// Raster image cropped to cover the 42×42 circle.
    Image(ImageSource),
    /// Arbitrary custom element inside the 42×42 circle.
    Custom(AnyElement),
}

/// One action item in a [`ProfileMenu`].
#[derive(Clone)]
pub struct ProfileMenuItem {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<ProfileItemIcon>,
    pub badge: Option<SharedString>,
    pub on_select: Option<ActionHandler>,
}

impl ProfileMenuItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            on_select: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<ProfileItemIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

/// Default menu actions matching riff-uiux's `defaultItems`.
pub fn default_items() -> Vec<ProfileMenuItem> {
    vec![
        ProfileMenuItem::new("settings", "Settings").icon(ProfileBuiltinIcon::Settings),
        ProfileMenuItem::new("docs", "Docs").icon(ProfileBuiltinIcon::Docs),
        ProfileMenuItem::new("apps", "Apps")
            .icon(ProfileBuiltinIcon::Apps)
            .badge("New"),
        ProfileMenuItem::new("logout", "Logout").icon(ProfileBuiltinIcon::Logout),
    ]
}

/// Compact profile setup progress rendered in the gray tray below the card.
#[derive(Clone)]
pub struct ProfileSetup {
    pub done: usize,
    pub total: usize,
    pub next: Option<SharedString>,
    pub on_continue: Option<ActionHandler>,
}

impl ProfileSetup {
    pub fn new(done: usize, total: usize) -> Self {
        Self {
            done,
            total,
            next: None,
            on_continue: None,
        }
    }

    pub fn next(mut self, next: impl Into<SharedString>) -> Self {
        self.next = Some(next.into());
        self
    }

    pub fn on_continue(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_continue = Some(Rc::new(handler));
        self
    }
}

/// Visual state overrides for stories and tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfileMenuPin {
    pub hover_item: Option<usize>,
    pub hover_all: bool,
    pub active_item: Option<usize>,
    pub active_all: bool,
    pub focus_item: Option<usize>,
    pub hover_next: bool,
}

struct MenuState {
    item_focus: Vec<FocusHandle>,
    hovered_item: Option<usize>,
    active_item: Option<usize>,
    hovered_next: bool,
}

impl MenuState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            item_focus: Vec::new(),
            hovered_item: None,
            active_item: None,
            hovered_next: false,
        }
    }

    fn ensure_handles(&mut self, count: usize, cx: &mut Context<Self>) {
        while self.item_focus.len() < count {
            self.item_focus.push(cx.focus_handle());
        }
        self.item_focus.truncate(count);
    }

    fn target_focus(&self, from: usize, key: &str) -> Option<FocusHandle> {
        let len = self.item_focus.len();
        if len == 0 {
            return None;
        }
        let target = match key {
            "down" => (from + 1) % len,
            "up" => (from + len - 1) % len,
            "home" => 0,
            "end" => len - 1,
            _ => return None,
        };
        Some(self.item_focus[target].clone())
    }
}

/// Account card with signed-in user, menu actions, and optional setup progress.
#[derive(IntoElement)]
pub struct ProfileMenu {
    id: ElementId,
    name: SharedString,
    email: SharedString,
    avatar: ProfileAvatar,
    items: Vec<ProfileMenuItem>,
    setup: Option<ProfileSetup>,
    width: Option<Pixels>,
    pin: ProfileMenuPin,
}

impl ProfileMenu {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        email: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            email: email.into(),
            avatar: ProfileAvatar::Default,
            items: default_items(),
            setup: None,
            width: None,
            pin: ProfileMenuPin::default(),
        }
    }

    pub fn avatar(mut self, avatar: ProfileAvatar) -> Self {
        self.avatar = avatar;
        self
    }

    pub fn avatar_image(mut self, src: impl Into<ImageSource>) -> Self {
        self.avatar = ProfileAvatar::Image(src.into());
        self
    }

    pub fn items(mut self, items: impl Into<Vec<ProfileMenuItem>>) -> Self {
        self.items = items.into();
        self
    }

    pub fn setup(mut self, setup: ProfileSetup) -> Self {
        self.setup = Some(setup);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn pin(mut self, pin: ProfileMenuPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ProfileMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();

        let state: Entity<MenuState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState::new(cx));

        let item_count = self.items.len();
        state.update(cx, |s, cx| s.ensure_handles(item_count, cx));

        let (focus_handles, hovered_item, active_item, hovered_next) = {
            let s = state.read(cx);
            (
                s.item_focus.clone(),
                s.hovered_item,
                s.active_item,
                s.hovered_next,
            )
        };

        let shown_name = self.name.trim().to_owned();
        let avatar_el = match self.avatar {
            ProfileAvatar::Default => default_avatar_el(look.avatar_tint),
            ProfileAvatar::Image(src) => img(src)
                .size(AVATAR_SIZE)
                .rounded(px(999.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            ProfileAvatar::Custom(el) => el,
        };

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(USER_GAP)
            .px(USER_PAD_X)
            .pb(USER_PAD_BOTTOM)
            .child(
                div()
                    .flex_none()
                    .size(AVATAR_SIZE)
                    .rounded(px(999.))
                    .overflow_hidden()
                    .child(avatar_el),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .when(!shown_name.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(NAME_FONT_SIZE)
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(NAME_LINE_HEIGHT)
                                .text_color(look.ink)
                                .child(shown_name),
                        )
                    })
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(EMAIL_FONT_SIZE)
                            .line_height(EMAIL_LINE_HEIGHT)
                            .text_color(look.muted)
                            .child(self.email),
                    ),
            );

        let mut list = div()
            .id((self.id.clone(), "menu"))
            .role(Role::Menu)
            .aria_label("Account")
            .flex()
            .flex_col()
            .gap(ITEMS_GAP);
        if item_count > 10 {
            list = list.h(ITEMS_MAX_HEIGHT).overflow_y_scroll();
        }

        for (i, item) in self.items.into_iter().enumerate() {
            let handle = focus_handles[i].clone();
            let is_focused = handle.is_focused(window) || self.pin.focus_item == Some(i);
            let is_active =
                active_item == Some(i) || self.pin.active_all || self.pin.active_item == Some(i);
            let is_hovered =
                hovered_item == Some(i) || self.pin.hover_all || self.pin.hover_item == Some(i);
            let lit = is_hovered || is_focused;

            let bg = if is_active {
                look.active
            } else if lit {
                look.hover
            } else {
                Hsla::transparent_black()
            };
            let fg = if lit || is_active {
                look.ink
            } else {
                look.text
            };
            let icon_color = if lit || is_active {
                look.ink
            } else {
                look.icon
            };

            let state_hover = state.clone();
            let state_down = state.clone();
            let state_up = state.clone();
            let state_key = state.clone();
            let on_select = item.on_select.clone();
            let on_select_key = item.on_select.clone();

            let icon_slot = div()
                .flex_none()
                .size(ITEM_ICON_SIZE)
                .flex()
                .items_center()
                .justify_center()
                .when_some(item.icon, |slot, icon| {
                    slot.child(render_item_icon(icon, icon_color))
                });

            let row = div()
                .id((self.id.clone(), format!("item-{i}")))
                .role(Role::MenuItem)
                .aria_label(item.label.clone())
                .track_focus(&handle)
                .flex()
                .flex_row()
                .items_center()
                .gap(ITEM_GAP)
                .w_full()
                .h(ITEM_HEIGHT)
                .px(ITEM_PAD_X)
                .rounded(look.item_radius)
                .bg(bg)
                .cursor_pointer()
                .on_hover(move |hovered, _, cx| {
                    state_hover.update(cx, |s, cx| {
                        let next = if *hovered {
                            Some(i)
                        } else if s.hovered_item == Some(i) {
                            None
                        } else {
                            s.hovered_item
                        };
                        if s.hovered_item != next {
                            s.hovered_item = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    state_down.update(cx, |s, cx| {
                        s.active_item = Some(i);
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.active_item.take().is_some() {
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, window, cx| {
                    if let Some(cb) = &on_select {
                        cb(window, cx);
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    if let Some(target) = state_key.read(cx).target_focus(i, key) {
                        target.focus(window, cx);
                        cx.stop_propagation();
                    } else if matches!(key, "enter" | "space") {
                        if let Some(cb) = &on_select_key {
                            cb(window, cx);
                        }
                        cx.stop_propagation();
                    }
                })
                .child(icon_slot)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(ITEM_FONT_SIZE)
                        .line_height(ITEM_LINE_HEIGHT)
                        .text_color(fg)
                        .child(item.label),
                )
                .when_some(item.badge, |el, badge| {
                    el.child(
                        div()
                            .flex_none()
                            .px(BADGE_PAD_X)
                            .py(BADGE_PAD_Y)
                            .rounded(px(999.))
                            .bg(look.badge_bg)
                            .text_size(BADGE_FONT_SIZE)
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(BADGE_LINE_HEIGHT)
                            .text_color(look.badge_fg)
                            .whitespace_nowrap()
                            .child(badge),
                    )
                });

            list = list.child(row);
        }

        let card = div()
            .pt(CARD_PAD_TOP)
            .px(CARD_PAD_X)
            .pb(CARD_PAD_BOTTOM)
            .bg(look.card)
            .border_1()
            .border_color(look.card_border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .child(header)
            .child(list);

        let setup_el = self.setup.map(|setup| {
            let total = setup.total;
            let done = setup.done.min(total);
            let ratio = if total > 0 {
                done as f32 / total as f32
            } else {
                0.
            };
            let percent = (ratio * 100.).round();
            let show_next = setup.next.as_ref().filter(|_| done < total).cloned();

            let count_text = format!(
                "{}/{}",
                paint::format_grouped(done as u64),
                paint::format_grouped(total as u64)
            );

            let bar = BaseProgress::new((self.id.clone(), "setup-bar"))
                .value(percent)
                .accessibility_label("Profile setup")
                .w_full()
                .h(TRACK_HEIGHT)
                .mt(TRACK_MARGIN_TOP)
                .rounded(TRACK_RADIUS)
                .bg(look.track_bg)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(ratio))
                        .rounded(TRACK_RADIUS)
                        .bg(look.fill),
                );

            let mut wrap = div()
                .pt(SETUP_PAD_TOP)
                .px(SETUP_PAD_X)
                .pb(SETUP_PAD_BOTTOM)
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .text_size(SETUP_HEAD_FONT_SIZE)
                        .line_height(SETUP_HEAD_LINE_HEIGHT)
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.text)
                                .child("Profile setup"),
                        )
                        .child(
                            div()
                                .text_color(look.muted)
                                .font_features(paint::tabular_figures())
                                .child(count_text),
                        ),
                )
                .child(bar);

            if let Some(next_label) = show_next {
                let next_lit = hovered_next || self.pin.hover_next || self.pin.hover_all;
                let state_next = state.clone();
                let on_continue = setup.on_continue.clone();
                let arrow_color = if next_lit { look.ink } else { look.icon };
                let arrow_shift = if next_lit { px(2.) } else { px(0.) };

                let next_btn = div()
                    .id((self.id.clone(), "setup-next"))
                    .role(Role::Button)
                    .mt(NEXT_MARGIN_TOP)
                    .mx(NEXT_MARGIN_X)
                    .py(NEXT_PAD_Y)
                    .px(NEXT_PAD_X)
                    .rounded(look.next_radius)
                    .bg(if next_lit {
                        look.next_hover
                    } else {
                        Hsla::transparent_black()
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(NEXT_GAP)
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        state_next.update(cx, |s, cx| {
                            if s.hovered_next != *hovered {
                                s.hovered_next = *hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &on_continue {
                            cb(window, cx);
                        }
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .flex()
                            .flex_row()
                            .text_size(NEXT_FONT_SIZE)
                            .line_height(NEXT_LINE_HEIGHT)
                            .child(div().text_color(look.muted).child("Next: "))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(look.ink)
                                    .child(next_label),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .size(NEXT_ARROW_SIZE)
                            .ml(arrow_shift)
                            .child(arrow_icon_el(arrow_color)),
                    );

                wrap = wrap.child(next_btn);
            }

            wrap
        });

        let mut root = div()
            .id(self.id)
            .font_family(font_family)
            .text_color(look.ink)
            .bg(look.tray)
            .p(TRAY_PAD)
            .rounded(look.tray_radius)
            .flex()
            .flex_col()
            .child(card)
            .when_some(setup_el, |el, s| el.child(s));

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root
    }
}

fn render_item_icon(icon: ProfileItemIcon, color: Hsla) -> AnyElement {
    match icon {
        ProfileItemIcon::Asset(bi) => svg()
            .path(bi.0)
            .size(ITEM_ICON_SIZE)
            .text_color(color)
            .into_any_element(),
        ProfileItemIcon::Builtin(builtin) => builtin_icon_el(builtin, color),
    }
}

fn pt(bounds: Bounds<Pixels>, scale: f32, x: f32, y: f32) -> Point<Pixels> {
    bounds.origin + point(px(x * scale), px(y * scale))
}

fn add_circle(pb: &mut PathBuilder, bounds: Bounds<Pixels>, scale: f32, cx: f32, cy: f32, r: f32) {
    let k = 0.552_284_8 * r;
    pb.move_to(pt(bounds, scale, cx, cy - r));
    pb.cubic_bezier_to(
        pt(bounds, scale, cx + r, cy),
        pt(bounds, scale, cx + k, cy - r),
        pt(bounds, scale, cx + r, cy - k),
    );
    pb.cubic_bezier_to(
        pt(bounds, scale, cx, cy + r),
        pt(bounds, scale, cx + r, cy + k),
        pt(bounds, scale, cx + k, cy + r),
    );
    pb.cubic_bezier_to(
        pt(bounds, scale, cx - r, cy),
        pt(bounds, scale, cx - k, cy + r),
        pt(bounds, scale, cx - r, cy + k),
    );
    pb.cubic_bezier_to(
        pt(bounds, scale, cx, cy - r),
        pt(bounds, scale, cx - r, cy - k),
        pt(bounds, scale, cx - k, cy - r),
    );
    pb.close();
}

#[allow(clippy::too_many_arguments)]
fn add_rounded_rect(
    pb: &mut PathBuilder,
    bounds: Bounds<Pixels>,
    scale: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    let k = 0.552_284_8 * r;
    pb.move_to(pt(bounds, scale, x + r, y));
    pb.line_to(pt(bounds, scale, x + w - r, y));
    pb.cubic_bezier_to(
        pt(bounds, scale, x + w, y + r),
        pt(bounds, scale, x + w - r + k, y),
        pt(bounds, scale, x + w, y + r - k),
    );
    pb.line_to(pt(bounds, scale, x + w, y + h - r));
    pb.cubic_bezier_to(
        pt(bounds, scale, x + w - r, y + h),
        pt(bounds, scale, x + w, y + h - r + k),
        pt(bounds, scale, x + w - r + k, y + h),
    );
    pb.line_to(pt(bounds, scale, x + r, y + h));
    pb.cubic_bezier_to(
        pt(bounds, scale, x, y + h - r),
        pt(bounds, scale, x + r - k, y + h),
        pt(bounds, scale, x, y + h - r + k),
    );
    pb.line_to(pt(bounds, scale, x, y + r));
    pb.cubic_bezier_to(
        pt(bounds, scale, x + r, y),
        pt(bounds, scale, x, y + r - k),
        pt(bounds, scale, x + r - k, y),
    );
    pb.close();
}

fn default_avatar_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 40.;
            // Soft 10% tinted disc
            let mut disc = PathBuilder::fill();
            add_circle(&mut disc, bounds, s, 20., 20., 20.);
            if let Ok(path) = disc.build() {
                window.paint_path(path, color.opacity(0.1));
            }
            // Head
            let mut fg = PathBuilder::fill();
            add_circle(&mut fg, bounds, s, 20., 16., 4.75);
            // Shoulders: M11.5 28.25 c.9-4 4.3-6.75 8.5-6.75 s7.6 2.75 8.5 6.75 c.15.7-.4 1.25-1.1 1.25 H12.6 c-.7 0-1.25-.55-1.1-1.25 Z
            fg.move_to(pt(bounds, s, 11.5, 28.25));
            fg.cubic_bezier_to(
                pt(bounds, s, 20., 21.5),
                pt(bounds, s, 12.4, 24.25),
                pt(bounds, s, 15.8, 21.5),
            );
            fg.cubic_bezier_to(
                pt(bounds, s, 28.5, 28.25),
                pt(bounds, s, 24.2, 21.5),
                pt(bounds, s, 27.6, 24.25),
            );
            fg.cubic_bezier_to(
                pt(bounds, s, 27.4, 29.5),
                pt(bounds, s, 28.65, 28.95),
                pt(bounds, s, 28.1, 29.5),
            );
            fg.line_to(pt(bounds, s, 12.6, 29.5));
            fg.cubic_bezier_to(
                pt(bounds, s, 11.5, 28.25),
                pt(bounds, s, 11.9, 29.5),
                pt(bounds, s, 11.35, 28.95),
            );
            fg.close();
            if let Ok(path) = fg.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(AVATAR_SIZE)
    .into_any_element()
}

fn arrow_icon_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let mut pb = PathBuilder::stroke(px(1.6 * s));
            pb.move_to(pt(bounds, s, 5., 12.));
            pb.line_to(pt(bounds, s, 19., 12.));
            pb.move_to(pt(bounds, s, 13., 6.));
            pb.line_to(pt(bounds, s, 19., 12.));
            pb.line_to(pt(bounds, s, 13., 18.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(NEXT_ARROW_SIZE)
    .into_any_element()
}

fn builtin_icon_el(icon: ProfileBuiltinIcon, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            let r2 = point(px(2. * s), px(2. * s));
            match icon {
                ProfileBuiltinIcon::Settings => {
                    // Exact Lucide settings gear path (24×24 viewBox)
                    pb.move_to(pt(bounds, s, 12.22, 2.));
                    pb.line_to(pt(bounds, s, 11.78, 2.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 9.78, 4.));
                    pb.line_to(pt(bounds, s, 9.78, 4.18));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 8.78, 5.91));
                    pb.line_to(pt(bounds, s, 8.35, 6.16));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 6.35, 6.16));
                    pb.line_to(pt(bounds, s, 6.20, 6.08));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 3.47, 6.81));
                    pb.line_to(pt(bounds, s, 3.25, 7.19));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 3.98, 9.92));
                    pb.line_to(pt(bounds, s, 4.13, 10.02));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 5.13, 11.74));
                    pb.line_to(pt(bounds, s, 5.13, 12.25));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 4.13, 13.99));
                    pb.line_to(pt(bounds, s, 3.98, 14.08));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 3.25, 16.81));
                    pb.line_to(pt(bounds, s, 3.47, 17.19));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 6.20, 17.92));
                    pb.line_to(pt(bounds, s, 6.35, 17.84));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 8.35, 17.84));
                    pb.line_to(pt(bounds, s, 8.78, 18.09));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 9.78, 19.82));
                    pb.line_to(pt(bounds, s, 9.78, 20.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 11.78, 22.));
                    pb.line_to(pt(bounds, s, 12.22, 22.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 14.22, 20.));
                    pb.line_to(pt(bounds, s, 14.22, 19.82));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 15.22, 18.09));
                    pb.line_to(pt(bounds, s, 15.65, 17.84));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 17.65, 17.84));
                    pb.line_to(pt(bounds, s, 17.80, 17.92));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 20.53, 17.19));
                    pb.line_to(pt(bounds, s, 20.75, 16.80));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 20.02, 14.07));
                    pb.line_to(pt(bounds, s, 19.87, 13.99));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 18.87, 12.25));
                    pb.line_to(pt(bounds, s, 18.87, 11.75));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 19.87, 10.01));
                    pb.line_to(pt(bounds, s, 20.02, 9.92));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 20.75, 7.19));
                    pb.line_to(pt(bounds, s, 20.53, 6.81));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 17.80, 6.08));
                    pb.line_to(pt(bounds, s, 17.65, 6.16));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 15.65, 6.16));
                    pb.line_to(pt(bounds, s, 15.22, 5.91));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 14.22, 4.18));
                    pb.line_to(pt(bounds, s, 14.22, 4.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 12.22, 2.));
                    pb.close();
                    add_circle(&mut pb, bounds, s, 12., 12., 3.);
                }
                ProfileBuiltinIcon::Language => {
                    pb.move_to(pt(bounds, s, 5., 8.));
                    pb.line_to(pt(bounds, s, 11., 14.));
                    pb.move_to(pt(bounds, s, 4., 14.));
                    pb.line_to(pt(bounds, s, 10., 8.));
                    pb.line_to(pt(bounds, s, 12., 5.));
                    pb.move_to(pt(bounds, s, 2., 5.));
                    pb.line_to(pt(bounds, s, 14., 5.));
                    pb.move_to(pt(bounds, s, 7., 2.));
                    pb.line_to(pt(bounds, s, 8., 2.));
                    pb.move_to(pt(bounds, s, 22., 22.));
                    pb.line_to(pt(bounds, s, 17., 12.));
                    pb.line_to(pt(bounds, s, 12., 22.));
                    pb.move_to(pt(bounds, s, 14., 18.));
                    pb.line_to(pt(bounds, s, 20., 18.));
                }
                ProfileBuiltinIcon::Docs => {
                    pb.move_to(pt(bounds, s, 15., 2.));
                    pb.line_to(pt(bounds, s, 6., 2.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 4., 4.));
                    pb.line_to(pt(bounds, s, 4., 20.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 6., 22.));
                    pb.line_to(pt(bounds, s, 18., 22.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 20., 20.));
                    pb.line_to(pt(bounds, s, 20., 7.));
                    pb.close();
                    pb.move_to(pt(bounds, s, 14., 2.));
                    pb.line_to(pt(bounds, s, 14., 6.));
                    pb.arc_to(r2, px(0.), false, false, pt(bounds, s, 16., 8.));
                    pb.line_to(pt(bounds, s, 20., 8.));
                    pb.move_to(pt(bounds, s, 16., 13.));
                    pb.line_to(pt(bounds, s, 8., 13.));
                    pb.move_to(pt(bounds, s, 16., 17.));
                    pb.line_to(pt(bounds, s, 8., 17.));
                    pb.move_to(pt(bounds, s, 10., 9.));
                    pb.line_to(pt(bounds, s, 8., 9.));
                }
                ProfileBuiltinIcon::Apps => {
                    add_rounded_rect(&mut pb, bounds, s, 3., 3., 7., 7., 1.5);
                    add_rounded_rect(&mut pb, bounds, s, 3., 14., 7., 7., 1.5);
                    add_rounded_rect(&mut pb, bounds, s, 14., 14., 7., 7., 1.5);
                    pb.move_to(pt(bounds, s, 17.5, 3.));
                    pb.line_to(pt(bounds, s, 17.5, 10.));
                    pb.move_to(pt(bounds, s, 14., 6.5));
                    pb.line_to(pt(bounds, s, 21., 6.5));
                }
                ProfileBuiltinIcon::Logout => {
                    pb.move_to(pt(bounds, s, 9., 21.));
                    pb.line_to(pt(bounds, s, 5., 21.));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 3., 19.));
                    pb.line_to(pt(bounds, s, 3., 5.));
                    pb.arc_to(r2, px(0.), false, true, pt(bounds, s, 5., 3.));
                    pb.line_to(pt(bounds, s, 9., 3.));
                    pb.move_to(pt(bounds, s, 16., 17.));
                    pb.line_to(pt(bounds, s, 21., 12.));
                    pb.line_to(pt(bounds, s, 16., 7.));
                    pb.move_to(pt(bounds, s, 21., 12.));
                    pb.line_to(pt(bounds, s, 9., 12.));
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(ITEM_ICON_SIZE)
    .into_any_element()
}
