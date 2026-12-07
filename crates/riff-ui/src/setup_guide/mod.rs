//! riff-uiux `SetupGuide`: onboarding panel with a progress bar and collapsible
//! task groups whose tasks unlock sequentially and strike through when done.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{hex, paint_circle};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

const AUTO_ADVANCE_MS: u64 = 420;

/// One task inside a [`SetupGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupTask {
    pub id: SharedString,
    pub label: SharedString,
    pub done: bool,
}

impl SetupTask {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            done: false,
        }
    }

    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }
}

/// A collapsible group of sequential onboarding tasks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupGroup {
    pub id: SharedString,
    pub title: SharedString,
    pub tasks: Vec<SetupTask>,
}

impl SetupGroup {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        tasks: impl IntoIterator<Item = SetupTask>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            tasks: tasks.into_iter().collect(),
        }
    }
}

pub type SimpleHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type ChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskState {
    Done,
    Current,
    Locked,
}

#[derive(Clone, PartialEq, Eq)]
enum HoverTarget {
    Edit,
    Minimize,
    Close,
    Task(SharedString),
}

struct GuideState {
    done: Vec<SharedString>,
    open_group: Option<SharedString>,
    minimized: bool,
    hovered: Option<HoverTarget>,
    advance_gen: u64,
}

impl GuideState {
    fn new(groups: &[SetupGroup], minimized: bool) -> Self {
        let mut done = Vec::new();
        for g in groups {
            for t in &g.tasks {
                if t.done && !done.contains(&t.id) {
                    done.push(t.id.clone());
                }
            }
        }
        let open_group = groups
            .iter()
            .find(|g| g.tasks.iter().any(|t| !done.contains(&t.id)))
            .map(|g| g.id.clone());
        Self {
            done,
            open_group,
            minimized,
            hovered: None,
            advance_gen: 0,
        }
    }

    fn toggle_task(
        &mut self,
        groups: &[SetupGroup],
        group_id: &SharedString,
        task_id: &SharedString,
        reduce_motion: bool,
        cx: &mut Context<Self>,
    ) -> Vec<SharedString> {
        if let Some(pos) = self.done.iter().position(|id| id == task_id) {
            self.done.remove(pos);
        } else {
            self.done.push(task_id.clone());
        }
        let snapshot = self.done.clone();

        let group_finished = groups
            .iter()
            .find(|g| &g.id == group_id)
            .is_some_and(|g| g.tasks.iter().all(|t| self.done.contains(&t.id)));

        if group_finished {
            let next_open = groups
                .iter()
                .find(|g| g.tasks.iter().any(|t| !self.done.contains(&t.id)))
                .map(|g| g.id.clone());
            self.advance_gen = self.advance_gen.wrapping_add(1);
            let gen_id = self.advance_gen;
            if reduce_motion {
                self.open_group = next_open;
            } else {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(AUTO_ADVANCE_MS))
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        if s.advance_gen == gen_id {
                            s.open_group = next_open;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        cx.notify();
        snapshot
    }
}

/// Onboarding panel with a progress bar and collapsible sequential task groups.
#[derive(IntoElement)]
pub struct SetupGuide {
    id: ElementId,
    title: SharedString,
    groups: Vec<SetupGroup>,
    on_edit: Option<SimpleHandler>,
    on_close: Option<SimpleHandler>,
    on_change: Option<ChangeHandler>,
    minimized: bool,
    reduce_motion: bool,
}

impl SetupGuide {
    pub fn new(id: impl Into<ElementId>, groups: impl IntoIterator<Item = SetupGroup>) -> Self {
        Self {
            id: id.into(),
            title: "Setup guide".into(),
            groups: groups.into_iter().collect(),
            on_edit: None,
            on_close: None,
            on_change: None,
            minimized: false,
            reduce_motion: false,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn on_edit(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn initially_minimized(mut self, minimized: bool) -> Self {
        self.minimized = minimized;
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }
}

impl RenderOnce for SetupGuide {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_groups = self.groups.clone();
        let init_min = self.minimized;

        let state: Entity<GuideState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                GuideState::new(&init_groups, init_min)
            });

        let snap = state.read(cx);
        let done = snap.done.clone();
        let open_group = snap.open_group.clone();
        let minimized = snap.minimized;
        let hovered = snap.hovered.clone();

        let total_tasks: usize = self.groups.iter().map(|g| g.tasks.len()).sum();
        let done_tasks: usize = self
            .groups
            .iter()
            .flat_map(|g| g.tasks.iter())
            .filter(|t| done.contains(&t.id))
            .count();
        let progress = if total_tasks > 0 {
            (done_tasks as f32 / total_tasks as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .mr(px(-4.));

        if let Some(on_edit) = self.on_edit.clone() {
            let st_h = state.clone();
            let is_hov = hovered == Some(HoverTarget::Edit);
            actions = actions.child(
                div()
                    .id(ElementId::from((self.id.clone(), "edit")))
                    .role(Role::Button)
                    .aria_label("Edit")
                    .test_support()
                    .py(px(2.))
                    .px(px(6.))
                    .rounded(look.edit_radius)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(if is_hov {
                        Hsla {
                            a: look.edit_fg.a * 0.75,
                            ..look.edit_fg
                        }
                    } else {
                        look.edit_fg
                    })
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hovered = if *h { Some(HoverTarget::Edit) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| on_edit(window, cx))
                    .child("Edit"),
            );
        }

        // Minimize / Expand button
        {
            let st_h = state.clone();
            let st_c = state.clone();
            let is_hov = hovered == Some(HoverTarget::Minimize);
            let fg = if is_hov { look.ink } else { look.icon };
            actions = actions.child(
                div()
                    .id(ElementId::from((self.id.clone(), "minimize")))
                    .role(Role::Button)
                    .aria_label(if minimized {
                        "Expand setup guide"
                    } else {
                        "Minimize setup guide"
                    })
                    .test_support()
                    .w(px(26.))
                    .h(px(26.))
                    .rounded(look.icon_btn_radius)
                    .when(is_hov, |d| d.bg(look.icon_hover_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hovered = if *h {
                                Some(HoverTarget::Minimize)
                            } else {
                                None
                            };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_c.update(cx, |s, cx| {
                            s.minimized = !s.minimized;
                            cx.notify();
                        });
                    })
                    .child(if minimized {
                        icon_expand(fg)
                    } else {
                        icon_minimize(fg)
                    }),
            );
        }

        if let Some(on_close) = self.on_close.clone() {
            let st_h = state.clone();
            let is_hov = hovered == Some(HoverTarget::Close);
            let fg = if is_hov { look.ink } else { look.icon };
            actions = actions.child(
                div()
                    .id(ElementId::from((self.id.clone(), "close")))
                    .role(Role::Button)
                    .aria_label("Close setup guide")
                    .test_support()
                    .w(px(26.))
                    .h(px(26.))
                    .rounded(look.icon_btn_radius)
                    .when(is_hov, |d| d.bg(look.icon_hover_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hovered = if *h { Some(HoverTarget::Close) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| on_close(window, cx))
                    .child(icon_close(fg)),
            );
        }

        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(22.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(actions);

        let track = div()
            .h(px(5.))
            .mt(px(10.))
            .mx(px(8.))
            .mb(px(8.))
            .rounded(px(3.))
            .overflow_hidden()
            .bg(look.track)
            .child(
                div()
                    .h_full()
                    .w(relative(progress))
                    .rounded(px(3.))
                    .bg(look.accent),
            );

        let mut groups_col = div().flex().flex_col();
        let all_groups = Rc::new(self.groups);

        for group in all_groups.iter() {
            let is_open = open_group.as_ref() == Some(&group.id);
            let is_done = group.tasks.iter().all(|t| done.contains(&t.id));
            let first_undone = group.tasks.iter().position(|t| !done.contains(&t.id));

            let st_toggle = state.clone();
            let gid_toggle = group.id.clone();

            let title_el = div()
                .relative()
                .min_w_0()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(20.))
                .text_color(look.ink)
                .child(group.title.clone())
                .when(is_done, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(relative(0.52))
                            .h(px(1.5))
                            .rounded(px(1.))
                            .bg(look.ink),
                    )
                });

            let group_head = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("group-{}", group.id),
                )))
                .role(Role::Button)
                .aria_label(group.title.clone())
                .test_support()
                .w_full()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .py(px(11.))
                .px(px(12.))
                .rounded(look.group_radius)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_toggle.update(cx, |s, cx| {
                        s.advance_gen = s.advance_gen.wrapping_add(1);
                        if s.open_group.as_ref() == Some(&gid_toggle) {
                            s.open_group = None;
                        } else {
                            s.open_group = Some(gid_toggle.clone());
                        }
                        cx.notify();
                    });
                })
                .child(title_el)
                .child(
                    div()
                        .mt(px(2.))
                        .flex_none()
                        .child(icon_chevron(look.icon, is_open)),
                );

            let mut group_box = div()
                .rounded(look.group_radius)
                .when(is_open, |d| d.bg(look.open_bg))
                .child(group_head);

            if is_open {
                let mut tasks_list = div().flex().flex_col();
                let last_idx = group.tasks.len().saturating_sub(1);

                for (idx, task) in group.tasks.iter().enumerate() {
                    let is_task_done = done.contains(&task.id);
                    let is_locked = !is_task_done && first_undone.is_some_and(|first| idx > first);
                    let task_state = if is_task_done {
                        TaskState::Done
                    } else if is_locked {
                        TaskState::Locked
                    } else {
                        TaskState::Current
                    };
                    let is_hov = hovered == Some(HoverTarget::Task(task.id.clone()));

                    let mark: AnyElement = match task_state {
                        TaskState::Done => icon_done(look.accent),
                        TaskState::Locked => icon_locked(look.locked_mark),
                        TaskState::Current => div()
                            .w(px(16.))
                            .h(px(16.))
                            .rounded_full()
                            .bg(if is_hov { look.dot_hover } else { look.dot })
                            .into_any_element(),
                    };

                    let fg = match task_state {
                        TaskState::Current => look.text,
                        TaskState::Done | TaskState::Locked => look.muted,
                    };

                    let st_h = state.clone();
                    let st_c = state.clone();
                    let groups_c = all_groups.clone();
                    let gid = group.id.clone();
                    let tid_h = task.id.clone();
                    let tid_c = task.id.clone();
                    let on_change = self.on_change.clone();
                    let reduce_motion = self.reduce_motion;

                    let row = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("task-{}", task.id),
                        )))
                        .role(Role::Button)
                        .aria_label(task.label.clone())
                        .test_support()
                        .w_full()
                        .flex()
                        .items_start()
                        .gap(px(12.))
                        .py(px(7.))
                        .px(px(12.))
                        .rounded(look.task_radius)
                        .text_color(fg)
                        .when(task_state != TaskState::Locked, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .on_hover(move |h, _, cx| {
                                    st_h.update(cx, |s, cx| {
                                        s.hovered = if *h {
                                            Some(HoverTarget::Task(tid_h.clone()))
                                        } else {
                                            None
                                        };
                                        cx.notify();
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    let next = st_c.update(cx, |s, cx| {
                                        s.toggle_task(&groups_c, &gid, &tid_c, reduce_motion, cx)
                                    });
                                    if let Some(cb) = &on_change {
                                        cb(&next, window, cx);
                                    }
                                })
                        })
                        .child(
                            div()
                                .mt(px(2.))
                                .flex_none()
                                .w(px(16.))
                                .h(px(16.))
                                .child(mark),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .when(task_state == TaskState::Done, |d| d.line_through())
                                .child(task.label.clone()),
                        );

                    let item: AnyElement = if idx == last_idx {
                        div().pb(px(8.)).child(row).into_any_element()
                    } else {
                        row.into_any_element()
                    };
                    tasks_list = tasks_list.child(item);
                }
                group_box = group_box.child(tasks_list);
            }

            groups_col = groups_col.child(group_box);
        }

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .pt(px(16.))
            .px(px(8.))
            .pb(px(8.))
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .rounded(look.panel_radius)
            .shadow(look.shadow)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(head)
            .child(track)
            .when(!minimized, |d| d.child(groups_col))
    }
}

fn svg16(paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint(bounds, window),
            )
            .size_full(),
        )
        .into_any_element()
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn icon_chevron(color: Hsla, rotated: bool) -> AnyElement {
    svg16(move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 16.0));
        if rotated {
            pb.move_to(p16(b, 4.5, 9.75));
            pb.line_to(p16(b, 8.0, 6.25));
            pb.line_to(p16(b, 11.5, 9.75));
        } else {
            pb.move_to(p16(b, 4.5, 6.25));
            pb.line_to(p16(b, 8.0, 9.75));
            pb.line_to(p16(b, 11.5, 6.25));
        }
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_minimize(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
        // M9.5 2.5v4h4 M9.5 6.5l4.5-4.5 M6.5 13.5v-4h-4 M6.5 9.5 2 14
        pb.move_to(p16(b, 9.5, 2.5));
        pb.line_to(p16(b, 9.5, 6.5));
        pb.line_to(p16(b, 13.5, 6.5));
        pb.move_to(p16(b, 9.5, 6.5));
        pb.line_to(p16(b, 14.0, 2.0));
        pb.move_to(p16(b, 6.5, 13.5));
        pb.line_to(p16(b, 6.5, 9.5));
        pb.line_to(p16(b, 2.5, 9.5));
        pb.move_to(p16(b, 6.5, 9.5));
        pb.line_to(p16(b, 2.0, 14.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_expand(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
        // M10 2h4v4 M14 2 9.5 6.5 M6 14H2v-4 M2 14l4.5-4.5
        pb.move_to(p16(b, 10.0, 2.0));
        pb.line_to(p16(b, 14.0, 2.0));
        pb.line_to(p16(b, 14.0, 6.0));
        pb.move_to(p16(b, 14.0, 2.0));
        pb.line_to(p16(b, 9.5, 6.5));
        pb.move_to(p16(b, 6.0, 14.0));
        pb.line_to(p16(b, 2.0, 14.0));
        pb.line_to(p16(b, 2.0, 10.0));
        pb.move_to(p16(b, 2.0, 14.0));
        pb.line_to(p16(b, 6.5, 9.5));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_close(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
        pb.move_to(p16(b, 3.5, 3.5));
        pb.line_to(p16(b, 12.5, 12.5));
        pb.move_to(p16(b, 12.5, 3.5));
        pb.line_to(p16(b, 3.5, 12.5));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_done(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        paint_circle(b.center(), b.size.width * (7.0 / 16.0), color, window);
        let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 16.0));
        pb.move_to(p16(b, 5.0, 8.2));
        pb.line_to(p16(b, 7.0, 10.2));
        pb.line_to(p16(b, 11.0, 6.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, hex(0xffffff));
        }
    })
}

fn icon_locked(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        let sw = b.size.width * (1.5 / 16.0);
        let r = b.size.width * (6.0 / 16.0);
        let c = b.center();
        let mut pb = PathBuilder::stroke(sw);
        pb.move_to(point(c.x + r, c.y));
        pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y + r));
        pb.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
        pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y - r));
        pb.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
        pb.move_to(p16(b, 4.0, 12.0));
        pb.line_to(p16(b, 12.0, 4.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}
