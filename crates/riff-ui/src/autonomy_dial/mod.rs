//! riff-uiux `AutonomyDial`: agent permission dial with 3 autonomy levels
//! (`Always ask` / `If risky` / `Full auto`), live grouping into "Runs on its own"
//! and "Asks you first", risk pills, and per-action lock pins.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Toggled,
    Window, canvas, div, font, img, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
pub use style::ActionIcon;
use style::{Look, MAX_WIDTH, NARROW_BP, brand_icon_image};

/// Autonomy preset level on [`AutonomyDial`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AutonomyLevel {
    AlwaysAsk = 0,
    #[default]
    IfRisky = 1,
    FullAuto = 2,
}

impl AutonomyLevel {
    pub const ALL: [Self; 3] = [Self::AlwaysAsk, Self::IfRisky, Self::FullAuto];

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::AlwaysAsk),
            1 => Some(Self::IfRisky),
            2 => Some(Self::FullAuto),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AlwaysAsk => "Always ask",
            Self::IfRisky => "If risky",
            Self::FullAuto => "Full auto",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::AlwaysAsk => "Nothing happens without your OK",
            Self::IfRisky => "Safe actions run, risky ones wait for you",
            Self::FullAuto => "Everything runs, except what you locked",
        }
    }
}

/// Risk level of an [`AgentAction`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActionRisk {
    #[default]
    Safe,
    Risky,
    Destructive,
}

impl ActionRisk {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Safe => None,
            Self::Risky => Some("Risky"),
            Self::Destructive => Some("Destructive"),
        }
    }
}

/// One action controlled by [`AutonomyDial`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAction {
    pub id: SharedString,
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub risk: ActionRisk,
    pub icon: ActionIcon,
}

impl AgentAction {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        risk: ActionRisk,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            risk,
            icon: ActionIcon::Dot,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, icon: ActionIcon) -> Self {
        self.icon = icon;
        self
    }
}

/// Returns whether `action` asks the user before running at `level` given `pinned` locks.
pub fn asks_first(action: &AgentAction, level: AutonomyLevel, pinned: &[SharedString]) -> bool {
    pinned.iter().any(|p| p == &action.id)
        || level == AutonomyLevel::AlwaysAsk
        || (level == AutonomyLevel::IfRisky && action.risk != ActionRisk::Safe)
}

pub type LevelChangeHandler = Rc<dyn Fn(AutonomyLevel, &mut Window, &mut App) + 'static>;
pub type PinnedChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;

struct DialState {
    level: AutonomyLevel,
    pinned: Vec<SharedString>,
    hovered_seg: Option<usize>,
    hovered_row: Option<SharedString>,
    hovered_pin: Option<SharedString>,
    measured_width: Cell<Pixels>,
    seg_focus: [FocusHandle; 3],
    pin_focus: HashMap<SharedString, FocusHandle>,
}

/// Agent permission dial grouping actions into autonomous vs. ask-first lists.
#[derive(IntoElement)]
pub struct AutonomyDial {
    id: ElementId,
    actions: Vec<AgentAction>,
    level: Option<AutonomyLevel>,
    default_level: AutonomyLevel,
    on_level_change: Option<LevelChangeHandler>,
    pinned: Option<Vec<SharedString>>,
    default_pinned: Vec<SharedString>,
    on_pinned_change: Option<PinnedChangeHandler>,
    title: SharedString,
    subtitle: Option<SharedString>,
    width: Option<Pixels>,
}

impl AutonomyDial {
    pub fn new(id: impl Into<ElementId>, actions: impl IntoIterator<Item = AgentAction>) -> Self {
        Self {
            id: id.into(),
            actions: actions.into_iter().collect(),
            level: None,
            default_level: AutonomyLevel::IfRisky,
            on_level_change: None,
            pinned: None,
            default_pinned: Vec::new(),
            on_pinned_change: None,
            title: "Agent permissions".into(),
            subtitle: Some("What it may do without asking you".into()),
            width: None,
        }
    }

    pub fn level(mut self, level: AutonomyLevel) -> Self {
        self.level = Some(level);
        self
    }

    pub fn default_level(mut self, level: AutonomyLevel) -> Self {
        self.default_level = level;
        self
    }

    pub fn on_level_change(
        mut self,
        handler: impl Fn(AutonomyLevel, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_level_change = Some(Rc::new(handler));
        self
    }

    pub fn pinned(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.pinned = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_pinned(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_pinned = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_pinned_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pinned_change = Some(Rc::new(handler));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: Option<impl Into<SharedString>>) -> Self {
        self.subtitle = subtitle.map(Into::into);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for AutonomyDial {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_level = self.default_level;
        let init_pinned = self.default_pinned.clone();
        let init_w = self.width.unwrap_or(MAX_WIDTH);

        let state: Entity<DialState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                DialState {
                    level: init_level,
                    pinned: init_pinned,
                    hovered_seg: None,
                    hovered_row: None,
                    hovered_pin: None,
                    measured_width: Cell::new(init_w),
                    seg_focus: [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()],
                    pin_focus: HashMap::new(),
                }
            });

        let action_ids: Vec<SharedString> = self.actions.iter().map(|a| a.id.clone()).collect();
        let (
            inner_level,
            inner_pinned,
            hovered_seg,
            hovered_row,
            hovered_pin,
            measured_w,
            seg_focus,
            pin_focus_map,
        ) = state.update(cx, |s, cx| {
            for aid in &action_ids {
                s.pin_focus
                    .entry(aid.clone())
                    .or_insert_with(|| cx.focus_handle());
            }
            (
                s.level,
                s.pinned.clone(),
                s.hovered_seg,
                s.hovered_row.clone(),
                s.hovered_pin.clone(),
                s.measured_width.get(),
                s.seg_focus.clone(),
                s.pin_focus.clone(),
            )
        });

        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;

        let level_controlled = self.level.is_some();
        let active_level = self.level.unwrap_or(inner_level);
        let pinned_controlled = self.pinned.is_some();
        let active_pinned = self.pinned.clone().unwrap_or(inner_pinned);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top card header
        let head = div()
            .w_full()
            .pt(px(16.))
            .px(px(16.))
            .pb(px(0.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(icon_spark(look.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(self.title.clone()),
                    )
                    .when_some(self.subtitle.clone(), |d, sub| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(sub),
                        )
                    }),
            );

        // Segmented radio group
        let mut seg_group = div()
            .id(ElementId::from((self.id.clone(), "segmented")))
            .role(Role::RadioGroup)
            .aria_label("Autonomy")
            .w_full()
            .p(px(3.))
            .rounded(look.track_radius)
            .bg(look.track)
            .flex()
            .items_center()
            .test_support();

        for (idx, lvl) in AutonomyLevel::ALL.into_iter().enumerate() {
            let is_active = active_level == lvl;
            let is_hov = hovered_seg == Some(idx);
            let fh = seg_focus[idx].clone();
            let fh_c = fh.clone();
            let handles_k = seg_focus.clone();
            let st_h = state.clone();
            let st_c = state.clone();
            let st_k = state.clone();
            let cb_c = self.on_level_change.clone();
            let cb_k = self.on_level_change.clone();

            let seg_btn = div()
                .id(ElementId::from((self.id.clone(), format!("lvl-{idx}"))))
                .role(Role::RadioButton)
                .aria_label(lvl.label())
                .aria_toggled(if is_active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .flex_1()
                .min_w_0()
                .h(px(30.))
                .px(if narrow { px(6.) } else { px(10.) })
                .rounded(look.seg_radius)
                .when(is_active, |d| {
                    d.bg(look.thumb).shadow(look.thumb_shadow.clone())
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(if narrow { px(12.) } else { px(13.) })
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_active || is_hov {
                    look.ink
                } else {
                    look.muted
                })
                .whitespace_nowrap()
                .cursor(CursorStyle::PointingHand)
                .track_focus(&fh.tab_index(0).tab_stop(is_active))
                .on_hover(move |over, _, cx| {
                    st_h.update(cx, |s, cx| {
                        if *over {
                            if s.hovered_seg != Some(idx) {
                                s.hovered_seg = Some(idx);
                                cx.notify();
                            }
                        } else if s.hovered_seg == Some(idx) {
                            s.hovered_seg = None;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_c.focus(window, cx);
                    if !level_controlled {
                        st_c.update(cx, |s, cx| {
                            s.level = lvl;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &cb_c {
                        cb(lvl, window, cx);
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let target = match ev.keystroke.key.as_str() {
                        "right" | "down" => Some((idx + 1) % 3),
                        "left" | "up" => Some((idx + 2) % 3),
                        "home" => Some(0),
                        "end" => Some(2),
                        _ => None,
                    };
                    if let Some(next_idx) = target {
                        cx.stop_propagation();
                        handles_k[next_idx].focus(window, cx);
                        let next_lvl = AutonomyLevel::ALL[next_idx];
                        if !level_controlled {
                            st_k.update(cx, |s, cx| {
                                s.level = next_lvl;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &cb_k {
                            cb(next_lvl, window, cx);
                        }
                    }
                })
                .child(lvl.label())
                .test_support();

            seg_group = seg_group.child(seg_btn);
        }

        let top_card = div()
            .w_full()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .w_full()
                    .pt(px(14.))
                    .px(px(16.))
                    .pb(px(16.))
                    .child(seg_group),
            );

        // Partition actions into autonomous vs asks-first
        let mut own: Vec<&AgentAction> = Vec::new();
        let mut ask: Vec<&AgentAction> = Vec::new();
        for action in &self.actions {
            if asks_first(action, active_level, &active_pinned) {
                ask.push(action);
            } else {
                own.push(action);
            }
        }

        let build_group =
            |group_title: &'static str,
             items: Vec<&AgentAction>,
             empty_text: &'static str|
             -> AnyElement {
                let group_head = div()
                    .mx(px(8.))
                    .mb(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child(group_title)
                    .child(
                        div()
                            .min_w(px(18.))
                            .h(px(18.))
                            .px(px(5.))
                            .rounded(look.count_radius)
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_font.clone())
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(look.text)
                            .child(items.len().to_string()),
                    );

                let mut list = div().w_full().flex().flex_col().gap(px(4.));
                if items.is_empty() {
                    list = list.child(
                        div()
                            .w_full()
                            .min_h(px(42.))
                            .py(px(8.))
                            .px(px(12.))
                            .rounded(look.row_radius)
                            .bg(look.empty_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(empty_text),
                    );
                } else {
                    for action in items {
                        let is_pinned = active_pinned.iter().any(|p| p == &action.id);
                        let row_hov = hovered_row.as_ref() == Some(&action.id);
                        let pin_hov = hovered_pin.as_ref() == Some(&action.id);
                        let pin_fh = pin_focus_map.get(&action.id).cloned();
                        let pin_focused = pin_fh.as_ref().is_some_and(|fh| fh.is_focused(window));
                        let show_pin = is_pinned || row_hov || pin_hov || pin_focused;

                        let icon_el: AnyElement =
                            if let Some(im) = brand_icon_image(action.icon, look.dark) {
                                img(ImageSource::Render(im))
                                    .flex_none()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            } else {
                                icon_center_dot(look.muted)
                            };

                        let mut line = div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.5))
                                    .line_height(px(19.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(action.label.clone()),
                            );

                        if let Some(risk_label) = action.risk.label() {
                            let (bg, fg, glyph) = match action.risk {
                                ActionRisk::Risky => (
                                    look.risky_bg,
                                    look.risky_fg,
                                    icon_warning_triangle(look.risky_fg),
                                ),
                                ActionRisk::Destructive => (
                                    look.destructive_bg,
                                    look.destructive_fg,
                                    icon_destructive_octagon(look.destructive_fg),
                                ),
                                ActionRisk::Safe => unreachable!(),
                            };
                            line = line.child(
                                div()
                                    .flex_none()
                                    .h(px(20.))
                                    .pl(px(6.))
                                    .pr(px(8.))
                                    .rounded_full()
                                    .bg(bg)
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .whitespace_nowrap()
                                    .child(glyph)
                                    .child(risk_label),
                            );
                        }

                        let name_col = div().flex_1().min_w_0().flex().flex_col().child(line).when(
                            !narrow,
                            |d| {
                                d.when_some(action.detail.clone(), |d, detail| {
                                    d.child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(16.))
                                            .text_color(look.muted)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(detail),
                                    )
                                })
                            },
                        );

                        let st_ph = state.clone();
                        let st_pc = state.clone();
                        let aid_ph = action.id.clone();
                        let aid_pc = action.id.clone();
                        let current_pinned = active_pinned.clone();
                        let cb_pin = self.on_pinned_change.clone();

                        let pin_color = if is_pinned {
                            look.text
                        } else if pin_hov {
                            look.ink
                        } else {
                            look.faint
                        };
                        let pin_label = if is_pinned {
                            format!("Unlock {}", action.label)
                        } else {
                            format!("Lock {}", action.label)
                        };

                        let pin_btn = div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("pin-{}", action.id),
                            )))
                            .role(Role::Button)
                            .aria_label(SharedString::from(pin_label))
                            .aria_toggled(if is_pinned {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                            .flex_none()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded(look.pin_radius)
                            .when(pin_hov, |d| d.bg(look.chip))
                            .when(!show_pin, |d| d.opacity(0.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .when_some(pin_fh, |d, fh| d.track_focus(&fh))
                            .on_hover(move |over, _, cx| {
                                st_ph.update(cx, |s, cx| {
                                    if *over {
                                        s.hovered_pin = Some(aid_ph.clone());
                                    } else if s.hovered_pin.as_ref() == Some(&aid_ph) {
                                        s.hovered_pin = None;
                                    }
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let mut next = current_pinned.clone();
                                if let Some(pos) = next.iter().position(|id| id == &aid_pc) {
                                    next.remove(pos);
                                } else {
                                    next.push(aid_pc.clone());
                                }
                                if !pinned_controlled {
                                    st_pc.update(cx, |s, cx| {
                                        s.pinned = next.clone();
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &cb_pin {
                                    cb(&next, window, cx);
                                }
                            })
                            .child(icon_lock(is_pinned, pin_color))
                            .test_support();

                        let st_rh = state.clone();
                        let aid_rh = action.id.clone();
                        let row = div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("row-{}", action.id),
                            )))
                            .w_full()
                            .min_h(px(42.))
                            .py(px(4.))
                            .pl(px(14.))
                            .pr(px(6.))
                            .rounded(look.row_radius)
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .on_hover(move |over, _, cx| {
                                st_rh.update(cx, |s, cx| {
                                    if *over {
                                        s.hovered_row = Some(aid_rh.clone());
                                    } else if s.hovered_row.as_ref() == Some(&aid_rh) {
                                        s.hovered_row = None;
                                    }
                                    cx.notify();
                                });
                            })
                            .child(icon_el)
                            .child(name_col)
                            .child(pin_btn);

                        list = list.child(row);
                    }
                }

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(group_head)
                    .child(list)
                    .into_any_element()
            };

        let groups = div()
            .w_full()
            .pt(px(14.))
            .px(px(4.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(build_group(
                "Runs on its own",
                own,
                "Every action waits for you",
            ))
            .child(build_group(
                "Asks you first",
                ask,
                "The agent runs everything itself",
            ));

        let st_m = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_m.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(top_card)
            .child(groups)
            .test_support()
    }
}

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

/// 14×14 4-point sparkle + corner dot SVG in `--ui-adl-accent`.
fn icon_spark(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 14.0);
                    let mut star = PathBuilder::fill();
                    star.move_to(pt(6.2, 1.4));
                    star.cubic_bezier_to(pt(11.4, 7.6), pt(6.7, 5.8), pt(8.1, 7.1));
                    star.cubic_bezier_to(pt(6.2, 13.0), pt(8.1, 8.1), pt(6.7, 9.4));
                    star.cubic_bezier_to(pt(1.0, 7.6), pt(5.7, 9.4), pt(4.3, 8.1));
                    star.cubic_bezier_to(pt(6.2, 1.4), pt(4.3, 7.1), pt(5.7, 5.8));
                    star.close();
                    if let Ok(p) = star.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(pt(11.6, 2.8), b.size.width * (1.25 / 14.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Default 16×16 action icon: centered 2.4px dot in `--ui-adl-muted`.
fn icon_center_dot(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    paint_circle(b.center(), px(2.4), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 12×12 triangle warning icon for `ActionRisk::Risky`.
fn icon_warning_triangle(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.15 / 12.0);
                    let mut tri = PathBuilder::stroke(sw);
                    tri.move_to(pt(6.0, 1.7));
                    tri.line_to(pt(10.7, 9.8));
                    tri.line_to(pt(1.3, 9.8));
                    tri.close();
                    if let Ok(p) = tri.build() {
                        window.paint_path(p, color);
                    }
                    let mut stem = PathBuilder::stroke(sw);
                    stem.move_to(pt(6.0, 4.6));
                    stem.line_to(pt(6.0, 7.0));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(pt(6.0, 8.4), b.size.width * (0.6 / 12.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 12×12 octagon alert icon for `ActionRisk::Destructive`.
fn icon_destructive_octagon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.15 / 12.0);
                    let mut oct = PathBuilder::stroke(sw);
                    oct.move_to(pt(4.1, 1.4));
                    oct.line_to(pt(7.9, 1.4));
                    oct.line_to(pt(10.6, 4.1));
                    oct.line_to(pt(10.6, 7.9));
                    oct.line_to(pt(7.9, 10.6));
                    oct.line_to(pt(4.1, 10.6));
                    oct.line_to(pt(1.4, 7.9));
                    oct.line_to(pt(1.4, 4.1));
                    oct.close();
                    if let Ok(p) = oct.build() {
                        window.paint_path(p, color);
                    }
                    let mut stem = PathBuilder::stroke(sw);
                    stem.move_to(pt(6.0, 3.8));
                    stem.line_to(pt(6.0, 6.6));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(pt(6.0, 8.3), b.size.width * (0.6 / 12.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 14×14 closed or open padlock icon for the row lock button.
fn icon_lock(locked: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 14.0);
                    let sw = b.size.width * (1.3 / 14.0);
                    // Lock body
                    let mut body = PathBuilder::stroke(sw);
                    body.move_to(pt(3.0, 6.5));
                    body.line_to(pt(11.0, 6.5));
                    body.line_to(pt(11.0, 12.0));
                    body.line_to(pt(3.0, 12.0));
                    body.close();
                    if let Ok(p) = body.build() {
                        window.paint_path(p, color);
                    }
                    // Shackle
                    let mut shackle = PathBuilder::stroke(sw);
                    if locked {
                        shackle.move_to(pt(4.5, 6.5));
                        shackle.line_to(pt(4.5, 4.5));
                        shackle.cubic_bezier_to(pt(7.0, 2.0), pt(4.5, 3.1), pt(5.6, 2.0));
                        shackle.cubic_bezier_to(pt(9.5, 4.5), pt(8.4, 2.0), pt(9.5, 3.1));
                        shackle.line_to(pt(9.5, 6.5));
                    } else {
                        shackle.move_to(pt(4.5, 6.5));
                        shackle.line_to(pt(4.5, 4.5));
                        shackle.cubic_bezier_to(pt(7.0, 2.0), pt(4.5, 3.1), pt(5.6, 2.0));
                        shackle.cubic_bezier_to(pt(9.4, 3.8), pt(8.3, 2.0), pt(9.2, 2.8));
                    }
                    if let Ok(p) = shackle.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
