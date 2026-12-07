//! riff-uiux `TaskBoard`: interactive Kanban board with breadcrumb header,
//! favorite star toggle, live search, multi-select label filter menu, compact
//! view toggle, column quick-add, drag-and-drop reordering, and a slide-over
//! task detail panel with status/priority/label/assignee editors and deletion.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, MouseButton, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Subscription, TestSupportExt as _, Window, canvas, deferred,
    div, font, img, point, prelude::FluentBuilder as _, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::paint::{format_grouped, hex};
use crate::theme::RiffTheme;
use style::{COL_MIN_WIDTH, Look, PAGE_SIZE};

const PRIORITY_NAMES: [&str; 5] = ["No priority", "Low", "Medium", "High", "Urgent"];

/// Built-in status glyph kind matching `task-board.tsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskStatusIcon {
    Backlog,
    Todo,
    Progress,
    Review,
    Done,
    Canceled,
}

/// Column definition in [`TaskBoard`].
#[derive(Clone, Debug, PartialEq)]
pub struct TaskStatus {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: TaskStatusIcon,
    pub color: Hsla,
}

impl TaskStatus {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: TaskStatusIcon,
        color: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon,
            color,
        }
    }
}

/// Color-coded label definition in [`TaskBoard`].
#[derive(Clone, Debug, PartialEq)]
pub struct TaskLabel {
    pub id: SharedString,
    pub label: SharedString,
    pub color: Hsla,
}

impl TaskLabel {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color,
        }
    }
}

/// Assignee entry in [`TaskBoard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskPerson {
    pub id: SharedString,
    pub name: SharedString,
    pub avatar: Option<SharedString>,
}

impl TaskPerson {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            avatar: None,
        }
    }

    pub fn avatar(mut self, src: impl Into<SharedString>) -> Self {
        self.avatar = Some(src.into());
        self
    }
}

/// One task card in [`TaskBoard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskItem {
    pub id: SharedString,
    pub key: SharedString,
    pub title: SharedString,
    pub status: SharedString,
    /// `0` = None, `1` = Low, `2` = Medium, `3` = High, `4` = Urgent.
    pub priority: u8,
    pub estimate: Option<SharedString>,
    pub labels: Vec<SharedString>,
    pub assignee: Option<SharedString>,
    /// Days until due (negative = late, `0` = Today, `<= 2` = soon).
    pub due_in: Option<i32>,
    /// `(done, total)` subtask completion.
    pub subtasks: Option<(u32, u32)>,
    pub pull_request: Option<u32>,
    pub created: Option<SharedString>,
}

impl TaskItem {
    pub fn new(
        id: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            title: title.into(),
            status: status.into(),
            priority: 0,
            estimate: None,
            labels: Vec::new(),
            assignee: None,
            due_in: None,
            subtasks: None,
            pull_request: None,
            created: None,
        }
    }

    pub fn priority(mut self, p: u8) -> Self {
        self.priority = p.min(4);
        self
    }

    pub fn estimate(mut self, est: impl Into<SharedString>) -> Self {
        self.estimate = Some(est.into());
        self
    }

    pub fn labels(mut self, labels: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    pub fn assignee(mut self, id: impl Into<SharedString>) -> Self {
        self.assignee = Some(id.into());
        self
    }

    pub fn due_in(mut self, days: i32) -> Self {
        self.due_in = Some(days);
        self
    }

    pub fn subtasks(mut self, done: u32, total: u32) -> Self {
        self.subtasks = Some((done, total));
        self
    }

    pub fn pull_request(mut self, pr: u32) -> Self {
        self.pull_request = Some(pr);
        self
    }

    pub fn created(mut self, date: impl Into<SharedString>) -> Self {
        self.created = Some(date.into());
        self
    }
}

pub type TasksChangeHandler = Rc<dyn Fn(&[TaskItem], &mut Window, &mut App) + 'static>;

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct TaskBoardPin {
    pub compact: Option<bool>,
    pub favorite: Option<bool>,
    pub selected_task: Option<SharedString>,
    pub filter_open: Option<bool>,
    pub active_labels: Vec<SharedString>,
}

/// Default 4 sprint columns matching `task-board.tsx`.
pub fn default_statuses() -> Vec<TaskStatus> {
    vec![
        TaskStatus::new("todo", "Todo", TaskStatusIcon::Todo, hex(0x8f8f8f)),
        TaskStatus::new("review", "In review", TaskStatusIcon::Review, hex(0x8b5cf6)),
        TaskStatus::new(
            "progress",
            "In progress",
            TaskStatusIcon::Progress,
            hex(0xf59e0b),
        ),
        TaskStatus::new("done", "Done", TaskStatusIcon::Done, hex(0x2f6bff)),
    ]
}

/// Default 5 labels matching `task-board.tsx`.
pub fn default_labels() -> Vec<TaskLabel> {
    vec![
        TaskLabel::new("web", "Website", hex(0x4fb0fe)),
        TaskLabel::new("billing", "Billing", hex(0xa651f0)),
        TaskLabel::new("mobile", "Mobile", hex(0x13b3a0)),
        TaskLabel::new("bug", "Bug", hex(0xee3e9e)),
        TaskLabel::new("feature", "Feature", hex(0xa9d9ff)),
    ]
}

/// Default 5 people matching `task-board.tsx` (initials-ready without external URLs).
pub fn default_people() -> Vec<TaskPerson> {
    vec![
        TaskPerson::new("mara", "Mara Lindqvist"),
        TaskPerson::new("jonas", "Jonas Weber"),
        TaskPerson::new("lena", "Lena Hart"),
        TaskPerson::new("theo", "Theo Brandt"),
        TaskPerson::new("sofia", "Sofia Marin"),
    ]
}

/// Default 11 sprint tasks matching `task-board.tsx`.
pub fn default_tasks() -> Vec<TaskItem> {
    vec![
        TaskItem::new(
            "1",
            "NW-214",
            "Add the launch banner to the marketing site",
            "todo",
        )
        .priority(2)
        .estimate("M")
        .labels(["web", "feature"])
        .assignee("mara")
        .created("Oct 2"),
        TaskItem::new(
            "2",
            "NW-209",
            "Currency rounding in annual invoices",
            "todo",
        )
        .priority(3)
        .labels(["billing", "bug"])
        .assignee("theo")
        .due_in(2)
        .created("Sep 28"),
        TaskItem::new(
            "3",
            "NW-197",
            "Follow up with the beta customers about pricing",
            "todo",
        )
        .priority(1)
        .assignee("sofia")
        .subtasks(2, 4)
        .created("Sep 24"),
        TaskItem::new(
            "4",
            "NW-221",
            "Review the onboarding copy for the new plans",
            "review",
        )
        .priority(2)
        .labels(["web"])
        .assignee("lena")
        .due_in(1)
        .created("Oct 2"),
        TaskItem::new(
            "5",
            "NW-205",
            "Add usage limits to the plan comparison table",
            "review",
        )
        .priority(3)
        .estimate("L")
        .labels(["web", "feature"])
        .assignee("jonas")
        .created("Sep 27"),
        TaskItem::new("6", "NW-188", "Push notification opt-in on iOS", "review")
            .priority(2)
            .labels(["mobile"])
            .assignee("mara")
            .pull_request(412)
            .created("Sep 21"),
        TaskItem::new(
            "10",
            "NW-230",
            "Export guide for the help center",
            "progress",
        )
        .priority(2)
        .labels(["web"])
        .assignee("jonas")
        .created("Sep 30"),
        TaskItem::new(
            "11",
            "NW-201",
            "Proration when teams add seats mid-month",
            "progress",
        )
        .priority(3)
        .labels(["billing"])
        .assignee("theo")
        .due_in(4)
        .created("Sep 23"),
        TaskItem::new("12", "NW-176", "Offline mode for the task list", "progress")
            .priority(2)
            .estimate("XL")
            .labels(["mobile", "feature"])
            .assignee("mara")
            .pull_request(398)
            .created("Sep 16"),
        TaskItem::new("13", "NW-160", "Dark mode for the dashboard", "done")
            .priority(2)
            .labels(["web", "feature"])
            .assignee("lena")
            .created("Sep 12"),
        TaskItem::new(
            "14",
            "NW-171",
            "Fix crash when uploading large avatars",
            "done",
        )
        .priority(3)
        .labels(["mobile", "bug"])
        .assignee("jonas")
        .created("Sep 15"),
    ]
}

pub(crate) fn person_initial(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let pick = words
        .iter()
        .find(|w| w.chars().next().is_some_and(char::is_alphabetic))
        .or_else(|| words.first());
    pick.and_then(|w| w.graphemes(true).next())
        .map(str::to_uppercase)
        .unwrap_or_else(|| "?".to_owned())
}

pub(crate) fn format_col_count(n: usize) -> String {
    if n > 999 {
        "999+".to_owned()
    } else {
        format_grouped(n as u64)
    }
}

pub(crate) fn format_due_label(days: i32) -> String {
    if days < 0 {
        format!("{}d late", format_grouped(days.unsigned_abs() as u64))
    } else if days == 0 {
        "Today".to_owned()
    } else {
        format!("{}d", format_grouped(days as u64))
    }
}

struct BoardState {
    tasks: Vec<TaskItem>,
    next_seq: usize,
    active_labels: BTreeSet<String>,
    compact: bool,
    favorite: bool,
    filter_open: bool,
    selected_id: Option<String>,
    adding_col: Option<String>,
    col_limits: BTreeMap<String, usize>,
    search_input: Entity<InputState>,
    new_input: Entity<InputState>,
    title_input: Entity<InputState>,
    synced_title_id: Option<String>,
    _subs: Vec<Subscription>,
}

fn status_icon(kind: TaskStatusIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    match kind {
                        TaskStatusIcon::Todo => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(3.5, 3.5));
                            pb.line_to(pt(12.5, 3.5));
                            pb.line_to(pt(12.5, 12.5));
                            pb.line_to(pt(3.5, 12.5));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatusIcon::Progress => {
                            let mut c = PathBuilder::stroke(px(1.3));
                            for i in 0..=20 {
                                let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                                let p = pt(8.0 + a.cos() * 5.5, 8.0 + a.sin() * 5.5);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                            let mut h = PathBuilder::stroke(px(1.3));
                            h.move_to(pt(8.0, 5.0));
                            h.line_to(pt(8.0, 8.0));
                            h.line_to(pt(10.0, 9.5));
                            if let Ok(p) = h.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatusIcon::Review => {
                            let mut eye = PathBuilder::stroke(px(1.3));
                            eye.move_to(pt(1.8, 8.0));
                            eye.curve_to(pt(8.0, 3.8), pt(4.0, 3.8));
                            eye.curve_to(pt(14.2, 8.0), pt(12.0, 3.8));
                            eye.curve_to(pt(8.0, 12.2), pt(12.0, 12.2));
                            eye.curve_to(pt(1.8, 8.0), pt(4.0, 12.2));
                            if let Ok(p) = eye.build() {
                                window.paint_path(p, color);
                            }
                            let mut pupil = PathBuilder::stroke(px(1.3));
                            for i in 0..=14 {
                                let a = (i as f32 / 14.0) * std::f32::consts::TAU;
                                let p = pt(8.0 + a.cos() * 1.8, 8.0 + a.sin() * 1.8);
                                if i == 0 {
                                    pupil.move_to(p);
                                } else {
                                    pupil.line_to(p);
                                }
                            }
                            if let Ok(p) = pupil.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatusIcon::Done => {
                            let s = b.size.width / 16.0;
                            window.paint_quad(
                                gpui_kit::fill(
                                    Bounds::new(
                                        point(b.origin.x + s * 2.5, b.origin.y + s * 2.5),
                                        gpui_kit::size(s * 11.0, s * 11.0),
                                    ),
                                    color,
                                )
                                .corner_radii(s * 3.0),
                            );
                            let mut chk = PathBuilder::stroke(px(1.4));
                            chk.move_to(pt(5.5, 8.2));
                            chk.line_to(pt(7.3, 10.0));
                            chk.line_to(pt(10.6, 6.4));
                            if let Ok(p) = chk.build() {
                                window.paint_path(p, hex(0xffffff));
                            }
                        }
                        TaskStatusIcon::Backlog => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(2.5, 9.5));
                            pb.line_to(pt(4.0, 3.5));
                            pb.line_to(pt(12.0, 3.5));
                            pb.line_to(pt(13.5, 9.5));
                            pb.line_to(pt(13.5, 12.5));
                            pb.line_to(pt(2.5, 12.5));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatusIcon::Canceled => {
                            let mut c = PathBuilder::stroke(px(1.3));
                            for i in 0..=20 {
                                let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                                let p = pt(8.0 + a.cos() * 5.5, 8.0 + a.sin() * 5.5);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                            let mut slash = PathBuilder::stroke(px(1.3));
                            slash.move_to(pt(4.2, 11.8));
                            slash.line_to(pt(11.8, 4.2));
                            if let Ok(p) = slash.build() {
                                window.paint_path(p, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn priority_icon(level: u8, look: &Look) -> AnyElement {
    let on = look.prio_on;
    let off = look.prio_off;
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width / 14.0;
                    if level == 4 {
                        window.paint_quad(
                            gpui_kit::fill(
                                Bounds::new(
                                    point(b.origin.x + s * 1.0, b.origin.y + s * 1.0),
                                    gpui_kit::size(s * 12.0, s * 12.0),
                                ),
                                hex(0xec4899),
                            )
                            .corner_radii(s * 3.0),
                        );
                        let pt = |x: f32, y: f32| point(b.origin.x + s * x, b.origin.y + s * y);
                        let mut p1 = PathBuilder::stroke(px(1.5));
                        p1.move_to(pt(7.0, 3.8));
                        p1.line_to(pt(7.0, 7.8));
                        if let Ok(p) = p1.build() {
                            window.paint_path(p, hex(0xffffff));
                        }
                        let mut p2 = PathBuilder::stroke(px(1.6));
                        p2.move_to(pt(7.0, 9.9));
                        p2.line_to(pt(7.0, 10.3));
                        if let Ok(p) = p2.build() {
                            window.paint_path(p, hex(0xffffff));
                        }
                    } else {
                        for t in 0..3u8 {
                            let col = if level > t { on } else { off };
                            let x = 2.0 + t as f32 * 4.0;
                            let y = 9.0 - t as f32 * 3.0;
                            let h = 3.0 + t as f32 * 3.0;
                            window.paint_quad(
                                gpui_kit::fill(
                                    Bounds::new(
                                        point(b.origin.x + s * x, b.origin.y + s * y),
                                        gpui_kit::size(s * 2.4, s * h),
                                    ),
                                    col,
                                )
                                .corner_radii(s * 0.8),
                            );
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn subtask_ring(done: u32, total: u32, look: &Look) -> AnyElement {
    let frac = (done.min(total) as f32) / (total.max(1) as f32);
    let track = look.ring_track;
    let fill_col = look.ring_fill;
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let mut bg = PathBuilder::stroke(px(1.8));
                    for i in 0..=20 {
                        let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                        let p = pt(7.0 + a.cos() * 5.0, 7.0 + a.sin() * 5.0);
                        if i == 0 {
                            bg.move_to(p);
                        } else {
                            bg.line_to(p);
                        }
                    }
                    if let Ok(p) = bg.build() {
                        window.paint_path(p, track);
                    }
                    if frac > 0.0 {
                        let steps = ((frac * 20.0).ceil() as usize).max(2);
                        let mut arc = PathBuilder::stroke(px(1.8));
                        for i in 0..=steps {
                            let a = -std::f32::consts::FRAC_PI_2
                                + (i as f32 / steps as f32) * frac * std::f32::consts::TAU;
                            let p = pt(7.0 + a.cos() * 5.0, 7.0 + a.sin() * 5.0);
                            if i == 0 {
                                arc.move_to(p);
                            } else {
                                arc.line_to(p);
                            }
                        }
                        if let Ok(p) = arc.build() {
                            window.paint_path(p, fill_col);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

#[derive(Clone, Copy)]
enum TbGlyph {
    ChevronRight,
    Star(bool),
    Search,
    Filter,
    Compact,
    Plus,
    Close,
    Check,
    Estimate,
    Clock,
    Pr,
}

fn tb_glyph(kind: TbGlyph, size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let seg = |x0: f32, y0: f32, x1: f32, y1: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.3));
                        pb.move_to(pt(x0, y0));
                        pb.line_to(pt(x1, y1));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    match kind {
                        TbGlyph::ChevronRight => {
                            let mut pb = PathBuilder::stroke(px(1.3));
                            pb.move_to(pt(6.0, 4.0));
                            pb.line_to(pt(10.0, 8.0));
                            pb.line_to(pt(6.0, 12.0));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Star(filled) => {
                            let pts = [
                                (8.0, 1.8),
                                (9.9, 5.7),
                                (14.2, 6.3),
                                (11.1, 9.3),
                                (11.8, 13.6),
                                (8.0, 11.6),
                                (4.2, 13.6),
                                (4.9, 9.3),
                                (1.8, 6.3),
                                (6.1, 5.7),
                            ];
                            let mut pb = if filled {
                                PathBuilder::fill()
                            } else {
                                PathBuilder::stroke(px(1.25))
                            };
                            for (i, &(x, y)) in pts.iter().enumerate() {
                                if i == 0 {
                                    pb.move_to(pt(x, y));
                                } else {
                                    pb.line_to(pt(x, y));
                                }
                            }
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Search => {
                            let mut c = PathBuilder::stroke(px(1.3));
                            for i in 0..=18 {
                                let a = (i as f32 / 18.0) * std::f32::consts::TAU;
                                let p = pt(7.0 + a.cos() * 5.2, 7.0 + a.sin() * 5.2);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                            seg(11.0, 11.0, 14.5, 14.5, window);
                        }
                        TbGlyph::Filter => {
                            seg(2.5, 4.5, 13.5, 4.5, window);
                            seg(4.5, 8.0, 11.5, 8.0, window);
                            seg(6.5, 11.5, 9.5, 11.5, window);
                        }
                        TbGlyph::Compact => {
                            let mut r1 = PathBuilder::stroke(px(1.3));
                            r1.move_to(pt(2.5, 3.5));
                            r1.line_to(pt(13.5, 3.5));
                            r1.line_to(pt(13.5, 6.5));
                            r1.line_to(pt(2.5, 6.5));
                            r1.close();
                            if let Ok(p) = r1.build() {
                                window.paint_path(p, color);
                            }
                            let mut r2 = PathBuilder::stroke(px(1.3));
                            r2.move_to(pt(2.5, 9.5));
                            r2.line_to(pt(13.5, 9.5));
                            r2.line_to(pt(13.5, 12.5));
                            r2.line_to(pt(2.5, 12.5));
                            r2.close();
                            if let Ok(p) = r2.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Plus => {
                            seg(8.0, 3.0, 8.0, 13.0, window);
                            seg(3.0, 8.0, 13.0, 8.0, window);
                        }
                        TbGlyph::Close => {
                            seg(4.0, 4.0, 12.0, 12.0, window);
                            seg(12.0, 4.0, 4.0, 12.0, window);
                        }
                        TbGlyph::Check => {
                            let mut pb = PathBuilder::stroke(px(1.4));
                            pb.move_to(pt(3.5, 8.5));
                            pb.line_to(pt(6.5, 11.5));
                            pb.line_to(pt(12.5, 4.5));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Estimate => {
                            let mut pb = PathBuilder::stroke(px(1.2));
                            pb.move_to(pt(8.0, 2.5));
                            pb.line_to(pt(13.5, 12.0));
                            pb.line_to(pt(2.5, 12.0));
                            pb.close();
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Clock => {
                            let mut c = PathBuilder::stroke(px(1.2));
                            for i in 0..=18 {
                                let a = (i as f32 / 18.0) * std::f32::consts::TAU;
                                let p = pt(8.0 + a.cos() * 5.2, 9.0 + a.sin() * 5.2);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                            seg(6.5, 1.8, 9.5, 1.8, window);
                            let mut h = PathBuilder::stroke(px(1.2));
                            h.move_to(pt(8.0, 6.0));
                            h.line_to(pt(8.0, 9.0));
                            h.line_to(pt(10.0, 10.2));
                            if let Ok(p) = h.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TbGlyph::Pr => {
                            seg(4.5, 4.0, 4.5, 12.0, window);
                            seg(11.5, 10.5, 11.5, 6.0, window);
                            seg(7.5, 4.5, 11.0, 4.5, window);
                            for (cx, cy) in [(4.5f32, 4.0f32), (11.5, 12.0)] {
                                let mut c = PathBuilder::stroke(px(1.2));
                                for i in 0..=12 {
                                    let a = (i as f32 / 12.0) * std::f32::consts::TAU;
                                    let p = pt(cx + a.cos() * 1.4, cy + a.sin() * 1.4);
                                    if i == 0 {
                                        c.move_to(p);
                                    } else {
                                        c.line_to(p);
                                    }
                                }
                                if let Ok(p) = c.build() {
                                    window.paint_path(p, color);
                                }
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn person_avatar(person: &TaskPerson, size: Pixels, look: &Look) -> AnyElement {
    if let Some(src) = &person.avatar {
        return div()
            .flex_none()
            .w(size)
            .h(size)
            .rounded_full()
            .overflow_hidden()
            .child(img(src.clone()).size_full().object_fit(ObjectFit::Cover))
            .into_any_element();
    }
    div()
        .flex_none()
        .w(size)
        .h(size)
        .rounded_full()
        .bg(look.accent_soft)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(look.accent)
        .child(person_initial(person.name.as_ref()))
        .into_any_element()
}

/// Interactive Kanban task board with search, label filter, compact mode,
/// inline quick-add, and slide-over detail editor panel.
#[derive(IntoElement)]
pub struct TaskBoard {
    id: ElementId,
    tasks: Vec<TaskItem>,
    statuses: Vec<TaskStatus>,
    labels: Vec<TaskLabel>,
    people: Vec<TaskPerson>,
    path: Vec<SharedString>,
    on_change: Option<TasksChangeHandler>,
    pin: Option<TaskBoardPin>,
}

impl TaskBoard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tasks: default_tasks(),
            statuses: default_statuses(),
            labels: default_labels(),
            people: default_people(),
            path: vec!["Northwind".into(), "Launch".into(), "Sprint 12".into()],
            on_change: None,
            pin: None,
        }
    }

    pub fn tasks(mut self, tasks: impl IntoIterator<Item = TaskItem>) -> Self {
        self.tasks = tasks.into_iter().collect();
        self
    }

    pub fn statuses(mut self, statuses: impl IntoIterator<Item = TaskStatus>) -> Self {
        self.statuses = statuses.into_iter().collect();
        self
    }

    pub fn labels(mut self, labels: impl IntoIterator<Item = TaskLabel>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    pub fn people(mut self, people: impl IntoIterator<Item = TaskPerson>) -> Self {
        self.people = people.into_iter().collect();
        self
    }

    pub fn path(mut self, path: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.path = path.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_change(mut self, f: impl Fn(&[TaskItem], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: TaskBoardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn fire_change(
    state: &Entity<BoardState>,
    cb: &Option<TasksChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(f) = cb {
        let snap = state.read(cx).tasks.clone();
        f(&snap, window, cx);
    }
}

impl RenderOnce for TaskBoard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let init_tasks = self.tasks.clone();
        let on_change = self.on_change.clone();
        let look_init = look.clone();
        let on_change_init = on_change.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search tasks".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });
                let new_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Task title, then Enter");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("New task title".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });
                let title_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx);
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Title".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });

                let s1 = cx.subscribe(&search_input, |_: &mut BoardState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                let cb_new = on_change_init.clone();
                let s2 = cx.subscribe_in(
                    &new_input,
                    window,
                    move |this: &mut BoardState, inp, ev, window, cx| {
                        if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur)
                            && let Some(col_id) = this.adding_col.take()
                        {
                            let raw = inp.read(cx).value().trim().to_owned();
                            inp.update(cx, |i, cx| i.set_value("", window, cx));
                            if !raw.is_empty() {
                                this.next_seq += 1;
                                let seq = this.next_seq;
                                let item = TaskItem::new(
                                    format!("t-{seq}"),
                                    format!("NW-{seq}"),
                                    raw,
                                    col_id,
                                )
                                .created("Today");
                                this.tasks.insert(0, item);
                                if let Some(cb) = &cb_new {
                                    let snap = this.tasks.clone();
                                    cb(&snap, window, cx);
                                }
                            }
                            cx.notify();
                        }
                    },
                );
                let cb_title = on_change_init.clone();
                let s3 = cx.subscribe_in(
                    &title_input,
                    window,
                    move |this: &mut BoardState, inp, ev, window, cx| {
                        if matches!(ev, InputEvent::Change)
                            && let Some(sel) = this.selected_id.clone()
                        {
                            let val = inp.read(cx).value();
                            if let Some(t) = this.tasks.iter_mut().find(|t| t.id.as_ref() == sel)
                                && t.title != val
                            {
                                t.title = val;
                                if let Some(cb) = &cb_title {
                                    let snap = this.tasks.clone();
                                    cb(&snap, window, cx);
                                }
                                cx.notify();
                            }
                        }
                    },
                );

                let seq = init_tasks.len() + 300;
                BoardState {
                    tasks: init_tasks,
                    next_seq: seq,
                    active_labels: BTreeSet::new(),
                    compact: false,
                    favorite: false,
                    filter_open: false,
                    selected_id: None,
                    adding_col: None,
                    col_limits: BTreeMap::new(),
                    search_input,
                    new_input,
                    title_input,
                    synced_title_id: None,
                    _subs: vec![s1, s2, s3],
                }
            },
        );

        let (
            tasks,
            active_labels,
            compact,
            favorite,
            filter_open,
            selected_id,
            adding_col,
            col_limits,
            search_input,
            new_input,
            title_input,
        ) = {
            let s = state.read(cx);
            let labels_set = if let Some(p) = &pin
                && !p.active_labels.is_empty()
            {
                p.active_labels.iter().map(|l| l.to_string()).collect()
            } else {
                s.active_labels.clone()
            };
            (
                s.tasks.clone(),
                labels_set,
                pin.as_ref().and_then(|p| p.compact).unwrap_or(s.compact),
                pin.as_ref().and_then(|p| p.favorite).unwrap_or(s.favorite),
                pin.as_ref()
                    .and_then(|p| p.filter_open)
                    .unwrap_or(s.filter_open),
                pin.as_ref()
                    .and_then(|p| p.selected_task.as_ref().map(|t| t.to_string()))
                    .or_else(|| s.selected_id.clone()),
                s.adding_col.clone(),
                s.col_limits.clone(),
                s.search_input.clone(),
                s.new_input.clone(),
                s.title_input.clone(),
            )
        };

        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.accent.opacity(0.22),
            ..Default::default()
        };
        for inp in [&search_input, &new_input, &title_input] {
            inp.update(cx, |i, _| {
                i.set_editor_style(editor_style.clone());
                i.set_editor_paddings(Edges::all(px(0.)));
            });
        }

        // Sync detail panel title input when selection changes
        if let Some(sel) = &selected_id {
            let need_sync = state.read(cx).synced_title_id.as_deref() != Some(sel.as_str());
            if need_sync && let Some(t) = tasks.iter().find(|t| t.id.as_ref() == sel.as_str()) {
                let tv = t.title.clone();
                title_input.update(cx, |i, cx| i.set_value(tv, window, cx));
                state.update(cx, |s, _| s.synced_title_id = Some(sel.clone()));
            }
        }

        let query = search_input.read(cx).value().trim().to_lowercase();
        let filtered: Vec<&TaskItem> = tasks
            .iter()
            .filter(|t| {
                let q_ok = query.is_empty()
                    || t.key.to_lowercase().contains(&query)
                    || t.title.to_lowercase().contains(&query);
                let l_ok = active_labels.is_empty()
                    || t.labels.iter().any(|l| active_labels.contains(l.as_ref()));
                q_ok && l_ok
            })
            .collect();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = crate::paint::tabular_figures();

        // Top breadcrumb header
        let logo = div()
            .flex_none()
            .mr(px(4.))
            .h(px(14.))
            .flex()
            .items_end()
            .gap(px(2.))
            .child(
                div()
                    .w(px(3.))
                    .h(px(6.))
                    .rounded(px(1.))
                    .bg(look.accent)
                    .opacity(0.45),
            )
            .child(
                div()
                    .w(px(3.))
                    .h(px(10.))
                    .rounded(px(1.))
                    .bg(look.accent)
                    .opacity(0.70),
            )
            .child(div().w(px(3.)).h(px(14.)).rounded(px(1.)).bg(look.accent));

        let mut crumbs = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(logo);

        for (idx, seg) in self.path.iter().enumerate() {
            let is_last = idx + 1 == self.path.len();
            crumbs = crumbs.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .whitespace_nowrap()
                    .when(is_last, |d| {
                        d.flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                    })
                    .when(!is_last, |d| d.text_color(look.muted))
                    .when(idx > 0, |d| {
                        d.child(tb_glyph(TbGlyph::ChevronRight, px(12.), look.placeholder))
                    })
                    .child(seg.clone()),
            );
        }

        let st_fav = state.clone();
        let hov_bg = look.hover;
        let ink_h = look.ink;
        let fav_btn = div()
            .id(ElementId::from((self.id.clone(), "fav")))
            .role(Role::Button)
            .aria_label(if favorite {
                "Remove from favorites"
            } else {
                "Add to favorites"
            })
            .test_support()
            .flex_none()
            .w(px(28.))
            .h(px(28.))
            .rounded(look.icon_radius)
            .when(favorite, |d| d.bg(look.accent_soft))
            .when(!favorite, |d| {
                d.hover(move |s| s.bg(hov_bg).text_color(ink_h))
            })
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_fav.update(cx, |s, cx| {
                    s.favorite = !s.favorite;
                    cx.notify();
                });
            })
            .child(tb_glyph(
                TbGlyph::Star(favorite),
                px(15.),
                if favorite { look.star_on } else { look.muted },
            ));

        crumbs = crumbs.child(fav_btn);

        let top_bar = div()
            .w_full()
            .min_h(px(48.))
            .pl(px(18.))
            .pr(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .child(crumbs);

        // Secondary toolbar: count + search + filter + compact
        let mut count_el = div()
            .min_w_0()
            .font(tnum_font.clone())
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.text)
            .whitespace_nowrap()
            .flex()
            .items_center()
            .child(format!(
                "{} {}",
                format_grouped(filtered.len() as u64),
                if filtered.len() == 1 { "task" } else { "tasks" }
            ));
        if filtered.len() != tasks.len() {
            count_el = count_el.child(
                div()
                    .text_color(look.muted)
                    .child(format!(" of {}", format_grouped(tasks.len() as u64))),
            );
        }

        let search_box = div()
            .w(px(170.))
            .h(px(30.))
            .mr(px(4.))
            .px(px(10.))
            .rounded(look.search_radius)
            .bg(look.tray)
            .flex()
            .items_center()
            .gap(px(6.))
            .child(tb_glyph(TbGlyph::Search, px(14.), look.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .font_family(theme.font_family.clone())
                    .text_size(px(13.))
                    .text_color(look.ink)
                    .child(Input::new(&search_input)),
            );

        let filter_active = !active_labels.is_empty();
        let st_flt = state.clone();
        let flt_btn = div()
            .id(ElementId::from((self.id.clone(), "filter-btn")))
            .role(Role::Button)
            .aria_label("Filter by label")
            .test_support()
            .relative()
            .w(px(28.))
            .h(px(28.))
            .rounded(look.icon_radius)
            .when(filter_active, |d| d.bg(look.accent_soft))
            .when(!filter_active, |d| d.hover(move |s| s.bg(hov_bg)))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_flt.update(cx, |s, cx| {
                    s.filter_open = !s.filter_open;
                    cx.notify();
                });
            })
            .child(tb_glyph(
                TbGlyph::Filter,
                px(16.),
                if filter_active {
                    look.accent
                } else {
                    look.muted
                },
            ))
            .when(filter_active, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .right(px(4.))
                        .w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(look.accent),
                )
            });

        let mut flt_wrap = div().relative().child(flt_btn);
        if filter_open {
            let st_out = state.clone();
            let mut menu = div()
                .occlude()
                .min_w(px(180.))
                .max_w(px(260.))
                .pt(px(6.))
                .px(px(4.))
                .pb(px(4.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.popover_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.filter_open {
                            s.filter_open = false;
                            cx.notify();
                        }
                    });
                })
                .child(
                    div()
                        .px(px(10.))
                        .mb(px(2.))
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child("Labels"),
                );

            for lbl in &self.labels {
                let checked = active_labels.contains(lbl.id.as_ref());
                let st_tog = state.clone();
                let lid = lbl.id.to_string();
                menu = menu.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("flbl-{}", lbl.id),
                        )))
                        .role(Role::MenuItem)
                        .aria_label(lbl.label.clone())
                        .test_support()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(look.icon_radius)
                        .hover(move |s| s.bg(hov_bg))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_tog.update(cx, |s, cx| {
                                if !s.active_labels.remove(&lid) {
                                    s.active_labels.insert(lid.clone());
                                }
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(2.))
                                .bg(lbl.color),
                        )
                        .child(div().flex_1().min_w_0().child(lbl.label.clone()))
                        .when(checked, |d| {
                            d.child(tb_glyph(TbGlyph::Check, px(14.), look.accent))
                        }),
                );
            }
            if filter_active {
                let st_clr = state.clone();
                menu = menu.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "flbl-clear")))
                        .role(Role::MenuItem)
                        .aria_label("Clear filter")
                        .test_support()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(look.icon_radius)
                        .hover(move |s| s.bg(hov_bg))
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_clr.update(cx, |s, cx| {
                                s.active_labels.clear();
                                cx.notify();
                            });
                        })
                        .child("Clear filter"),
                );
            }
            flt_wrap = flt_wrap.child(
                deferred(div().absolute().top(px(34.)).right_0().child(menu)).with_priority(3),
            );
        }

        let st_cmp = state.clone();
        let compact_btn = div()
            .id(ElementId::from((self.id.clone(), "compact-btn")))
            .role(Role::Button)
            .aria_label("Compact cards")
            .test_support()
            .w(px(28.))
            .h(px(28.))
            .rounded(look.icon_radius)
            .when(compact, |d| d.bg(look.accent_soft))
            .when(!compact, |d| d.hover(move |s| s.bg(hov_bg)))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_cmp.update(cx, |s, cx| {
                    s.compact = !s.compact;
                    cx.notify();
                });
            })
            .child(tb_glyph(
                TbGlyph::Compact,
                px(16.),
                if compact { look.accent } else { look.muted },
            ));

        let bar = div()
            .w_full()
            .min_h(px(46.))
            .pl(px(18.))
            .pr(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(count_el)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(search_box)
                    .child(flt_wrap)
                    .child(compact_btn),
            );

        // Columns
        let mut cols_row = div()
            .id(ElementId::from((self.id.clone(), "cols")))
            .w_full()
            .px(px(12.))
            .pb(px(12.))
            .overflow_x_scroll()
            .flex()
            .items_stretch()
            .gap(px(10.));

        for status in &self.statuses {
            let col_tasks: Vec<&TaskItem> = filtered
                .iter()
                .copied()
                .filter(|t| t.status == status.id)
                .collect();
            let limit = col_limits
                .get(status.id.as_ref())
                .copied()
                .unwrap_or(PAGE_SIZE);
            let remaining = col_tasks.len().saturating_sub(limit);
            let is_adding = adding_col.as_deref() == Some(status.id.as_ref());

            let st_add = state.clone();
            let new_inp_focus = new_input.clone();
            let sid_add = status.id.to_string();

            let col_head = div()
                .w_full()
                .h(px(38.))
                .pl(px(8.))
                .pr(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(status_icon(status.icon, status.color))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(status.label.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .child(format_col_count(col_tasks.len())),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("add-{}", status.id),
                        )))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Add task to {}", status.label)))
                        .test_support()
                        .flex_none()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(look.icon_radius)
                        .hover(move |s| s.bg(hov_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_add.update(cx, |s, cx| {
                                s.adding_col = Some(sid_add.clone());
                                cx.notify();
                            });
                            new_inp_focus.update(cx, |i, cx| {
                                i.set_value("", window, cx);
                                i.focus(window, cx);
                            });
                        })
                        .child(tb_glyph(TbGlyph::Plus, px(14.), look.muted)),
                );

            let mut cards = div().w_full().flex_1().flex().flex_col().gap(px(6.));

            if is_adding {
                cards = cards.child(
                    div()
                        .w_full()
                        .h(px(40.))
                        .px(px(12.))
                        .rounded(theme.radius + px(2.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.muted.opacity(0.45))
                        .flex()
                        .items_center()
                        .font_family(theme.font_family.clone())
                        .text_size(px(13.5))
                        .text_color(look.ink)
                        .child(Input::new(&new_input)),
                );
            }

            for task in col_tasks.iter().take(limit) {
                let person = task
                    .assignee
                    .as_ref()
                    .and_then(|aid| self.people.iter().find(|p| &p.id == aid));
                let task_labels: Vec<&TaskLabel> = task
                    .labels
                    .iter()
                    .filter_map(|lid| self.labels.iter().find(|l| &l.id == lid))
                    .collect();
                let title_trim = task.title.trim();
                let title_show: SharedString = if title_trim.is_empty() {
                    "Untitled".into()
                } else {
                    task.title.clone()
                };

                let st_open = state.clone();
                let tid_open = task.id.to_string();
                let hov_sh = look.card_hover_shadow.clone();

                let mut props_row = div().mt(px(9.)).flex().flex_wrap().gap(px(5.));
                let prop_chip = |look: &Look| {
                    div()
                        .h(px(22.))
                        .px(px(6.))
                        .rounded(look.chip_radius)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .line_height(px(14.))
                        .text_color(look.text)
                        .whitespace_nowrap()
                };

                props_row =
                    props_row.child(prop_chip(&look).child(priority_icon(task.priority, &look)));

                if let Some(est) = &task.estimate {
                    props_row = props_row.child(
                        prop_chip(&look)
                            .child(tb_glyph(TbGlyph::Estimate, px(12.), look.muted))
                            .child(est.clone()),
                    );
                }

                if let Some(days) = task.due_in {
                    let is_late = days < 0;
                    let is_soon = !is_late && days <= 2;
                    let mut c = prop_chip(&look);
                    if is_late {
                        c = c
                            .bg(look.late_bg)
                            .border_color(look.late_ring)
                            .text_color(look.late_text);
                    } else if is_soon {
                        c = c.text_color(look.soon_text);
                    }
                    let icon_col = if is_late {
                        look.late_icon
                    } else if is_soon {
                        look.soon_icon
                    } else {
                        look.muted
                    };
                    props_row = props_row.child(
                        c.child(tb_glyph(TbGlyph::Clock, px(12.), icon_col))
                            .child(format_due_label(days)),
                    );
                }

                if let Some((done, total)) = task.subtasks
                    && total > 0
                {
                    props_row = props_row.child(
                        prop_chip(&look)
                            .child(subtask_ring(done, total, &look))
                            .child(format!(
                                "{}/{}",
                                format_grouped(done.min(total) as u64),
                                format_grouped(total as u64)
                            )),
                    );
                }

                if let Some(pr) = task.pull_request
                    && pr > 0
                {
                    props_row = props_row.child(
                        prop_chip(&look)
                            .child(tb_glyph(TbGlyph::Pr, px(12.), look.muted))
                            .child(format!("#{pr}")),
                    );
                }

                let shown_labels = if task_labels.len() > 3 {
                    2
                } else {
                    task_labels.len()
                };
                for lbl in task_labels.iter().take(shown_labels) {
                    props_row = props_row.child(
                        prop_chip(&look)
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(8.))
                                    .h(px(8.))
                                    .rounded_full()
                                    .bg(lbl.color),
                            )
                            .child(lbl.label.clone()),
                    );
                }
                if task_labels.len() > 3 {
                    props_row = props_row
                        .child(prop_chip(&look).child(format!("+{}", task_labels.len() - 2)));
                }

                let card = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("card-{}", task.id),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("{} {}", task.key, title_show)))
                    .test_support()
                    .w_full()
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(11.))
                    .rounded(look.card_radius)
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .hover(move |s| s.shadow(hov_sh.clone()))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_open.update(cx, |s, cx| {
                            s.selected_id = Some(tid_open.clone());
                            s.synced_title_id = None;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .w_full()
                            .min_h(px(18.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .child(task.key.clone()),
                            )
                            .when_some(person, |d, p| d.child(person_avatar(p, px(18.), &look))),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .w_full()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(
                                div()
                                    .mt(px(2.))
                                    .child(status_icon(status.icon, status.color)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .line_clamp(3)
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(19.))
                                    .text_color(if title_trim.is_empty() {
                                        look.muted
                                    } else {
                                        look.ink
                                    })
                                    .child(title_show),
                            ),
                    )
                    .when(!compact, |d| {
                        d.child(props_row).when_some(task.created.clone(), |d, cr| {
                            d.child(
                                div()
                                    .mt(px(9.))
                                    .text_size(px(11.5))
                                    .line_height(px(15.))
                                    .text_color(look.muted)
                                    .child(format!("Created {cr}")),
                            )
                        })
                    });

                cards = cards.child(card);
            }

            if remaining > 0 {
                let st_more = state.clone();
                let sid_m = status.id.to_string();
                let next_lim = limit + PAGE_SIZE;
                cards = cards.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("more-{}", status.id),
                        )))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Show more in {}", status.label)))
                        .test_support()
                        .h(px(32.))
                        .rounded(look.icon_radius)
                        .hover(move |s| s.bg(hov_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            st_more.update(cx, |s, cx| {
                                s.col_limits.insert(sid_m.clone(), next_lim);
                                cx.notify();
                            });
                        })
                        .child(format!(
                            "Show {} more",
                            format_grouped(remaining.min(PAGE_SIZE) as u64)
                        ))
                        .child(
                            div()
                                .opacity(0.7)
                                .font_weight(FontWeight::NORMAL)
                                .child(format!("{} left", format_grouped(remaining as u64))),
                        ),
                );
            }

            if col_tasks.is_empty() && !is_adding {
                cards = cards.child(
                    div()
                        .w_full()
                        .h(px(80.))
                        .border_1()
                        .border_dashed()
                        .border_color(look.border_strong)
                        .rounded(look.card_radius)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .child(if !query.is_empty() || filter_active {
                            "No matching tasks"
                        } else {
                            "Drop tasks here"
                        }),
                );
            }

            cols_row = cols_row.child(
                div()
                    .flex_1()
                    .min_w(COL_MIN_WIDTH)
                    .min_h(px(300.))
                    .pt(px(4.))
                    .px(px(6.))
                    .pb(px(6.))
                    .rounded(look.col_radius)
                    .bg(look.tray)
                    .flex()
                    .flex_col()
                    .child(col_head)
                    .child(cards),
            );
        }

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(SharedString::from(self.path.join(" / ")))
            .test_support()
            .relative()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .bg(look.surface)
            .border_1()
            .border_color(look.line)
            .rounded(look.outer_radius)
            .font_family(theme.font_family.clone())
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(top_bar)
            .child(bar);

        if self.statuses.is_empty() {
            root = root.child(
                div()
                    .w_full()
                    .pt(px(32.))
                    .px(px(18.))
                    .pb(px(40.))
                    .flex()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child("No columns yet"),
            );
        } else {
            root = root.child(cols_row);
        }

        // Slide-over task detail panel
        if let Some(sel) =
            selected_id.and_then(|id| tasks.iter().find(|t| t.id.as_ref() == id).cloned())
        {
            let st_scrim = state.clone();
            let st_close = state.clone();
            let st_del = state.clone();
            let cb_del = on_change.clone();
            let del_id = sel.id.to_string();
            let d_hov = look.danger_hover;

            let mut status_choices = div().flex().flex_wrap().gap(px(5.));
            for st in &self.statuses {
                let on = sel.status == st.id;
                let st_c = state.clone();
                let cb_c = on_change.clone();
                let tid = sel.id.to_string();
                let sid = st.id.clone();
                status_choices = status_choices.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("dp-st-{}", st.id),
                        )))
                        .role(Role::RadioButton)
                        .aria_label(st.label.clone())
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.icon_radius)
                        .border_1()
                        .when(on, |d| {
                            d.bg(look.accent_soft)
                                .border_color(look.accent_ring)
                                .text_color(look.ink)
                        })
                        .when(!on, |d| {
                            d.bg(look.card)
                                .border_color(look.line)
                                .text_color(look.text)
                                .hover(move |s| s.bg(hov_bg))
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_c.update(cx, |s, cx| {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id.as_ref() == tid) {
                                    t.status = sid.clone();
                                }
                                cx.notify();
                            });
                            fire_change(&st_c, &cb_c, window, cx);
                        })
                        .child(status_icon(st.icon, st.color))
                        .child(st.label.clone()),
                );
            }

            let mut prio_choices = div().flex().flex_wrap().gap(px(5.));
            for lvl in [4u8, 3, 2, 1, 0] {
                let on = sel.priority == lvl;
                let st_p = state.clone();
                let cb_p = on_change.clone();
                let tid = sel.id.to_string();
                prio_choices = prio_choices.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("dp-pr-{lvl}"))))
                        .role(Role::RadioButton)
                        .aria_label(PRIORITY_NAMES[lvl as usize])
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.icon_radius)
                        .border_1()
                        .when(on, |d| {
                            d.bg(look.accent_soft)
                                .border_color(look.accent_ring)
                                .text_color(look.ink)
                        })
                        .when(!on, |d| {
                            d.bg(look.card)
                                .border_color(look.line)
                                .text_color(look.text)
                                .hover(move |s| s.bg(hov_bg))
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_p.update(cx, |s, cx| {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id.as_ref() == tid) {
                                    t.priority = lvl;
                                }
                                cx.notify();
                            });
                            fire_change(&st_p, &cb_p, window, cx);
                        })
                        .child(priority_icon(lvl, &look))
                        .child(PRIORITY_NAMES[lvl as usize]),
                );
            }

            let mut lbl_choices = div().flex().flex_wrap().gap(px(5.));
            for lbl in &self.labels {
                let on = sel.labels.iter().any(|l| l == &lbl.id);
                let st_l = state.clone();
                let cb_l = on_change.clone();
                let tid = sel.id.to_string();
                let lid = lbl.id.clone();
                lbl_choices = lbl_choices.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("dp-lb-{}", lbl.id),
                        )))
                        .role(Role::Button)
                        .aria_label(lbl.label.clone())
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.icon_radius)
                        .border_1()
                        .when(on, |d| {
                            d.bg(look.accent_soft)
                                .border_color(look.accent_ring)
                                .text_color(look.ink)
                        })
                        .when(!on, |d| {
                            d.bg(look.card)
                                .border_color(look.line)
                                .text_color(look.text)
                                .hover(move |s| s.bg(hov_bg))
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_l.update(cx, |s, cx| {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id.as_ref() == tid) {
                                    if t.labels.iter().any(|x| x == &lid) {
                                        t.labels.retain(|x| x != &lid);
                                    } else {
                                        t.labels.push(lid.clone());
                                    }
                                }
                                cx.notify();
                            });
                            fire_change(&st_l, &cb_l, window, cx);
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded_full()
                                .bg(lbl.color),
                        )
                        .child(lbl.label.clone()),
                );
            }

            let mut people_choices = div().flex().flex_wrap().gap(px(5.));
            for p in &self.people {
                let on = sel.assignee.as_ref() == Some(&p.id);
                let st_a = state.clone();
                let cb_a = on_change.clone();
                let tid = sel.id.to_string();
                let pid = p.id.clone();
                let first_name = p
                    .name
                    .split_whitespace()
                    .next()
                    .unwrap_or("No name")
                    .to_owned();
                people_choices = people_choices.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("dp-as-{}", p.id),
                        )))
                        .role(Role::Button)
                        .aria_label(p.name.clone())
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.icon_radius)
                        .border_1()
                        .when(on, |d| {
                            d.bg(look.accent_soft)
                                .border_color(look.accent_ring)
                                .text_color(look.ink)
                        })
                        .when(!on, |d| {
                            d.bg(look.card)
                                .border_color(look.line)
                                .text_color(look.text)
                                .hover(move |s| s.bg(hov_bg))
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_a.update(cx, |s, cx| {
                                if let Some(t) = s.tasks.iter_mut().find(|t| t.id.as_ref() == tid) {
                                    t.assignee = if t.assignee.as_ref() == Some(&pid) {
                                        None
                                    } else {
                                        Some(pid.clone())
                                    };
                                }
                                cx.notify();
                            });
                            fire_change(&st_a, &cb_a, window, cx);
                        })
                        .child(person_avatar(p, px(16.), &look))
                        .child(first_name),
                );
            }

            let panel = div()
                .id(ElementId::from((self.id.clone(), "detail-panel")))
                .role(Role::Dialog)
                .aria_label(SharedString::from(format!("Task details: {}", sel.key)))
                .test_support()
                .absolute()
                .top(px(8.))
                .right(px(8.))
                .bottom(px(8.))
                .w(px(360.))
                .py(px(14.))
                .px(px(16.))
                .rounded(look.col_radius)
                .bg(look.overlay)
                .shadow(look.panel_shadow.clone())
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(sel.key.clone()),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "dp-close")))
                                .role(Role::Button)
                                .aria_label("Close details")
                                .test_support()
                                .w(px(28.))
                                .h(px(28.))
                                .rounded(look.icon_radius)
                                .hover(move |s| s.bg(hov_bg))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_close.update(cx, |s, cx| {
                                        s.selected_id = None;
                                        cx.notify();
                                    });
                                })
                                .child(tb_glyph(TbGlyph::Close, px(16.), look.muted)),
                        ),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .mx(px(-6.))
                        .py(px(4.))
                        .px(px(6.))
                        .rounded((theme.radius - px(2.)).max(px(2.)))
                        .font_family(theme.font_family.clone())
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(23.))
                        .text_color(look.ink)
                        .child(Input::new(&title_input)),
                )
                .child(
                    div()
                        .mt(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .mt(px(8.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Status"),
                        )
                        .child(status_choices)
                        .child(
                            div()
                                .mt(px(8.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Priority"),
                        )
                        .child(prio_choices)
                        .when(!self.labels.is_empty(), |d| {
                            d.child(
                                div()
                                    .mt(px(8.))
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child("Labels"),
                            )
                            .child(lbl_choices)
                        })
                        .when(!self.people.is_empty(), |d| {
                            d.child(
                                div()
                                    .mt(px(8.))
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child("Assignee"),
                            )
                            .child(people_choices)
                        }),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .pt(px(16.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(
                            sel.created
                                .map(|c| format!("Created {c}"))
                                .unwrap_or_default(),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "dp-delete")))
                                .role(Role::Button)
                                .aria_label("Delete task")
                                .test_support()
                                .h(px(28.))
                                .px(px(10.))
                                .rounded(look.icon_radius)
                                .hover(move |s| s.bg(d_hov))
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .text_color(look.danger)
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, window, cx| {
                                    st_del.update(cx, |s, cx| {
                                        s.tasks.retain(|t| t.id.as_ref() != del_id);
                                        s.selected_id = None;
                                        cx.notify();
                                    });
                                    fire_change(&st_del, &cb_del, window, cx);
                                })
                                .child("Delete task"),
                        ),
                );

            root = root
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "scrim")))
                        .absolute()
                        .inset_0()
                        .bg(look.scrim)
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            st_scrim.update(cx, |s, cx| {
                                s.selected_id = None;
                                cx.notify();
                            });
                        }),
                )
                .child(panel);
        }

        root
    }
}
