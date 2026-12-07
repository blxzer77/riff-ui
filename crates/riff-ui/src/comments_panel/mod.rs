//! riff-uiux `CommentsPanel`: comment feed sidebar with All / Questions / Edits
//! filter tabs, sort menu, runnable `/edit` actions, resolve toggles, and an
//! inline comment composer.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StrikethroughStyle, Styled as _, StyledText, Subscription,
    Task, Window, canvas, div, font, img, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, rgba, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AVATAR_SIZE, HEAD_MIN_HEIGHT, ICON_BTN_SIZE, INPUT_HEIGHT, LIST_MAX_HEIGHT, Look, MAX_WIDTH,
    RESOLVE_SIZE, SEND_SIZE, TAB_HEIGHT,
};

/// Author of a comment inside [`CommentsPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAuthor {
    pub name: SharedString,
    pub avatar: Option<SharedString>,
}

impl CommentAuthor {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            avatar: None,
        }
    }

    pub fn avatar(mut self, src: impl Into<SharedString>) -> Self {
        self.avatar = Some(src.into());
        self
    }

    pub(crate) fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// One comment item in [`CommentsPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelComment {
    pub id: SharedString,
    pub author: CommentAuthor,
    /// Unix epoch timestamp in milliseconds.
    pub created_at_ms: i64,
    pub text: SharedString,
}

impl PanelComment {
    pub fn new(
        id: impl Into<SharedString>,
        author: CommentAuthor,
        created_at_ms: i64,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            author,
            created_at_ms,
            text: text.into(),
        }
    }
}

/// Active filter tab in [`CommentsPanel`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommentsFilter {
    #[default]
    All,
    Questions,
    Edits,
}

/// Execution status of a `/edit` comment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditRunStatus {
    #[default]
    Idle,
    Running,
    Done,
}

pub type RunEditHandler = Rc<dyn Fn(&PanelComment, &mut Window, &mut App) + 'static>;
pub type AddCommentHandler = Rc<dyn Fn(&PanelComment, &mut Window, &mut App) + 'static>;
pub type CloseHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct CommentsPanelPin {
    pub filter: Option<CommentsFilter>,
    pub newest_first: Option<bool>,
    pub sort_open: Option<bool>,
    pub resolved_ids: Vec<SharedString>,
    pub edit_states: BTreeMap<SharedString, EditRunStatus>,
    pub draft: Option<SharedString>,
    pub now_ms: Option<i64>,
    pub freeze: Option<Duration>,
}

/// Returns `true` if `text` starts with `/edit` followed by non-whitespace.
pub fn is_edit_comment(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 6 {
        return false;
    }
    let Some((cmd, rest)) = trimmed.split_at_checked(5) else {
        return false;
    };
    cmd.eq_ignore_ascii_case("/edit")
        && rest.starts_with(char::is_whitespace)
        && !rest.trim().is_empty()
}

/// Returns `true` if `text` is a question (not an `/edit` and ends with `?`).
pub fn is_question_comment(text: &str) -> bool {
    !is_edit_comment(text) && text.trim().ends_with('?')
}

/// Strips leading `/edit` command prefix from a trimmed comment.
pub fn strip_edit_prefix(text: &str) -> &str {
    let trimmed = text.trim();
    if let Some((cmd, rest)) = trimmed.split_at_checked(5)
        && cmd.eq_ignore_ascii_case("/edit")
    {
        return rest.trim_start();
    }
    trimmed
}

/// Formats relative timestamp matching `comments-panel.tsx`'s `o(e, t)`.
pub fn format_relative_time(created_at_ms: i64, now_ms: i64) -> String {
    let secs = (((now_ms - created_at_ms) as f64) / 1000.0)
        .round()
        .max(0.0) as u64;
    if secs < 45 {
        return "just now".to_owned();
    }
    let mins = ((secs as f64) / 60.0).round() as u64;
    if mins < 60 {
        return format!("{mins}min ago");
    }
    let hours = ((mins as f64) / 60.0).round() as u64;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    let days = ((hours as f64) / 24.0).round() as u64;
    if days < 30 {
        format!("{days}d ago")
    } else if days < 365 {
        format!("{}mo ago", ((days as f64) / 30.0).round() as u64)
    } else {
        format!("{}y ago", ((days as f64) / 365.0).round() as u64)
    }
}

fn epoch_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct State {
    comments: Vec<PanelComment>,
    filter: CommentsFilter,
    newest_first: bool,
    sort_open: bool,
    edit_states: BTreeMap<SharedString, EditRunStatus>,
    resolved: BTreeSet<SharedString>,
    input: Entity<InputState>,
    draft: SharedString,
    hovered_item: Option<SharedString>,
    now_ms: i64,
    started: Instant,
    suppress_change: Rc<Cell<bool>>,
    pinned_draft_applied: Option<SharedString>,
    current_user: CommentAuthor,
    on_add: Option<AddCommentHandler>,
    _edit_tasks: BTreeMap<SharedString, Task<()>>,
    _clock_task: Option<Task<()>>,
    _sub: Subscription,
}

impl State {
    fn new(
        initial: Vec<PanelComment>,
        current_user: CommentAuthor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Add a comment or /edit…");
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Add a comment".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if suppress.get() {
                        return;
                    }
                    this.draft = this.input.read(cx).value();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.submit_draft(window, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        let clock = cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                let alive = weak
                    .update(cx, |this, cx| {
                        this.now_ms = epoch_now_ms();
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        });

        Self {
            comments: initial,
            filter: CommentsFilter::All,
            newest_first: true,
            sort_open: false,
            edit_states: BTreeMap::new(),
            resolved: BTreeSet::new(),
            input,
            draft: SharedString::default(),
            hovered_item: None,
            now_ms: epoch_now_ms(),
            started: Instant::now(),
            suppress_change,
            pinned_draft_applied: None,
            current_user,
            on_add: None,
            _edit_tasks: BTreeMap::new(),
            _clock_task: Some(clock),
            _sub: sub,
        }
    }

    fn set_input_value(
        &mut self,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.input.read(cx).value() == value {
            return;
        }
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| {
            s.set_value(value, window, cx);
        });
        self.suppress_change.set(false);
    }

    fn submit_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let trimmed = self.draft.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let now = epoch_now_ms();
        let comment = PanelComment {
            id: SharedString::from(format!("c-{now}")),
            author: self.current_user.clone(),
            created_at_ms: now,
            text: trimmed.into(),
        };
        self.comments.insert(0, comment.clone());
        self.draft = SharedString::default();
        self.set_input_value(SharedString::default(), window, cx);
        self.filter = CommentsFilter::All;
        self.newest_first = true;
        self.now_ms = now;
        if let Some(cb) = self.on_add.clone() {
            cb(&comment, window, cx);
        }
        cx.notify();
    }

    fn run_edit(
        &mut self,
        comment: PanelComment,
        on_run: Option<RunEditHandler>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = comment.id.clone();
        self.edit_states.insert(id.clone(), EditRunStatus::Running);
        cx.notify();

        if let Some(cb) = on_run {
            cb(&comment, window, cx);
            self.edit_states.insert(id, EditRunStatus::Done);
            cx.notify();
            return;
        }

        let task_id = id.clone();
        let task = cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1100))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.edit_states
                    .insert(task_id.clone(), EditRunStatus::Done);
                this._edit_tasks.remove(&task_id);
                cx.notify();
            });
        });
        self._edit_tasks.insert(id, task);
    }
}

/// Sidebar comment feed with All/Questions/Edits tabs, sort menu, runnable
/// `/edit` commands, resolve toggle, and inline composer.
#[derive(IntoElement)]
pub struct CommentsPanel {
    id: ElementId,
    comments: Vec<PanelComment>,
    current_user: CommentAuthor,
    title: SharedString,
    width: Option<Pixels>,
    on_run_edit: Option<RunEditHandler>,
    on_add: Option<AddCommentHandler>,
    on_close: Option<CloseHandler>,
    pin: Option<CommentsPanelPin>,
}

impl CommentsPanel {
    pub fn new(
        id: impl Into<ElementId>,
        comments: impl IntoIterator<Item = PanelComment>,
        current_user: CommentAuthor,
    ) -> Self {
        Self {
            id: id.into(),
            comments: comments.into_iter().collect(),
            current_user,
            title: "Comments".into(),
            width: None,
            on_run_edit: None,
            on_add: None,
            on_close: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_run_edit(
        mut self,
        f: impl Fn(&PanelComment, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_run_edit = Some(Rc::new(f));
        self
    }

    pub fn on_add(mut self, f: impl Fn(&PanelComment, &mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CommentsPanelPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for CommentsPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let mut s = State::new(self.comments.clone(), self.current_user.clone(), window, cx);
            if let Some(p) = &pin {
                if let Some(f) = p.filter {
                    s.filter = f;
                }
                if let Some(nf) = p.newest_first {
                    s.newest_first = nf;
                }
                if let Some(so) = p.sort_open {
                    s.sort_open = so;
                }
                for rid in &p.resolved_ids {
                    s.resolved.insert(rid.clone());
                }
                for (cid, st) in &p.edit_states {
                    s.edit_states.insert(cid.clone(), *st);
                }
            }
            s
        });

        let on_add_cb = self.on_add.clone();
        let user_clone = self.current_user.clone();
        let (
            comments,
            filter,
            newest_first,
            sort_open,
            edit_states,
            resolved,
            input_entity,
            draft,
            hovered_item,
            now_ms,
            started,
        ) = state.update(cx, |s, cx| {
            s.current_user = user_clone;
            s.on_add = on_add_cb;
            if let Some(pinned_draft) = pin.as_ref().and_then(|p| p.draft.clone())
                && s.pinned_draft_applied.as_ref() != Some(&pinned_draft)
            {
                s.draft = pinned_draft.clone();
                s.set_input_value(pinned_draft.clone(), window, cx);
                s.pinned_draft_applied = Some(pinned_draft);
            }
            let editor_style = InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.placeholder,
                caret: look.ink,
                selection: look.focus.opacity(0.22),
                ..Default::default()
            };
            s.input.update(cx, |inp, _| {
                inp.set_editor_style(editor_style);
                inp.set_editor_paddings(Edges {
                    top: px(6.),
                    right: px(0.),
                    bottom: px(6.),
                    left: px(0.),
                });
            });
            (
                s.comments.clone(),
                s.filter,
                s.newest_first,
                s.sort_open,
                s.edit_states.clone(),
                s.resolved.clone(),
                s.input.clone(),
                s.draft.clone(),
                s.hovered_item.clone(),
                pin.as_ref().and_then(|p| p.now_ms).unwrap_or(s.now_ms),
                s.started,
            )
        });

        let any_running = edit_states.values().any(|st| *st == EditRunStatus::Running);
        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);
        if any_running && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }

        // Open edits badge count
        let pending_edits = comments
            .iter()
            .filter(|c| {
                !resolved.contains(&c.id)
                    && is_edit_comment(c.text.as_ref())
                    && edit_states.get(&c.id).copied() != Some(EditRunStatus::Done)
            })
            .count();

        // Filter and sort comments
        let mut visible: Vec<PanelComment> = comments
            .into_iter()
            .filter(|c| match filter {
                CommentsFilter::All => true,
                CommentsFilter::Questions => is_question_comment(c.text.as_ref()),
                CommentsFilter::Edits => is_edit_comment(c.text.as_ref()),
            })
            .collect();
        visible.sort_by(|a, b| {
            if newest_first {
                b.created_at_ms.cmp(&a.created_at_ms)
            } else {
                a.created_at_ms.cmp(&b.created_at_ms)
            }
        });

        // Header
        let close_btn = self.on_close.clone().map(|on_close| {
            let hover = look.hover;
            let ink = look.ink;
            div()
                .id(ElementId::Name(format!("{}-close", self.id).into()))
                .role(Role::Button)
                .flex_none()
                .size(ICON_BTN_SIZE)
                .rounded(look.icon_radius)
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_color(look.muted)
                .hover(move |s| s.bg(hover).text_color(ink))
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| on_close(window, cx))
                .child(glyph_x(look.muted))
        });

        let header = div()
            .w_full()
            .min_h(HEAD_MIN_HEIGHT)
            .py(px(6.))
            .pr(px(10.))
            .pl(px(18.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .when_some(close_btn, |d, b| d.child(b));

        // Tabs bar
        let tab_specs = [
            (CommentsFilter::All, "All"),
            (CommentsFilter::Questions, "Questions"),
            (CommentsFilter::Edits, "Edits"),
        ];
        let tabs: Vec<AnyElement> = tab_specs
            .into_iter()
            .map(|(tab, label)| {
                let selected = filter == tab;
                let tab_id = ElementId::Name(format!("{}-tab-{label}", self.id).into());
                let state_t = state.clone();
                let ink = look.ink;
                div()
                    .id(tab_id)
                    .role(Role::Tab)
                    .relative()
                    .h(TAB_HEIGHT)
                    .px(px(11.))
                    .rounded(look.tab_radius)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .when(selected, |d| {
                        d.bg(look.tab_on)
                            .shadow(look.tab_on_shadow.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                    })
                    .when(!selected, |d| {
                        d.bg(look.tab)
                            .text_color(look.muted)
                            .hover(move |s| s.text_color(ink))
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, _, cx| {
                        state_t.update(cx, |s, cx| {
                            s.filter = tab;
                            cx.notify();
                        });
                    })
                    .child(label)
                    .when(tab == CommentsFilter::Edits && pending_edits > 0, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(-5.))
                                .right(px(-5.))
                                .min_w(px(16.))
                                .h(px(16.))
                                .px(px(4.))
                                .rounded_full()
                                .bg(look.ink)
                                .border_2()
                                .border_color(look.badge_ring_color)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.))
                                .line_height(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.on_ink)
                                .child(format_grouped(pending_edits as u64)),
                        )
                    })
                    .into_any_element()
            })
            .collect();

        // Sort button + dropdown menu
        let state_sort = state.clone();
        let hover = look.hover;
        let ink = look.ink;
        let sort_btn = div()
            .id(ElementId::Name(format!("{}-sort", self.id).into()))
            .role(Role::Button)
            .size(ICON_BTN_SIZE)
            .rounded(look.icon_radius)
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .text_color(look.muted)
            .hover(move |s| s.bg(hover).text_color(ink))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, _, cx| {
                state_sort.update(cx, |s, cx| {
                    s.sort_open = !s.sort_open;
                    cx.notify();
                });
            })
            .child(glyph_sort(look.muted));

        let sort_menu = sort_open.then(|| {
            let items = [("Newest first", true), ("Oldest first", false)];
            let rows: Vec<AnyElement> = items
                .into_iter()
                .map(|(label, val)| {
                    let checked = newest_first == val;
                    let state_pick = state.clone();
                    let mhover = look.menu_hover;
                    div()
                        .id(ElementId::Name(format!("{}-sort-{label}", self.id).into()))
                        .role(Role::MenuItemRadio)
                        .w_full()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(look.icon_radius)
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(if checked { look.accent_text } else { look.ink })
                        .when(checked, |d| d.font_weight(FontWeight::MEDIUM))
                        .hover(move |s| s.bg(mhover))
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default();
                        })
                        .on_click(move |_, _, cx| {
                            state_pick.update(cx, |s, cx| {
                                s.newest_first = val;
                                s.sort_open = false;
                                cx.notify();
                            });
                        })
                        .child(label)
                        .when(checked, |d| d.child(glyph_check(px(14.), look.accent_text)))
                        .into_any_element()
                })
                .collect();

            let state_out = state.clone();
            div()
                .absolute()
                .top(px(34.))
                .right_0()
                .min_w(px(160.))
                .p(px(4.))
                .rounded(look.menu_radius)
                .bg(look.menu)
                .shadow(look.menu_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    state_out.update(cx, |s, cx| {
                        if s.sort_open {
                            s.sort_open = false;
                            cx.notify();
                        }
                    });
                })
                .children(rows)
        });

        let bar = div()
            .relative()
            .w_full()
            .py(px(12.))
            .pr(px(12.))
            .pl(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .child(div().flex().items_center().gap(px(6.)).children(tabs))
            .child(
                div()
                    .relative()
                    .child(sort_btn)
                    .when_some(sort_menu, |d, m| d.child(m)),
            );

        // Comment list rows
        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let list_content: AnyElement = if visible.is_empty() {
            let empty_msg = match filter {
                CommentsFilter::Questions => "No open questions.",
                CommentsFilter::Edits => "No edits to run.",
                CommentsFilter::All => "No comments yet.",
            };
            div()
                .w_full()
                .py(px(28.))
                .px(px(16.))
                .flex()
                .justify_center()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(empty_msg)
                .into_any_element()
        } else {
            let mut item_els: Vec<AnyElement> = Vec::with_capacity(visible.len());
            for (idx, comment) in visible.into_iter().enumerate() {
                let is_edit = is_edit_comment(comment.text.as_ref());
                let run_status = edit_states.get(&comment.id).copied().unwrap_or_default();
                let is_resolved = resolved.contains(&comment.id);
                let is_hovered = hovered_item.as_ref() == Some(&comment.id);
                let item_id = ElementId::Name(format!("{}-item-{}", self.id, comment.id).into());

                let cid_hover = comment.id.clone();
                let state_hover = state.clone();
                let cid_res = comment.id.clone();
                let state_res = state.clone();
                let ok_soft = look.ok_soft;
                let ok_col = look.ok;

                let resolve_btn = div()
                    .id(ElementId::Name(
                        format!("{}-res-{}", self.id, comment.id).into(),
                    ))
                    .role(Role::Button)
                    .flex_none()
                    .size(RESOLVE_SIZE)
                    .mr(px(-4.))
                    .rounded(look.resolve_radius)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .opacity(if is_resolved || is_hovered { 1.0 } else { 0.0 })
                    .hover(move |s| s.bg(ok_soft))
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, _, cx| {
                        state_res.update(cx, |s, cx| {
                            if !s.resolved.remove(&cid_res) {
                                s.resolved.insert(cid_res.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(glyph_check(
                        px(14.),
                        if is_resolved { ok_col } else { look.muted },
                    ));

                let meta = div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .child(avatar_el(&comment.author, &look))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(comment.author.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .whitespace_nowrap()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(format_relative_time(comment.created_at_ms, now_ms)),
                    )
                    .child(resolve_btn);

                // Comment body with optional `/Edit` highlight + resolved strikethrough
                let body_text = if is_edit {
                    format!("/Edit {}", strip_edit_prefix(comment.text.as_ref()))
                } else {
                    comment.text.to_string()
                };
                let mut highlights = Vec::new();
                if is_resolved {
                    highlights.push((
                        0..body_text.len(),
                        HighlightStyle {
                            strikethrough: Some(StrikethroughStyle {
                                thickness: px(1.),
                                color: Some(look.strike),
                            }),
                            ..Default::default()
                        },
                    ));
                }
                if is_edit {
                    highlights.push((
                        0..5,
                        HighlightStyle {
                            color: Some(look.muted),
                            ..Default::default()
                        },
                    ));
                }
                let text_el = div()
                    .mt(px(8.))
                    .w_full()
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .text_color(look.text)
                    .child(StyledText::new(body_text).with_highlights(highlights));

                let actions = (is_edit && !is_resolved).then(|| {
                    let row = div().mt(px(12.)).flex().items_center().gap(px(10.));
                    match run_status {
                        EditRunStatus::Done => {
                            let cid_undo = comment.id.clone();
                            let state_undo = state.clone();
                            let ink_u = look.ink;
                            row.child(
                                div()
                                    .h(px(26.))
                                    .pl(px(8.))
                                    .pr(px(10.))
                                    .rounded(look.icon_radius)
                                    .bg(look.ok_tag)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ok)
                                    .child(glyph_check(px(14.), look.ok))
                                    .child("Edit applied"),
                            )
                            .child(
                                div()
                                    .id(ElementId::Name(
                                        format!("{}-undo-{}", self.id, comment.id).into(),
                                    ))
                                    .role(Role::Button)
                                    .cursor(CursorStyle::PointingHand)
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(look.muted)
                                    .underline()
                                    .hover(move |s| s.text_color(ink_u))
                                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                                        window.prevent_default();
                                    })
                                    .on_click(move |_, _, cx| {
                                        state_undo.update(cx, |s, cx| {
                                            s.edit_states
                                                .insert(cid_undo.clone(), EditRunStatus::Idle);
                                            cx.notify();
                                        });
                                    })
                                    .child("Undo"),
                            )
                        }
                        EditRunStatus::Running => row.child(
                            div()
                                .h(px(30.))
                                .px(px(12.))
                                .rounded(look.tab_radius)
                                .bg(look.btn)
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child(spinner_ring_el(look.track, look.ink, anim_ms))
                                .child("Running…"),
                        ),
                        EditRunStatus::Idle => {
                            let c_clone = comment.clone();
                            let state_run = state.clone();
                            let on_run = self.on_run_edit.clone();
                            let btn_hover = look.btn_hover;
                            row.child(
                                div()
                                    .id(ElementId::Name(
                                        format!("{}-run-{}", self.id, comment.id).into(),
                                    ))
                                    .role(Role::Button)
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(look.tab_radius)
                                    .bg(look.btn)
                                    .flex()
                                    .items_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .hover(move |s| s.bg(btn_hover))
                                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                                        window.prevent_default();
                                    })
                                    .on_click(move |_, window, cx| {
                                        state_run.update(cx, |s, cx| {
                                            s.run_edit(c_clone.clone(), on_run.clone(), window, cx);
                                        });
                                    })
                                    .child("Run edit"),
                            )
                        }
                    }
                });

                item_els.push(
                    div()
                        .id(item_id)
                        .w_full()
                        .pt(px(14.))
                        .px(px(16.))
                        .pb(px(16.))
                        .when(idx > 0, |d| d.border_t_1().border_color(look.line))
                        .when(is_resolved, |d| d.opacity(0.45))
                        .flex()
                        .flex_col()
                        .on_hover(move |hovered, _, cx| {
                            state_hover.update(cx, |s, cx| {
                                let next = if *hovered {
                                    Some(cid_hover.clone())
                                } else if s.hovered_item.as_ref() == Some(&cid_hover) {
                                    None
                                } else {
                                    return;
                                };
                                if s.hovered_item != next {
                                    s.hovered_item = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(meta)
                        .child(text_el)
                        .when_some(actions, |d, a| d.child(a))
                        .into_any_element(),
                );
            }

            div()
                .id(ElementId::Name(format!("{}-list", self.id).into()))
                .w_full()
                .max_h(LIST_MAX_HEIGHT)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(item_els)
                .into_any_element()
        };

        let card = div()
            .w_full()
            .overflow_hidden()
            .bg(look.card)
            .border_1()
            .border_color(look.border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(bar)
            .child(list_content);

        // Composer
        let can_send = !draft.trim().is_empty();
        let state_send = state.clone();
        let mut send_btn = div()
            .id(ElementId::Name(format!("{}-send", self.id).into()))
            .role(Role::Button)
            .flex_none()
            .size(SEND_SIZE)
            .rounded_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(look.send_top, 0.),
                linear_color_stop(look.send_bot, 1.),
            ))
            .shadow(look.send_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(glyph_up_arrow(look.send_fg));

        if can_send {
            send_btn = send_btn
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| {
                    state_send.update(cx, |s, cx| s.submit_draft(window, cx));
                });
        } else {
            send_btn = send_btn.opacity(0.3);
        }

        let composer = div()
            .w_full()
            .py(px(9.))
            .pr(px(9.))
            .pl(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(avatar_el(&self.current_user, &look))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(INPUT_HEIGHT)
                    .font_family(theme.font_family.clone())
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(Input::new(&input_entity)),
            )
            .child(send_btn);

        let mut root = div()
            .id(self.id.clone())
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family.clone())
            .text_color(look.ink)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.child(header).child(card).child(composer)
    }
}

fn avatar_el(author: &CommentAuthor, look: &Look) -> AnyElement {
    let ring = rgba(0, 0, 0, 0.06);
    if let Some(src) = &author.avatar {
        return div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded_full()
            .border_1()
            .border_color(ring)
            .child(img(src.clone()).size(AVATAR_SIZE).rounded(px(999.)))
            .into_any_element();
    }
    div()
        .flex_none()
        .size(AVATAR_SIZE)
        .rounded_full()
        .bg(look.initials_bg)
        .border_1()
        .border_color(ring)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.))
        .line_height(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(look.accent_text)
        .child(author.initials())
        .into_any_element()
}

fn glyph_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(4., 4.));
            pb.line_to(p(12., 12.));
            pb.move_to(p(12., 4.));
            pb.line_to(p(4., 12.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .into_any_element()
}

fn glyph_sort(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(2.5, 4.5));
            pb.line_to(p(13.5, 4.5));
            pb.move_to(p(4.5, 8.));
            pb.line_to(p(11.5, 8.));
            pb.move_to(p(6.5, 11.5));
            pb.line_to(p(9.5, 11.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .into_any_element()
}

fn glyph_check(size: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(3.5, 8.5));
            pb.line_to(p(6.5, 11.5));
            pb.line_to(p(12.5, 4.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(size)
    .into_any_element()
}

fn glyph_up_arrow(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(8., 13.));
            pb.line_to(p(8., 3.));
            pb.move_to(p(3.5, 7.5));
            pb.line_to(p(8., 3.));
            pb.line_to(p(12.5, 7.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(14.))
    .into_any_element()
}

fn spinner_ring_el(track: Hsla, head: Hsla, anim_ms: f32) -> AnyElement {
    let rot = ((anim_ms % 700.) / 700.) * TAU;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let c = bounds.center();
            let r = (f32::from(bounds.size.width) - 1.5) * 0.5;
            let rad = point(px(r), px(r));
            let mut pb_bg = PathBuilder::stroke(px(1.5));
            pb_bg.move_to(point(c.x + px(r), c.y));
            pb_bg.arc_to(rad, px(0.), false, true, point(c.x, c.y + px(r)));
            pb_bg.arc_to(rad, px(0.), false, true, point(c.x - px(r), c.y));
            pb_bg.arc_to(rad, px(0.), false, true, point(c.x, c.y - px(r)));
            pb_bg.arc_to(rad, px(0.), false, true, point(c.x + px(r), c.y));
            pb_bg.close();
            if let Ok(path) = pb_bg.build() {
                window.paint_path(path, track);
            }

            // 90° rotating top arc
            let a0 = -std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_4 + rot;
            let a1 = a0 + std::f32::consts::FRAC_PI_2;
            let p0 = point(c.x + px(r * a0.cos()), c.y + px(r * a0.sin()));
            let p1 = point(c.x + px(r * a1.cos()), c.y + px(r * a1.sin()));
            let mut pb_fg = PathBuilder::stroke(px(1.5));
            pb_fg.move_to(p0);
            pb_fg.arc_to(rad, px(0.), false, true, p1);
            if let Ok(path) = pb_fg.build() {
                window.paint_path(path, head);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
