//! riff-uiux `ChatComposer`: prompt composer with model picker, voice dictation
//! mode with scrolling audio trace, folder & app connections, and approval request.

mod logos;
mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ContentMask, Context, CursorStyle, Edges, ElementId,
    Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, TextRun,
    Window, anchored, canvas, deferred, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;
pub use logos::{AppLogo, ModelLogo};
use logos::{ComposerIcon, discard_icon_color, icon_el};
use style::{
    CARD_BASE_H_UNITS, FOOT_BODY_UNITS, FRAME_UNITS, LINE_GROW_UNITS, Look, MAX_WIDTH, compute_u,
};

const TRACE_BARS: usize = 16;
const DEFAULT_LOAD_MS: u64 = 1300;
const SHIMMER_LOAD_MS: f32 = 650.;
const DEFAULT_PLACEHOLDER: &str = "Start by typing...";
const DEFAULT_DICTATION: &str = "Draft a short update for the team about this week's progress";

/// Model entry in [`ChatComposer`]'s model picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatModel {
    pub id: SharedString,
    pub name: SharedString,
    pub description: Option<SharedString>,
    pub logo: Option<ModelLogo>,
}

impl ChatModel {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            logo: None,
        }
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn logo(mut self, logo: ModelLogo) -> Self {
        self.logo = Some(logo);
        self
    }
}

/// App entry in [`ChatComposer`]'s "Connect apps" menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatApp {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: AppLogo,
}

impl ChatApp {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>, logo: AppLogo) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo,
        }
    }
}

pub fn default_models() -> Vec<ChatModel> {
    vec![
        ChatModel::new("auto", "Auto")
            .description("Picks the best model for each task")
            .logo(ModelLogo::Auto),
        ChatModel::new("claude", "Claude")
            .description("Thoughtful writing and code")
            .logo(ModelLogo::Claude),
        ChatModel::new("chatgpt", "ChatGPT")
            .description("Quick answers for everyday tasks")
            .logo(ModelLogo::ChatGpt),
    ]
}

pub fn default_folders() -> Vec<SharedString> {
    ["Q3 Campaign", "Brand assets", "Hiring", "Research"]
        .into_iter()
        .map(SharedString::from)
        .collect()
}

pub fn default_apps() -> Vec<ChatApp> {
    vec![
        ChatApp::new("gmail", "Gmail", AppLogo::Gmail),
        ChatApp::new("slack", "Slack", AppLogo::Slack),
        ChatApp::new("clickup", "ClickUp", AppLogo::ClickUp),
    ]
}

/// Permission approval state in the bottom-left toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalState {
    Idle,
    Loading,
    Done,
}

/// Which pop-up menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerMenu {
    Model,
    Folder,
    Apps,
}

/// Deterministic overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct ChatComposerPin {
    pub message: Option<SharedString>,
    pub approval: Option<ApprovalState>,
    pub recording: Option<bool>,
    pub heard: Option<SharedString>,
    pub trace: Option<[f32; TRACE_BARS]>,
    pub open_menu: Option<ComposerMenu>,
    pub selected_model: Option<SharedString>,
    pub freeze: Option<Duration>,
}

pub type SendHandler = Rc<dyn Fn(&str, &str, &mut Window, &mut App) + 'static>;
pub type ModelHandler = Rc<dyn Fn(&ChatModel, &mut Window, &mut App) + 'static>;
pub type FolderHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type AppsHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

struct ComposerState {
    input: Entity<TextareaState>,
    suppress_change: Cell<bool>,
    message: SharedString,
    approval: ApprovalState,
    approval_started: Instant,
    model_id: SharedString,
    folder: Option<SharedString>,
    connected_apps: Vec<SharedString>,
    open_menu: Option<ComposerMenu>,
    recording: bool,
    heard: SharedString,
    trace: [f32; TRACE_BARS],
    hovered_menu_row: Option<usize>,
    root_width: Cell<Pixels>,
    model_bounds: Cell<Bounds<Pixels>>,
    folder_bounds: Cell<Bounds<Pixels>>,
    apps_bounds: Cell<Bounds<Pixels>>,
    _approval_task: Option<Task<()>>,
    _dictation_task: Option<Task<()>>,
    _trace_task: Option<Task<()>>,
    _sub: Subscription,
}

impl ComposerState {
    fn new(
        initial_model: SharedString,
        initial_folder: Option<SharedString>,
        initial_apps: Vec<SharedString>,
        placeholder: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .placeholder(placeholder)
                .auto_grow(1, 2);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(SharedString::from("Message")))
                    .with_value_exposed(true),
            );
            s
        });

        let sub = cx.subscribe(&input, |this, inp, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                if this.suppress_change.get() {
                    return;
                }
                let val = inp.read(cx).value();
                if this.message != val {
                    this.message = val;
                    cx.notify();
                }
            }
        });

        Self {
            input,
            suppress_change: Cell::new(false),
            message: SharedString::default(),
            approval: ApprovalState::Idle,
            approval_started: Instant::now(),
            model_id: initial_model,
            folder: initial_folder,
            connected_apps: initial_apps,
            open_menu: None,
            recording: false,
            heard: SharedString::default(),
            trace: [0.0; TRACE_BARS],
            hovered_menu_row: None,
            root_width: Cell::new(MAX_WIDTH),
            model_bounds: Cell::new(Bounds::default()),
            folder_bounds: Cell::new(Bounds::default()),
            apps_bounds: Cell::new(Bounds::default()),
            _approval_task: None,
            _dictation_task: None,
            _trace_task: None,
            _sub: sub,
        }
    }

    fn set_input_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).value() == val {
            return;
        }
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_change.set(false);
    }

    fn request_approval(&mut self, load_ms: u64, cx: &mut Context<Self>) -> bool {
        if self.approval != ApprovalState::Idle {
            return false;
        }
        self.approval = ApprovalState::Loading;
        self.approval_started = Instant::now();
        cx.notify();

        self._approval_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(load_ms))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.approval = ApprovalState::Done;
                cx.notify();
            });
        }));
        true
    }

    fn start_recording(&mut self, dictation: SharedString, cx: &mut Context<Self>) {
        self.open_menu = None;
        self.heard = SharedString::default();
        self.trace = [0.0; TRACE_BARS];
        self.recording = true;
        cx.notify();

        let words: Vec<String> = dictation
            .split_whitespace()
            .map(ToOwned::to_owned)
            .collect();
        let word_count = words.len();

        self._dictation_task = Some(cx.spawn(async move |weak, cx| {
            for step in 1..=word_count {
                cx.background_executor()
                    .timer(Duration::from_millis(320))
                    .await;
                let text: SharedString = words[..step].join(" ").into();
                let alive = weak
                    .update(cx, |this, cx| {
                        if !this.recording {
                            return false;
                        }
                        this.heard = text;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    return;
                }
            }
        }));

        self._trace_task = Some(cx.spawn(async move |weak, cx| {
            let mut tick = 0u32;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                tick = tick.wrapping_add(1);
                let alive = weak
                    .update(cx, |this, cx| {
                        if !this.recording {
                            return false;
                        }
                        let still_talking = this.heard.split_whitespace().count() < word_count;
                        // Deterministic pleasing speech envelope
                        let level = if still_talking {
                            let wave = ((tick as f32 * 1.37).sin().abs() * 0.65)
                                + ((tick as f32 * 0.61).cos().abs() * 0.35);
                            if tick.is_multiple_of(5) {
                                0.0
                            } else {
                                (0.28 + 0.72 * wave).min(1.0)
                            }
                        } else {
                            0.0
                        };
                        this.trace.rotate_left(1);
                        this.trace[TRACE_BARS - 1] = level;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        }));
    }

    fn finish_recording(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = false;
        self._dictation_task = None;
        self._trace_task = None;
        if keep && !self.heard.is_empty() {
            let next: SharedString = if self.message.trim().is_empty() {
                self.heard.clone()
            } else {
                format!("{} {}", self.message.trim_end(), self.heard).into()
            };
            self.message = next.clone();
            self.set_input_value(next, window, cx);
        }
        self.heard = SharedString::default();
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<(String, String)> {
        let trimmed = self.message.trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        let model = self.model_id.to_string();
        self.message = SharedString::default();
        self.set_input_value(SharedString::default(), window, cx);
        cx.notify();
        Some((trimmed, model))
    }

    fn toggle_menu(&mut self, menu: ComposerMenu, cx: &mut Context<Self>) {
        self.open_menu = if self.open_menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
        self.hovered_menu_row = None;
        cx.notify();
    }

    fn pick_model(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.model_id = id;
        self.open_menu = None;
        cx.notify();
    }

    fn pick_folder(
        &mut self,
        folder: SharedString,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        let next = if self.folder.as_ref() == Some(&folder) {
            None
        } else {
            Some(folder)
        };
        self.folder = next.clone();
        self.open_menu = None;
        cx.notify();
        next
    }

    fn toggle_app(&mut self, app_id: SharedString, cx: &mut Context<Self>) -> Vec<SharedString> {
        if let Some(pos) = self.connected_apps.iter().position(|id| id == &app_id) {
            self.connected_apps.remove(pos);
        } else {
            self.connected_apps.push(app_id);
        }
        self.open_menu = None;
        cx.notify();
        self.connected_apps.clone()
    }
}

/// Prompt composer with model picker, voice input, folder & app connections,
/// and permission approval request.
#[derive(IntoElement)]
pub struct ChatComposer {
    id: ElementId,
    placeholder: SharedString,
    models: Vec<ChatModel>,
    load_ms: u64,
    dictation: SharedString,
    folders: Vec<SharedString>,
    folder: Option<SharedString>,
    apps: Vec<ChatApp>,
    connected_apps: Vec<SharedString>,
    width: Option<Pixels>,
    on_send: Option<SendHandler>,
    on_model_change: Option<ModelHandler>,
    on_attach: Option<VoidHandler>,
    on_request_approval: Option<VoidHandler>,
    on_folder_change: Option<FolderHandler>,
    on_apps_change: Option<AppsHandler>,
    pin: Option<ChatComposerPin>,
}

impl ChatComposer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            placeholder: DEFAULT_PLACEHOLDER.into(),
            models: default_models(),
            load_ms: DEFAULT_LOAD_MS,
            dictation: DEFAULT_DICTATION.into(),
            folders: default_folders(),
            folder: None,
            apps: default_apps(),
            connected_apps: vec!["gmail".into()],
            width: None,
            on_send: None,
            on_model_change: None,
            on_attach: None,
            on_request_approval: None,
            on_folder_change: None,
            on_apps_change: None,
            pin: None,
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn models(mut self, models: Vec<ChatModel>) -> Self {
        self.models = models;
        self
    }

    pub fn load_ms(mut self, ms: u64) -> Self {
        self.load_ms = ms;
        self
    }

    pub fn dictation(mut self, text: impl Into<SharedString>) -> Self {
        self.dictation = text.into();
        self
    }

    pub fn folders(mut self, folders: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.folders = folders.into_iter().map(Into::into).collect();
        self
    }

    pub fn folder(mut self, folder: impl Into<SharedString>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    pub fn apps(mut self, apps: Vec<ChatApp>) -> Self {
        self.apps = apps;
        self
    }

    pub fn connected_apps(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.connected_apps = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_send(
        mut self,
        handler: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    pub fn on_model_change(
        mut self,
        handler: impl Fn(&ChatModel, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_model_change = Some(Rc::new(handler));
        self
    }

    pub fn on_attach(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_attach = Some(Rc::new(handler));
        self
    }

    pub fn on_request_approval(
        mut self,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_request_approval = Some(Rc::new(handler));
        self
    }

    pub fn on_folder_change(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_folder_change = Some(Rc::new(handler));
        self
    }

    pub fn on_apps_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_apps_change = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: ChatComposerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ChatComposer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let initial_model = self
            .models
            .first()
            .map(|m| m.id.clone())
            .unwrap_or_default();

        let state: Entity<ComposerState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                ComposerState::new(
                    initial_model,
                    self.folder.clone(),
                    self.connected_apps.clone(),
                    self.placeholder.clone(),
                    window,
                    cx,
                )
            },
        );

        let pin = self.pin.clone().unwrap_or_default();
        if let Some(pinned_msg) = &pin.message {
            let cur = state.read(cx).message.clone();
            if &cur != pinned_msg {
                let val = pinned_msg.clone();
                state.update(cx, |s, cx| {
                    s.message = val.clone();
                    s.set_input_value(val, window, cx);
                });
            }
        }

        let snap = state.read(cx);
        let measured_w = self.width.unwrap_or_else(|| snap.root_width.get());
        let u = compute_u(measured_w);

        let message = pin.message.clone().unwrap_or_else(|| snap.message.clone());
        let approval = pin.approval.unwrap_or(snap.approval);
        let recording = pin.recording.unwrap_or(snap.recording);
        let heard = pin.heard.clone().unwrap_or_else(|| snap.heard.clone());
        let trace = pin.trace.unwrap_or(snap.trace);
        let open_menu = pin.open_menu.or(snap.open_menu);
        let model_id = pin
            .selected_model
            .clone()
            .unwrap_or_else(|| snap.model_id.clone());
        let active_model = self
            .models
            .iter()
            .find(|m| m.id == model_id)
            .or_else(|| self.models.first());
        let folder = snap.folder.clone();
        let connected_apps = snap.connected_apps.clone();
        let hovered_menu_row = snap.hovered_menu_row;
        let model_bounds = snap.model_bounds.get();
        let folder_bounds = snap.folder_bounds.get();
        let apps_bounds = snap.apps_bounds.get();
        let approval_started = snap.approval_started;
        let input_entity = snap.input.clone();

        let anim_ms = if let Some(freeze) = pin.freeze {
            freeze.as_secs_f32() * 1000.0
        } else {
            let t = approval_started.elapsed().as_secs_f32() * 1000.0;
            if approval == ApprovalState::Loading {
                window.request_animation_frame();
            }
            t
        };

        // Determine 1 vs 2 lines for message auto-grow
        let line_count = if message.contains('\n') || message.len() > 48 {
            2
        } else {
            1
        };
        let grow_units = ((line_count - 1) as f32) * LINE_GROW_UNITS;
        let card_h_units = CARD_BASE_H_UNITS + grow_units;
        let total_h = px((card_h_units + FOOT_BODY_UNITS + 2.0 * FRAME_UNITS) * u);
        let inset = px(FRAME_UNITS * u);
        let card_h = px(card_h_units * u);

        // Configure Textarea styling
        let fg_col = if recording {
            Hsla::transparent_black()
        } else {
            look.ink
        };
        let ph_col = if recording {
            Hsla::transparent_black()
        } else {
            look.placeholder
        };
        let caret_col = if recording {
            Hsla::transparent_black()
        } else {
            look.ink
        };
        input_entity.update(cx, |inp, cx| {
            inp.set_readonly(recording, cx);
            inp.set_editor_paddings(Edges::all(px(0.)));
            inp.set_editor_style(InputEditorStyle {
                foreground: fg_col,
                muted_foreground: ph_col,
                caret: caret_col,
                selection: look.focus.opacity(0.22),
                ..Default::default()
            });
        });

        let msg_font_size = px(73.396 * u);
        let msg_line_height = px(106.424 * u);
        let msg_h = px((106.424 + grow_units) * u);
        let label_size = px(60.453 * u);
        let toolbar_top = px((282.476 + grow_units) * u);
        let toolbar_h = px(68.155 * u);
        let icon_sz = px(68.155 * u);

        let can_send = !message.trim().is_empty();

        // Message input + recording draft overlay
        let st_key = state.clone();
        let on_send_key = self.on_send.clone();
        let message_area = div()
            .absolute()
            .left(px(66.0 * u))
            .right(px(69.0 * u))
            .top(px(83.2 * u))
            .h(msg_h)
            .font_family(theme.font_family.clone())
            .text_size(msg_font_size)
            .line_height(msg_line_height)
            .text_color(fg_col)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "enter" && !ev.keystroke.modifiers.shift {
                    let sent = st_key.update(cx, |s, cx| s.send(window, cx));
                    if let Some((text, model)) = sent
                        && let Some(cb) = &on_send_key
                    {
                        cb(&text, &model, window, cx);
                    }
                    cx.stop_propagation();
                } else if ev.keystroke.key == "escape" {
                    let is_rec = st_key.read(cx).recording;
                    if is_rec {
                        st_key.update(cx, |s, cx| s.finish_recording(false, window, cx));
                        cx.stop_propagation();
                    }
                }
            })
            .when(!recording, |d| d.child(Textarea::new(&input_entity)))
            .when(recording, |d| {
                let spacer = if !message.is_empty()
                    && !heard.is_empty()
                    && !message.ends_with(char::is_whitespace)
                {
                    " "
                } else {
                    ""
                };
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .overflow_hidden()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .text_size(msg_font_size)
                        .line_height(msg_line_height)
                        .when(!message.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_color(look.ink)
                                    .child(format!("{message}{spacer}")),
                            )
                        })
                        .when(!heard.is_empty(), |d| {
                            d.child(div().text_color(look.ink_faint).child(heard.clone()))
                        }),
                )
            });

        // Left toolbar: Plus + Approval
        let on_attach = self.on_attach.clone();
        let st_approve = state.clone();
        let on_approve = self.on_request_approval.clone();
        let load_ms = self.load_ms;

        let hand_angle = if approval == ApprovalState::Loading {
            let p = (anim_ms % SHIMMER_LOAD_MS) / SHIMMER_LOAD_MS;
            if p < 0.18 {
                16.0 * (p / 0.18)
            } else if p < 0.38 {
                16.0 - 26.0 * ((p - 0.18) / 0.20)
            } else if p < 0.58 {
                -10.0 + 17.0 * ((p - 0.38) / 0.20)
            } else if p < 0.76 {
                7.0 * (1.0 - (p - 0.58) / 0.18)
            } else {
                0.0
            }
        } else {
            0.0
        };

        let approval_btn = {
            let is_done = approval == ApprovalState::Done;
            let is_loading = approval == ApprovalState::Loading;
            let hover_ink = look.ink_hover;

            let label_node: AnyElement = if is_done {
                div()
                    .text_size(label_size)
                    .line_height(label_size)
                    .text_color(look.alert)
                    .whitespace_nowrap()
                    .child("Unrestricted access")
                    .into_any_element()
            } else if is_loading {
                shimmer_label_el(
                    "Request approval".into(),
                    label_size,
                    look.ink_muted,
                    look.ink_shine,
                    theme.font_family.clone(),
                    anim_ms,
                )
            } else {
                div()
                    .text_size(label_size)
                    .line_height(label_size)
                    .text_color(look.ink_muted)
                    .whitespace_nowrap()
                    .child("Request approval")
                    .into_any_element()
            };

            div()
                .id(ElementId::from((self.id.clone(), "approval")))
                .role(Role::Button)
                .aria_label(if is_done {
                    "Unrestricted access"
                } else {
                    "Request approval"
                })
                .test_support()
                .rounded(px(24.0 * u))
                .flex()
                .items_center()
                .gap(px(21.783 * u))
                .when(is_done, |d| d.p(px(22.104 * u)).bg(look.alert_wash))
                .when(!is_done, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.text_color(hover_ink))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let started = st_approve.update(cx, |s, cx| s.request_approval(load_ms, cx));
                    if started && let Some(cb) = &on_approve {
                        cb(window, cx);
                    }
                })
                .child(if is_done {
                    icon_el(ComposerIcon::ShieldAlert, icon_sz, look.alert)
                } else {
                    icon_el(
                        ComposerIcon::Hand {
                            angle_deg: hand_angle,
                        },
                        icon_sz,
                        look.ink_muted,
                    )
                })
                .child(label_node)
        };

        let left_toolbar = div()
            .absolute()
            .left(px(95.2 * u))
            .top(toolbar_top)
            .h(toolbar_h)
            .flex()
            .items_center()
            .gap(px(46.678 * u))
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "attach")))
                    .role(Role::Button)
                    .aria_label("Add attachment")
                    .test_support()
                    .w(icon_sz)
                    .h(icon_sz)
                    .rounded(px(24.0 * u))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &on_attach {
                            cb(window, cx);
                        }
                    })
                    .child(icon_el(ComposerIcon::Plus, icon_sz, look.ink_muted)),
            )
            .child(approval_btn);

        // Right toolbar: either (Model + Mic + Send) or (Audio trace + Discard + Confirm)
        let right_toolbar: AnyElement = if !recording {
            let st_model = state.clone();
            let st_model_b = state.clone();
            let st_mic = state.clone();
            let dict = self.dictation.clone();
            let st_send = state.clone();
            let on_send = self.on_send.clone();
            let model_open = open_menu == Some(ComposerMenu::Model);
            let hover_ink = look.ink_hover;

            let model_btn = active_model.map(|m| {
                let show_logo = m.logo.is_some() && m.id.as_ref() != "auto";
                div()
                    .id(ElementId::from((self.id.clone(), "model-trigger")))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("Model: {}", m.name)))
                    .test_support()
                    .relative()
                    .rounded(px(24.0 * u))
                    .flex()
                    .items_center()
                    .gap(px(10.0 * u))
                    .cursor(CursorStyle::PointingHand)
                    .text_color(if model_open {
                        look.ink_hover
                    } else {
                        look.ink_muted
                    })
                    .hover(move |s| s.text_color(hover_ink))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_model.update(cx, |s, cx| s.toggle_menu(ComposerMenu::Model, cx));
                    })
                    .child(
                        div().absolute().inset_0().child(
                            canvas(
                                move |b, _, cx| {
                                    st_model_b.update(cx, |s, _| s.model_bounds.set(b));
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                    )
                    .when(show_logo, |d| {
                        let logo = m.logo.unwrap();
                        d.child(div().mr(px(-4.0 * u)).child(icon_el(
                            ComposerIcon::Model(logo),
                            px(50.0 * u),
                            look.ink,
                        )))
                    })
                    .child(
                        div()
                            .max_w(px(400.0 * u))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(label_size)
                            .line_height(label_size)
                            .child(m.name.clone()),
                    )
                    .child(icon_el(
                        ComposerIcon::Chevron {
                            flipped: model_open,
                        },
                        px(52.0 * u),
                        look.ink_muted,
                    ))
            });

            let mic_btn = div()
                .id(ElementId::from((self.id.clone(), "mic")))
                .role(Role::Button)
                .aria_label("Voice input")
                .test_support()
                .w(icon_sz)
                .h(icon_sz)
                .rounded(px(24.0 * u))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    let d = dict.clone();
                    st_mic.update(cx, |s, cx| s.start_recording(d, cx));
                })
                .child(icon_el(ComposerIcon::Mic, icon_sz, look.ink_muted));

            let send_sz = px(112.0 * u);
            let mut send_bg = look.ink;
            let mut send_fg = look.on_ink;
            if !can_send {
                send_bg.a *= 0.18;
                send_fg.a *= 0.18;
            }
            let send_btn = div()
                .id(ElementId::from((self.id.clone(), "send")))
                .role(Role::Button)
                .aria_label("Send message")
                .test_support()
                .flex_none()
                .w(send_sz)
                .h(send_sz)
                .rounded(px(32.0 * u))
                .bg(send_bg)
                .flex()
                .items_center()
                .justify_center()
                .when(can_send, |d| d.cursor(CursorStyle::PointingHand))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let sent = st_send.update(cx, |s, cx| s.send(window, cx));
                    if let Some((text, model)) = sent
                        && let Some(cb) = &on_send
                    {
                        cb(&text, &model, window, cx);
                    }
                })
                .child(icon_el(ComposerIcon::SendUp, px(60.0 * u), send_fg));

            div()
                .absolute()
                .right(px(73.0 * u))
                .top(toolbar_top)
                .h(toolbar_h)
                .flex()
                .items_center()
                .gap(px(40.0 * u))
                .when_some(model_btn, |d, b| d.child(b))
                .child(mic_btn)
                .child(send_btn)
                .into_any_element()
        } else {
            let st_discard = state.clone();
            let st_confirm = state.clone();
            let sq_sz = px(112.0 * u);
            let sq_hover = look.square_hover;

            let mut trace_row = div()
                .h(px(68.0 * u))
                .mr(px(10.0 * u))
                .flex()
                .items_center()
                .gap(px(14.0 * u));
            for &val in &trace {
                let bh = px((val * 64.0).max(8.0) * u);
                trace_row = trace_row.child(
                    div()
                        .flex_none()
                        .w(px(8.0 * u))
                        .h(bh)
                        .rounded_full()
                        .bg(look.ink_hover),
                );
            }

            let discard_btn = div()
                .id(ElementId::from((self.id.clone(), "discard")))
                .role(Role::Button)
                .aria_label("Discard recording")
                .test_support()
                .flex_none()
                .w(sq_sz)
                .h(sq_sz)
                .rounded(px(32.0 * u))
                .bg(look.card)
                .border(px(4.0 * u))
                .border_color(look.line)
                .shadow(look.card_shadow(u))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(sq_hover))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    st_discard.update(cx, |s, cx| s.finish_recording(false, window, cx));
                })
                .child(icon_el(
                    ComposerIcon::Close,
                    px(56.0 * u),
                    discard_icon_color(),
                ));

            let confirm_btn = div()
                .id(ElementId::from((self.id.clone(), "confirm")))
                .role(Role::Button)
                .aria_label("Use recording")
                .test_support()
                .flex_none()
                .w(sq_sz)
                .h(sq_sz)
                .rounded(px(32.0 * u))
                .bg(look.card)
                .border(px(4.0 * u))
                .border_color(look.line)
                .shadow(look.card_shadow(u))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(sq_hover))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    st_confirm.update(cx, |s, cx| s.finish_recording(true, window, cx));
                })
                .child(icon_el(ComposerIcon::Check, px(56.0 * u), look.ink));

            div()
                .absolute()
                .right(px(73.0 * u))
                .top(toolbar_top)
                .h(toolbar_h)
                .flex()
                .items_center()
                .gap(px(24.0 * u))
                .child(trace_row)
                .child(discard_btn)
                .child(confirm_btn)
                .into_any_element()
        };

        // White inner card
        let card = div()
            .absolute()
            .left(inset)
            .right(inset)
            .top(inset)
            .h(card_h)
            .rounded(px(66.0 * u))
            .bg(look.card)
            .border(px(4.0 * u))
            .border_color(look.line)
            .shadow(look.card_shadow(u))
            .overflow_hidden()
            .child(message_area)
            .child(left_toolbar)
            .child(right_toolbar);

        // Bottom tray footer (Work in a folder + Connect apps)
        let folder_open = open_menu == Some(ComposerMenu::Folder);
        let apps_open = open_menu == Some(ComposerMenu::Apps);
        let hover_ink = look.ink_hover;

        let folder_trigger = (!self.folders.is_empty()).then(|| {
            let st_f = state.clone();
            let st_fb = state.clone();
            let label = folder
                .clone()
                .unwrap_or_else(|| SharedString::from("Work in a folder"));
            div()
                .id(ElementId::from((self.id.clone(), "folder-trigger")))
                .role(Role::Button)
                .aria_label(label.clone())
                .test_support()
                .relative()
                .min_w_0()
                .h(toolbar_h)
                .rounded(px(24.0 * u))
                .flex()
                .items_center()
                .gap(px(26.752 * u))
                .cursor(CursorStyle::PointingHand)
                .text_color(if folder_open {
                    look.ink_hover
                } else {
                    look.ink_muted
                })
                .hover(move |s| s.text_color(hover_ink))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_f.update(cx, |s, cx| s.toggle_menu(ComposerMenu::Folder, cx));
                })
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |b, _, cx| {
                                st_fb.update(cx, |s, _| s.folder_bounds.set(b));
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                )
                .child(icon_el(
                    ComposerIcon::FolderColor,
                    px(67.0 * u),
                    look.ink_muted,
                ))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(label_size)
                        .line_height(label_size)
                        .child(label),
                )
        });

        let apps_trigger = (!self.apps.is_empty()).then(|| {
            let st_a = state.clone();
            let st_ab = state.clone();
            let mut logos_row = div().flex_none().flex().items_center().gap(px(24.0 * u));
            for app in self.apps.iter().take(3) {
                logos_row =
                    logos_row.child(icon_el(ComposerIcon::App(app.logo), px(50.0 * u), look.ink));
            }

            div()
                .id(ElementId::from((self.id.clone(), "apps-trigger")))
                .role(Role::Button)
                .aria_label("Connect apps")
                .test_support()
                .relative()
                .flex_none()
                .ml_auto()
                .h(toolbar_h)
                .rounded(px(24.0 * u))
                .flex()
                .items_center()
                .gap(px(36.0 * u))
                .cursor(CursorStyle::PointingHand)
                .text_color(if apps_open {
                    look.ink_hover
                } else {
                    look.ink_muted
                })
                .hover(move |s| s.text_color(hover_ink))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_a.update(cx, |s, cx| s.toggle_menu(ComposerMenu::Apps, cx));
                })
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |b, _, cx| {
                                st_ab.update(cx, |s, _| s.apps_bounds.set(b));
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                )
                .child(
                    div()
                        .text_size(label_size)
                        .line_height(label_size)
                        .whitespace_nowrap()
                        .child("Connect apps"),
                )
                .child(logos_row)
        });

        let tray_foot = div()
            .absolute()
            .left(px((78.5 + FRAME_UNITS) * u))
            .right(px((73.0 + FRAME_UNITS) * u))
            .bottom(px(0.))
            .h(px((FOOT_BODY_UNITS + FRAME_UNITS) * u))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(48.0 * u))
            .when_some(folder_trigger, |d, f| d.child(f))
            .when_some(apps_trigger, |d, a| d.child(a));

        // Open dropdown menu (if any)
        let menu_el = open_menu.map(|which| {
            let menu_w = px(1100.0 * u);
            let anchor_b = match which {
                ComposerMenu::Model => model_bounds,
                ComposerMenu::Folder => folder_bounds,
                ComposerMenu::Apps => apps_bounds,
            };
            let align_start = which == ComposerMenu::Folder;
            let title: Option<&'static str> = match which {
                ComposerMenu::Model => None,
                ComposerMenu::Folder => Some("Work in a folder"),
                ComposerMenu::Apps => Some("Apps"),
            };

            let rows: Vec<MenuRow> = match which {
                ComposerMenu::Model => self
                    .models
                    .iter()
                    .map(|m| MenuRow {
                        id: m.id.clone(),
                        label: m.name.clone(),
                        description: m.description.clone(),
                        icon: m.logo.map(ComposerIcon::Model),
                        checked: active_model.is_some_and(|a| a.id == m.id),
                    })
                    .collect(),
                ComposerMenu::Folder => self
                    .folders
                    .iter()
                    .map(|f| MenuRow {
                        id: f.clone(),
                        label: f.clone(),
                        description: None,
                        icon: Some(ComposerIcon::FolderOutline),
                        checked: folder.as_ref() == Some(f),
                    })
                    .collect(),
                ComposerMenu::Apps => self
                    .apps
                    .iter()
                    .map(|a| MenuRow {
                        id: a.id.clone(),
                        label: a.name.clone(),
                        description: None,
                        icon: Some(ComposerIcon::App(a.logo)),
                        checked: connected_apps.iter().any(|id| id == &a.id),
                    })
                    .collect(),
            };

            let est_row_h = if which == ComposerMenu::Model {
                px(172.0 * u)
            } else {
                px(128.0 * u)
            };
            let est_title_h = if title.is_some() {
                px(90.0 * u)
            } else {
                px(0.)
            };
            let est_h = est_title_h + est_row_h * (rows.len() as f32) + px(48.0 * u);

            let open_up = f32::from(anchor_b.origin.y) >= f32::from(est_h) + 16.0;
            let pos_x = if align_start {
                anchor_b.origin.x
            } else {
                (anchor_b.origin.x + anchor_b.size.width - menu_w).max(px(8.))
            };
            let pos_y = if open_up {
                (anchor_b.origin.y - est_h - px(8.)).max(px(8.))
            } else {
                anchor_b.origin.y + anchor_b.size.height + px(8.)
            };

            let st_dismiss = state.clone();
            let mut panel = div()
                .id(ElementId::from((self.id.clone(), "menu-panel")))
                .w(menu_w)
                .p(px(20.0 * u))
                .rounded(px(92.758 * u))
                .bg(look.card)
                .border(px(4.0 * u))
                .border_color(look.line)
                .shadow(look.menu_shadow(u))
                .flex()
                .flex_col()
                .on_mouse_down_out(move |_, _, cx| {
                    st_dismiss.update(cx, |s, cx| {
                        s.open_menu = None;
                        cx.notify();
                    });
                });

            if let Some(t) = title {
                panel = panel.child(
                    div()
                        .pt(px(24.0 * u))
                        .px(px(48.0 * u))
                        .pb(px(12.0 * u))
                        .text_size(px(44.0 * u))
                        .line_height(px(55.0 * u))
                        .text_color(look.ink_muted)
                        .child(t),
                );
            }

            for (r_idx, row) in rows.into_iter().enumerate() {
                let is_hov = hovered_menu_row == Some(r_idx);
                let st_hov = state.clone();
                let st_pick = state.clone();
                let row_id = row.id.clone();
                let models_ref = self.models.clone();
                let on_model = self.on_model_change.clone();
                let on_folder = self.on_folder_change.clone();
                let on_apps = self.on_apps_change.clone();

                let option = div()
                    .id(ElementId::from((self.id.clone(), format!("opt-{r_idx}"))))
                    .role(Role::Button)
                    .aria_label(row.label.clone())
                    .test_support()
                    .py(px(32.0 * u))
                    .px(px(48.0 * u))
                    .rounded(px(68.758 * u))
                    .when(is_hov, |d| d.bg(look.menu_fill))
                    .flex()
                    .items_center()
                    .gap(px(34.0 * u))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            s.hovered_menu_row = if *h { Some(r_idx) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| match which {
                        ComposerMenu::Model => {
                            st_pick.update(cx, |s, cx| s.pick_model(row_id.clone(), cx));
                            if let Some(m) = models_ref.iter().find(|m| m.id == row_id)
                                && let Some(cb) = &on_model
                            {
                                cb(m, window, cx);
                            }
                        }
                        ComposerMenu::Folder => {
                            let next =
                                st_pick.update(cx, |s, cx| s.pick_folder(row_id.clone(), cx));
                            if let Some(cb) = &on_folder {
                                cb(next.as_deref(), window, cx);
                            }
                        }
                        ComposerMenu::Apps => {
                            let list = st_pick.update(cx, |s, cx| s.toggle_app(row_id.clone(), cx));
                            if let Some(cb) = &on_apps {
                                cb(&list, window, cx);
                            }
                        }
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(64.0 * u))
                            .h(px(64.0 * u))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when_some(row.icon, |d, ic| {
                                d.child(icon_el(ic, px(64.0 * u), look.ink))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.0 * u))
                            .child(
                                div()
                                    .text_size(px(58.0 * u))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(69.6 * u))
                                    .text_color(look.ink)
                                    .child(row.label),
                            )
                            .when_some(row.description, |d, desc| {
                                d.child(
                                    div()
                                        .text_size(px(44.0 * u))
                                        .line_height(px(55.0 * u))
                                        .text_color(look.ink_muted)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(desc),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(56.0 * u))
                            .h(px(56.0 * u))
                            .when(row.checked, |d| {
                                d.child(icon_el(ComposerIcon::Check, px(56.0 * u), look.ink))
                            }),
                    );

                panel = panel.child(option);
            }

            deferred(
                anchored()
                    .position(point(pos_x, pos_y))
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2)
        });

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .h(total_h)
            .font_family(theme.font_family)
            .text_color(look.ink_muted)
            .child(div().absolute().inset_0().child(measure_overlay))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(92.758 * u))
                    .bg(look.tray)
                    .child(tray_foot),
            )
            .child(card)
            .when_some(menu_el, |d, m| d.child(m))
    }
}

struct MenuRow {
    id: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<ComposerIcon>,
    checked: bool,
}

fn shimmer_label_el(
    text: SharedString,
    font_size: Pixels,
    base_color: Hsla,
    shine_color: Hsla,
    font_family: SharedString,
    elapsed_ms: f32,
) -> AnyElement {
    let phase = (elapsed_ms % SHIMMER_LOAD_MS) / SHIMMER_LOAD_MS;
    let text_paint = text.clone();
    let family_paint = font_family;

    div()
        .relative()
        .h(font_size)
        .child(
            div()
                .text_size(font_size)
                .line_height(font_size)
                .text_color(base_color)
                .whitespace_nowrap()
                .child(text),
        )
        .child(
            div().absolute().inset_0().child(
                canvas(
                    move |_, window, _| {
                        let f = font(family_paint.clone());
                        let run = TextRun {
                            len: text_paint.len(),
                            font: f,
                            color: shine_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        window
                            .text_system()
                            .shape_line(text_paint.clone(), font_size, &[run], None)
                    },
                    move |bounds: Bounds<Pixels>, shaped: ShapedLine, window: &mut Window, cx| {
                        let w = f32::from(bounds.size.width).max(1.0);
                        let band_w = (w * 0.36).max(20.0);
                        let cx_pos = -band_w + (w + 2.0 * band_w) * phase;
                        let clip = Bounds::new(
                            point(bounds.origin.x + px(cx_pos - band_w * 0.5), bounds.origin.y),
                            gpui_kit::size(px(band_w), bounds.size.height),
                        );
                        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                            let _ = shaped.paint(
                                bounds.origin,
                                font_size,
                                gpui_kit::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        });
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}
