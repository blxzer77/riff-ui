//! riff-uiux `ProjectCard`: compact two-line project summary that unfolds to
//! reveal a segmented progress ring, linked subtask checklist, people filter,
//! and inline status picker.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::f32::consts::PI;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, mix, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_VISIBLE_MEMBERS, MAX_WIDTH};

/// Status badge color tone (and built-in icon shape) in [`ProjectCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectTone {
    Red,
    Amber,
    Green,
    Blue,
    Violet,
    #[default]
    Gray,
}

/// One status option shown in the badge and status picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectStatus {
    pub id: SharedString,
    pub label: SharedString,
    pub tone: ProjectTone,
}

impl ProjectStatus {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tone: ProjectTone,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone,
        }
    }

    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("todo", "To do", ProjectTone::Violet),
            Self::new("progress", "In progress", ProjectTone::Amber),
            Self::new("review", "In review", ProjectTone::Blue),
            Self::new("done", "Done", ProjectTone::Green),
        ]
    }
}

/// One subtask represented both as a segment in the ring and a row when open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTask {
    pub id: SharedString,
    pub label: SharedString,
    pub done: bool,
    pub assignee: Option<SharedString>,
}

impl ProjectTask {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            done: false,
            assignee: None,
        }
    }

    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    pub fn assignee(mut self, name: impl Into<SharedString>) -> Self {
        self.assignee = Some(name.into());
        self
    }
}

/// Team member avatar displayed in the card header and linked to subtasks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectMember {
    pub name: SharedString,
}

impl ProjectMember {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into() }
    }
}

/// How [`ProjectCard`] unfolds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectTrigger {
    #[default]
    Hover,
    Click,
}

pub type TasksChangeHandler = Rc<dyn Fn(&[ProjectTask], &mut Window, &mut App) + 'static>;
pub type StatusChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
pub type OpenChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type ActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

struct CardState {
    open: bool,
    done_overrides: HashMap<String, bool>,
    status_override: Option<SharedString>,
    status_picker: bool,
    hot_task: Option<String>,
    hover_member: Option<SharedString>,
    pinned_member: Option<SharedString>,
    hover_status: bool,
    hover_action: bool,
    hover_option: Option<SharedString>,
}

pub(crate) fn member_hue(name: &str) -> u32 {
    name.encode_utf16()
        .fold(7u32, |acc, unit| (acc * 31 + u32::from(unit)) % 360)
}

pub(crate) fn member_initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    out
}

/// Project summary card with a segmented progress ring, linked subtask checklist,
/// people filter, and inline status picker.
#[derive(IntoElement)]
pub struct ProjectCard {
    id: ElementId,
    title: SharedString,
    tasks: Vec<ProjectTask>,
    statuses: Vec<ProjectStatus>,
    status: Option<SharedString>,
    due: Option<SharedString>,
    members: Vec<ProjectMember>,
    action: Option<(SharedString, ActionHandler)>,
    hint: Option<SharedString>,
    trigger: ProjectTrigger,
    controlled_open: Option<bool>,
    default_open: bool,
    on_tasks_change: Option<TasksChangeHandler>,
    on_status_change: Option<StatusChangeHandler>,
    on_open_change: Option<OpenChangeHandler>,
}

impl ProjectCard {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        tasks: impl IntoIterator<Item = ProjectTask>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            tasks: tasks.into_iter().collect(),
            statuses: ProjectStatus::defaults(),
            status: None,
            due: None,
            members: Vec::new(),
            action: None,
            hint: None,
            trigger: ProjectTrigger::Hover,
            controlled_open: None,
            default_open: false,
            on_tasks_change: None,
            on_status_change: None,
            on_open_change: None,
        }
    }

    pub fn statuses(mut self, statuses: impl IntoIterator<Item = ProjectStatus>) -> Self {
        let list: Vec<_> = statuses.into_iter().collect();
        if !list.is_empty() {
            self.statuses = list;
        }
        self
    }

    pub fn status(mut self, status_id: impl Into<SharedString>) -> Self {
        self.status = Some(status_id.into());
        self
    }

    pub fn due(mut self, due: impl Into<SharedString>) -> Self {
        self.due = Some(due.into());
        self
    }

    pub fn members(mut self, members: impl IntoIterator<Item = ProjectMember>) -> Self {
        self.members = members.into_iter().collect();
        self
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn trigger(mut self, trigger: ProjectTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.controlled_open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_tasks_change(
        mut self,
        handler: impl Fn(&[ProjectTask], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_tasks_change = Some(Rc::new(handler));
        self
    }

    pub fn on_status_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_status_change = Some(Rc::new(handler));
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ProjectCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_open = self.default_open;

        let state: Entity<CardState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                CardState {
                    open: init_open,
                    done_overrides: HashMap::new(),
                    status_override: None,
                    status_picker: false,
                    hot_task: None,
                    hover_member: None,
                    pinned_member: None,
                    hover_status: false,
                    hover_action: false,
                    hover_option: None,
                }
            });

        let snap = state.read(cx);
        let is_open = self.controlled_open.unwrap_or(snap.open);
        let done_overrides = snap.done_overrides.clone();
        let status_override = snap.status_override.clone();
        let status_picker = snap.status_picker;
        let hot_task = snap.hot_task.clone();
        let active_member = snap
            .hover_member
            .clone()
            .or_else(|| snap.pinned_member.clone());
        let pinned_member = snap.pinned_member.clone();
        let hover_status = snap.hover_status;
        let hover_action = snap.hover_action;
        let hover_option = snap.hover_option.clone();

        // Deduplicate task keys just like project-card.tsx (`id`, `id#1`, ...)
        let mut counts: HashMap<String, usize> = HashMap::new();
        let tasks_resolved: Vec<(String, ProjectTask)> = self
            .tasks
            .iter()
            .map(|t| {
                let c = counts.entry(t.id.to_string()).or_insert(0);
                let key = if *c == 0 {
                    t.id.to_string()
                } else {
                    format!("{}#{}", t.id, *c)
                };
                *c += 1;
                let done = if self.on_tasks_change.is_some() {
                    t.done
                } else {
                    done_overrides.get(&key).copied().unwrap_or(t.done)
                };
                (key, ProjectTask { done, ..t.clone() })
            })
            .collect();

        let done_count = tasks_resolved.iter().filter(|(_, t)| t.done).count();
        let chosen_status_id = if self.on_status_change.is_some() {
            self.status.as_ref()
        } else {
            status_override.as_ref().or(self.status.as_ref())
        };
        let active_status = chosen_status_id
            .and_then(|id| self.statuses.iter().find(|s| &s.id == id))
            .or_else(|| self.statuses.first())
            .cloned();

        let matches_filter = |t: &ProjectTask| -> bool {
            active_member
                .as_ref()
                .is_none_or(|m| t.assignee.as_ref() == Some(m))
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Segmented progress ring (32x32)
        let segs: Vec<RingSegment> = tasks_resolved
            .iter()
            .map(|(k, t)| RingSegment {
                done: t.done,
                hot: hot_task.as_deref() == Some(k.as_str()),
                dim: !matches_filter(t),
            })
            .collect();

        let ring_el = div()
            .relative()
            .flex_none()
            .w(px(32.))
            .h(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .child(progress_ring_canvas(segs, look.ring, look.ink, look.muted))
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(11.5))
                    .text_color(look.ink)
                    .child(done_count.to_string()),
            );

        // Status chip + due date
        let mut sub_row = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .h(px(20.))
            .mt(px(1.))
            .overflow_hidden()
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(look.muted);

        if let Some(st) = &active_status {
            let tone = look.tone(st.tone);
            let is_on = status_picker || (is_open && hover_status);
            let st_h = state.clone();
            let st_c = state.clone();

            let chip = div()
                .id(ElementId::from((self.id.clone(), "status-btn")))
                .role(Role::Button)
                .aria_label(st.label.clone())
                .test_support()
                .flex()
                .flex_shrink(1.0)
                .min_w_0()
                .max_w_full()
                .items_center()
                .gap(px(4.))
                .h(px(20.))
                .pl(px(5.))
                .pr(px(7.))
                .rounded(look.status_radius)
                .bg(if is_on { tone.bg_on } else { tone.bg })
                .font_weight(FontWeight::MEDIUM)
                .text_color(tone.fg)
                .when(is_open, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                s.hover_status = *h;
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_c.update(cx, |s, cx| {
                                s.status_picker = !s.status_picker;
                                cx.notify();
                            });
                        })
                })
                .child(status_icon(st.tone, tone.fg))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(st.label.clone()),
                );
            sub_row = sub_row.child(chip);
        }

        if let Some(due) = &self.due {
            sub_row = sub_row.child(
                div()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(format!("Due {due}")),
            );
        }

        let titles = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(sub_row);

        // People stack
        let people_el = if !self.members.is_empty() {
            let mut row = div().flex().flex_none().items_center();
            for (idx, m) in self.members.iter().take(MAX_VISIBLE_MEMBERS).enumerate() {
                let (bg, fg) = look.avatar_colors(member_hue(&m.name));
                let is_on = active_member.as_ref() == Some(&m.name);
                let is_off = active_member.is_some() && !is_on;
                let is_pinned = pinned_member.as_ref() == Some(&m.name);

                let st_h = state.clone();
                let st_c = state.clone();
                let name_h = m.name.clone();
                let name_c = m.name.clone();

                let av = div()
                    .id(ElementId::from((self.id.clone(), format!("member-{idx}"))))
                    .role(Role::Button)
                    .aria_label(format!("Only {}'s subtasks", m.name))
                    .test_support()
                    .when(idx > 0, |d| d.ml(px(-6.)))
                    .w(px(20.))
                    .h(px(20.))
                    .rounded_full()
                    .bg(bg)
                    .shadow(if is_pinned {
                        look.avatar_ring_pinned.clone()
                    } else {
                        look.avatar_ring.clone()
                    })
                    .when(is_off, |d| d.opacity(0.4))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(9.))
                    .text_color(fg)
                    .when(is_open, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_h.update(cx, |s, cx| {
                                    s.hover_member = if *h { Some(name_h.clone()) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_c.update(cx, |s, cx| {
                                    if s.pinned_member.as_ref() == Some(&name_c) {
                                        s.pinned_member = None;
                                    } else {
                                        s.pinned_member = Some(name_c.clone());
                                    }
                                    cx.notify();
                                });
                            })
                    })
                    .child(member_initials(&m.name));
                row = row.child(av);
            }
            if self.members.len() > MAX_VISIBLE_MEMBERS {
                let extra = self.members.len() - MAX_VISIBLE_MEMBERS;
                row = row.child(
                    div()
                        .ml(px(-5.))
                        .px(px(3.))
                        .min_w(px(20.))
                        .h(px(20.))
                        .rounded(px(10.))
                        .bg(look.well)
                        .shadow(look.avatar_ring.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(tnum_font)
                        .text_size(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(9.))
                        .text_color(look.text)
                        .child(format!("+{}", format_grouped(extra as u64))),
                );
            }
            Some(row)
        } else {
            None
        };

        // Header click toggles open
        let st_toggle = state.clone();
        let on_open_c = self.on_open_change.clone();
        let head = div()
            .id(ElementId::from((self.id.clone(), "head")))
            .role(Role::Button)
            .aria_label(self.title.clone())
            .test_support()
            .relative()
            .flex()
            .items_center()
            .gap(px(10.))
            .py(px(10.))
            .px(px(12.))
            .rounded(look.card_radius)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                let next = !is_open;
                st_toggle.update(cx, |s, cx| {
                    s.open = next;
                    if !next {
                        s.status_picker = false;
                        s.hot_task = None;
                        s.hover_member = None;
                    }
                    cx.notify();
                });
                if let Some(cb) = &on_open_c {
                    cb(next, window, cx);
                }
            })
            .child(ring_el)
            .child(titles)
            .when_some(people_el, |d, p| d.child(p));

        let mut card = div()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .child(head);

        if is_open {
            let mut body = div().px(px(12.));

            if status_picker {
                let mut opts = div().flex().flex_wrap().gap(px(4.)).pb(px(10.));
                for opt in &self.statuses {
                    let tone = look.tone(opt.tone);
                    let selected = active_status.as_ref().is_some_and(|a| a.id == opt.id);
                    let is_hov = hover_option.as_ref() == Some(&opt.id);
                    let st_h = state.clone();
                    let st_c = state.clone();
                    let oid_h = opt.id.clone();
                    let oid_c = opt.id.clone();
                    let on_status_c = self.on_status_change.clone();

                    let ring_shadow = if selected {
                        vec![BoxShadow {
                            color: mix(Hsla::transparent_black(), tone.fg, 0.34),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(1.),
                            inset: true,
                        }]
                    } else {
                        Vec::new()
                    };

                    opts = opts.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("status-opt-{}", opt.id),
                            )))
                            .role(Role::Button)
                            .aria_label(opt.label.clone())
                            .test_support()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .h(px(24.))
                            .pl(px(7.))
                            .pr(px(9.))
                            .rounded(look.option_radius)
                            .bg(if selected || is_hov {
                                tone.bg_on
                            } else {
                                tone.bg
                            })
                            .shadow(ring_shadow)
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .text_color(tone.fg)
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_h.update(cx, |s, cx| {
                                    s.hover_option = if *h { Some(oid_h.clone()) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_c.update(cx, |s, cx| {
                                    s.status_override = Some(oid_c.clone());
                                    s.status_picker = false;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_status_c {
                                    cb(&oid_c, window, cx);
                                }
                            })
                            .child(status_icon(opt.tone, tone.fg))
                            .child(opt.label.clone()),
                    );
                }
                body = body.child(opts);
            }

            if !tasks_resolved.is_empty() {
                let all_resolved = Rc::new(tasks_resolved.clone());
                let mut list = div()
                    .border_t_1()
                    .border_color(look.line)
                    .py(px(8.))
                    .flex()
                    .flex_col();

                for (key, task) in &tasks_resolved {
                    let is_hot = hot_task.as_deref() == Some(key.as_str());
                    let is_dim = !matches_filter(task);
                    let member_opt = task
                        .assignee
                        .as_ref()
                        .and_then(|a| self.members.iter().find(|m| &m.name == a));

                    let st_h = state.clone();
                    let st_c = state.clone();
                    let k_h = key.clone();
                    let k_c = key.clone();
                    let list_c = all_resolved.clone();
                    let on_tasks_c = self.on_tasks_change.clone();

                    let mut row = div()
                        .id(ElementId::from((self.id.clone(), format!("task-{key}"))))
                        .role(Role::CheckBox)
                        .aria_label(task.label.clone())
                        .test_support()
                        .mx(px(-6.))
                        .px(px(6.))
                        .h(px(30.))
                        .rounded(look.task_radius)
                        .when(is_hot, |d| d.bg(look.well))
                        .when(is_dim, |d| d.opacity(0.35))
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .text_color(if task.done { look.muted } else { look.text })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                s.hot_task = if *h { Some(k_h.clone()) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let next_tasks: Vec<ProjectTask> = list_c
                                .iter()
                                .map(|(tk, t)| {
                                    if tk == &k_c {
                                        ProjectTask {
                                            done: !t.done,
                                            ..t.clone()
                                        }
                                    } else {
                                        t.clone()
                                    }
                                })
                                .collect();
                            st_c.update(cx, |s, cx| {
                                for ((tk, _), nt) in list_c.iter().zip(next_tasks.iter()) {
                                    s.done_overrides.insert(tk.clone(), nt.done);
                                }
                                cx.notify();
                            });
                            if let Some(cb) = &on_tasks_c {
                                cb(&next_tasks, window, cx);
                            }
                        })
                        .child(task_check_icon(
                            task.done,
                            is_hot,
                            look.checkbox_ring,
                            look.muted,
                            look.ink,
                            look.card,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(task.label.clone()),
                        );

                    if let Some(m) = member_opt
                        && is_hot
                    {
                        let (bg, fg) = look.avatar_colors(member_hue(&m.name));
                        row = row.child(
                            div()
                                .flex_none()
                                .w(px(18.))
                                .h(px(18.))
                                .rounded_full()
                                .bg(bg)
                                .shadow(look.avatar_ring.clone())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(8.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(8.))
                                .text_color(fg)
                                .child(member_initials(&m.name)),
                        );
                    }

                    list = list.child(row);
                }

                body = body.child(list);
            }

            card = card.child(body);
        }

        // Tray footer when open
        let foot = if is_open {
            let caption: AnyElement = if let Some((_, qt)) = tasks_resolved
                .iter()
                .find(|(k, _)| hot_task.as_deref() == Some(k.as_str()))
            {
                if let Some(assignee) = &qt.assignee {
                    let prefix = if qt.done { "Done by " } else { "Assigned to " };
                    div()
                        .flex()
                        .items_center()
                        .child(prefix)
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(assignee.clone()),
                        )
                        .into_any_element()
                } else {
                    div()
                        .child(if qt.done { "Done" } else { "Nobody on it yet" })
                        .into_any_element()
                }
            } else if let Some(person) = &active_member {
                let matching: Vec<_> = tasks_resolved
                    .iter()
                    .filter(|(_, t)| t.assignee.as_ref() == Some(person))
                    .collect();
                let p_done = matching.iter().filter(|(_, t)| t.done).count();
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(person.clone()),
                    )
                    .child(format!(
                        " · {} of {} done",
                        format_grouped(p_done as u64),
                        format_grouped(matching.len() as u64)
                    ))
                    .into_any_element()
            } else {
                let left = tasks_resolved.len().saturating_sub(done_count);
                let text = self.hint.clone().unwrap_or_else(|| {
                    if left == 0 {
                        "All done".into()
                    } else {
                        format!("{} left", format_grouped(left as u64)).into()
                    }
                });
                div().child(text).into_any_element()
            };

            let mut foot_row = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(38.))
                .pt(px(4.))
                .pr(px(4.))
                .pl(px(10.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .child(caption),
                );

            if let Some((label, handler)) = self.action {
                let st_h = state.clone();
                let fg = if hover_action { look.ink } else { look.text };
                foot_row = foot_row.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "action")))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(26.))
                        .pl(px(8.))
                        .pr(px(6.))
                        .rounded(look.action_radius)
                        .when(hover_action, |d| d.bg(look.card))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .text_color(fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                s.hover_action = *h;
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| handler(window, cx))
                        .child(label)
                        .child(arrow_icon(fg)),
                );
            }

            Some(foot_row)
        } else {
            None
        };

        let st_root_h = state.clone();
        let on_open_h = self.on_open_change.clone();
        let hover_mode = self.trigger == ProjectTrigger::Hover;

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .when(hover_mode && self.controlled_open.is_none(), |d| {
                d.on_hover(move |h, window, cx| {
                    let hovered = *h;
                    st_root_h.update(cx, |s, cx| {
                        s.open = hovered;
                        if !hovered {
                            s.status_picker = false;
                            s.hot_task = None;
                            s.hover_member = None;
                        }
                        cx.notify();
                    });
                    if let Some(cb) = &on_open_h {
                        cb(hovered, window, cx);
                    }
                })
            })
            .child(card)
            .when_some(foot, |d, f| d.child(f))
    }
}

#[derive(Clone, Copy)]
struct RingSegment {
    done: bool,
    hot: bool,
    dim: bool,
}

fn progress_ring_canvas(segs: Vec<RingSegment>, ring: Hsla, ink: Hsla, muted: Hsla) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| (),
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let n = segs.len();
                    if n == 0 {
                        return;
                    }
                    let c = b.center();
                    let scale = b.size.width / 32.0;
                    let r = scale * 12.5;
                    let gap = if n > 1 {
                        (0.35 / n as f32).min(0.055)
                    } else {
                        0.0
                    };
                    let step = 1.0 / n as f32;

                    for (i, seg) in segs.iter().enumerate() {
                        let sw = scale * if seg.hot { 4.5 } else { 3.0 };
                        let mut color = if seg.done {
                            ink
                        } else if seg.hot {
                            muted
                        } else {
                            ring
                        };
                        if seg.dim {
                            color.a *= 0.30;
                        }
                        if n == 1 {
                            stroke_full_circle(c, r, sw, color, window);
                        } else {
                            let t0 = i as f32 * step + gap * 0.5;
                            let t1 = (i as f32 + 1.0) * step - gap * 0.5;
                            stroke_arc_capped(c, r, t0, t1, sw, color, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn stroke_full_circle(c: Point<Pixels>, r: Pixels, sw: Pixels, color: Hsla, window: &mut Window) {
    let mut pb = PathBuilder::stroke(sw);
    pb.move_to(point(c.x + r, c.y));
    pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y + r));
    pb.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
    pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y - r));
    pb.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
    if let Ok(p) = pb.build() {
        window.paint_path(p, color);
    }
}

fn stroke_arc_capped(
    c: Point<Pixels>,
    r: Pixels,
    t0: f32,
    t1: f32,
    sw: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let a0 = t0 * 2.0 * PI - PI * 0.5;
    let a1 = t1 * 2.0 * PI - PI * 0.5;
    let span = a1 - a0;
    if span <= 0.001 {
        return;
    }
    let pt_at = |a: f32| point(c.x + r * a.cos(), c.y + r * a.sin());
    let steps = ((span / (PI * 0.45)).ceil() as usize).max(1);
    let mut pb = PathBuilder::stroke(sw);
    let p_start = pt_at(a0);
    pb.move_to(p_start);
    for k in 1..=steps {
        let a = a0 + span * (k as f32 / steps as f32);
        pb.arc_to(point(r, r), px(0.), false, true, pt_at(a));
    }
    if let Ok(p) = pb.build() {
        window.paint_path(p, color);
    }
    paint_circle(p_start, sw * 0.5, color, window);
    paint_circle(pt_at(a1), sw * 0.5, color, window);
}

fn p12(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 12.0),
        b.origin.y + b.size.height * (y / 12.0),
    )
}

fn status_icon(tone: ProjectTone, color: Hsla) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let sw = b.size.width * (1.5 / 12.0);
                    let r = b.size.width * (4.25 / 12.0);
                    let c = b.center();
                    match tone {
                        ProjectTone::Gray | ProjectTone::Violet => {
                            // 6 dashed arcs around r=4.25
                            let dashes = 6usize;
                            for i in 0..dashes {
                                let t0 = i as f32 / dashes as f32;
                                let t1 = t0 + 0.5 / dashes as f32;
                                stroke_arc_capped(c, r, t0, t1, sw, color, window);
                            }
                        }
                        ProjectTone::Amber => {
                            stroke_full_circle(c, r, sw, color, window);
                            let ri = b.size.width * (2.6 / 12.0);
                            let mut fb = PathBuilder::fill();
                            fb.move_to(p12(b, 6.0, 3.4));
                            fb.arc_to(point(ri, ri), px(0.), false, true, p12(b, 6.0, 8.6));
                            fb.close();
                            if let Ok(p) = fb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        ProjectTone::Blue => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p12(b, 1.2, 6.0));
                            pb.cubic_bezier_to(
                                p12(b, 6.0, 2.7),
                                p12(b, 2.5, 3.6),
                                p12(b, 4.1, 2.7),
                            );
                            pb.cubic_bezier_to(
                                p12(b, 10.8, 6.0),
                                p12(b, 7.9, 2.7),
                                p12(b, 9.5, 3.6),
                            );
                            pb.cubic_bezier_to(
                                p12(b, 6.0, 9.3),
                                p12(b, 9.5, 8.4),
                                p12(b, 7.9, 9.3),
                            );
                            pb.cubic_bezier_to(
                                p12(b, 1.2, 6.0),
                                p12(b, 4.1, 9.3),
                                p12(b, 2.5, 8.4),
                            );
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(c, b.size.width * (1.4 / 12.0), color, window);
                        }
                        ProjectTone::Green => {
                            stroke_full_circle(c, r, sw, color, window);
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p12(b, 4.1, 6.1));
                            pb.line_to(p12(b, 5.4, 7.4));
                            pb.line_to(p12(b, 7.9, 4.7));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        ProjectTone::Red => {
                            stroke_full_circle(c, r, sw, color, window);
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p12(b, 6.0, 3.8));
                            pb.line_to(p12(b, 6.0, 6.4));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(p12(b, 6.0, 8.2), sw * 0.5, color, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn arrow_icon(color: Hsla) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 12.0));
                    pb.move_to(p12(b, 2.5, 6.0));
                    pb.line_to(p12(b, 9.5, 6.0));
                    pb.move_to(p12(b, 6.5, 3.0));
                    pb.line_to(p12(b, 9.5, 6.0));
                    pb.line_to(p12(b, 6.5, 9.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn task_check_icon(
    done: bool,
    hot: bool,
    ring_col: Hsla,
    muted: Hsla,
    ink: Hsla,
    card_bg: Hsla,
) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let c = b.center();
                    if done {
                        paint_circle(c, b.size.width * (7.0 / 16.0), ink, window);
                        let p16 = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 16.0),
                                b.origin.y + b.size.height * (y / 16.0),
                            )
                        };
                        let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 16.0));
                        pb.move_to(p16(5.2, 8.2));
                        pb.line_to(p16(7.1, 10.1));
                        pb.line_to(p16(10.8, 6.1));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, card_bg);
                        }
                    } else {
                        stroke_full_circle(
                            c,
                            b.size.width * (6.3 / 16.0),
                            b.size.width * (1.4 / 16.0),
                            if hot { muted } else { ring_col },
                            window,
                        );
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
