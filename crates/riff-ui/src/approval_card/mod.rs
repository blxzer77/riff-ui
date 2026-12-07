//! riff-uiux `ApprovalCard`: an agent asks before it acts — risk badge,
//! preview well, Approve and Deny with keyboard shortcuts, a pausing
//! countdown, and a morph into a resolved row.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, TextRun,
    Toggled, Window, canvas, div, font, img, point, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::tabular_figures;
use crate::spinner::Spinner;
use crate::theme::RiffTheme;
use style::{COMPACT_BP, Look, NARROW_BP};

#[cfg(target_os = "macos")]
const APPROVE_KBD: &str = "⌘↵";
#[cfg(not(target_os = "macos"))]
const APPROVE_KBD: &str = "Ctrl ↵";

const SHIELD_CHECK_PATH: &str = "M12 2.5L4.5 5.5V11.2C4.5 16.2 7.7 20.3 12 21.8C16.3 20.3 19.5 16.2 19.5 11.2V5.5L12 2.5ZM9 12.2L11.1 14.3L15.2 10.1";
const MAIL_PATH: &str = "M4 6H20A2 2 0 0 1 22 8V16A2 2 0 0 1 20 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6ZM22 7L13.03 12.7A1.94 1.94 0 0 1 10.97 12.7L2 7";
const TRASH_PATH: &str = "M3 6H21M8 6V4A2 2 0 0 1 10 2H14A2 2 0 0 1 16 4V6M19 6V20A2 2 0 0 1 17 22H7A2 2 0 0 1 5 20V6M10 11V17M14 11V17";
const ROCKET_PATH: &str = "M4.5 16.5C3 17.76 2.5 21.5 2.5 21.5C2.5 21.5 6.24 21 7.5 19.5C8.21 18.66 8.2 17.37 7.41 16.59C6.63 15.8 5.34 15.79 4.5 16.5ZM12 15L9 12A22 22 0 0 1 11 8.05A12.88 12.88 0 0 1 22 2C22 4.72 21.22 9.5 16 13A22.18 22.18 0 0 1 12 15ZM9 12H4C4 12 4.55 8.97 6 8C7.62 6.92 11 8 11 8M12 15V20C12 20 15.03 19.45 16 18C17.08 16.38 16 13 16 13";
const TERMINAL_PATH: &str = "M4 17L10 11L4 5M12 19H20";
const DATABASE_PATH: &str =
    "M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5ZM3 5V19A9 3 0 0 0 21 19V5M3 12A9 3 0 0 0 21 12";
const CREDIT_CARD_PATH: &str =
    "M4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17V7A2 2 0 0 1 4 5ZM2 10H22";

/// Risk pill level shown on an [`ApprovalCard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalRisk {
    Low,
    Medium,
    High,
}

impl ApprovalRisk {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Self::Low => "Low risk",
            Self::Medium => "Medium risk",
            Self::High => "High risk",
        }
    }
}

/// Icon displayed inside the 32×32 header tile of [`ApprovalCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalIcon {
    #[default]
    ShieldCheck,
    Mail,
    Trash,
    Rocket,
    Terminal,
    Database,
    CreditCard,
}

impl ApprovalIcon {
    fn cache_index(self) -> usize {
        match self {
            Self::ShieldCheck => 0,
            Self::Mail => 1,
            Self::Trash => 2,
            Self::Rocket => 3,
            Self::Terminal => 4,
            Self::Database => 5,
            Self::CreditCard => 6,
        }
    }

    fn svg_path(self) -> &'static str {
        match self {
            Self::ShieldCheck => SHIELD_CHECK_PATH,
            Self::Mail => MAIL_PATH,
            Self::Trash => TRASH_PATH,
            Self::Rocket => ROCKET_PATH,
            Self::Terminal => TERMINAL_PATH,
            Self::Database => DATABASE_PATH,
            Self::CreditCard => CREDIT_CARD_PATH,
        }
    }
}

/// One key-value detail row inside [`ApprovalCard`]'s preview well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalDetail {
    pub label: SharedString,
    pub value: SharedString,
}

impl ApprovalDetail {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Resolution status of [`ApprovalCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalStatus {
    #[default]
    Pending,
    Approved,
    Denied,
}

/// Why an [`ApprovalCard`] was denied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DenyReason {
    #[default]
    User,
    Timeout,
}

/// Where the footer actions sit relative to the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalActions {
    #[default]
    Tray,
    Card,
}

pub type ApproveHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type DenyHandler = Rc<dyn Fn(DenyReason, &mut Window, &mut App) + 'static>;
pub type ApprovalVoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Deterministic state overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct ApprovalCardPin {
    pub freeze: Option<Duration>,
    pub always_checked: Option<bool>,
}

/// Formats remaining countdown seconds as `m:ss` or `h:mm:ss`.
pub fn format_countdown(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/* ---------- Rasterized tile icons via swash::zeno ---------- */

pub(crate) fn raster_approval_icon(icon: ApprovalIcon, dark: bool) -> Arc<RenderImage> {
    static CACHE: [OnceLock<Arc<RenderImage>>; 14] = [const { OnceLock::new() }; 14];
    let idx = icon.cache_index() * 2 + usize::from(dark);
    CACHE[idx]
        .get_or_init(|| {
            let size_px = 64u32;
            let scale = size_px as f32 / 24.0;
            let mut st = Stroke::new(1.75);
            st.cap(Cap::Round).join(Join::Round);
            let mut mask = vec![0u8; (size_px * size_px) as usize];
            let cmds = crate::paint::parse_svg_path(icon.svg_path());
            Mask::new(cmds.as_slice())
                .size(size_px, size_px)
                .origin(Origin::TopLeft)
                .transform(Some(Transform::scale(scale, scale)))
                .style(Style::Stroke(st))
                .render_into(&mut mask, None);
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            let mut bgra = vec![0u8; mask.len() * 4];
            for (i, &cov) in mask.iter().enumerate() {
                if cov == 0 {
                    continue;
                }
                let p = i * 4;
                bgra[p] = (rgb[2] * 255.0).round() as u8;
                bgra[p + 1] = (rgb[1] * 255.0).round() as u8;
                bgra[p + 2] = (rgb[0] * 255.0).round() as u8;
                bgra[p + 3] = cov;
            }
            let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid approval icon");
            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
        })
        .clone()
}

/* ---------- Inline stroke glyphs ---------- */

fn clock_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width.as_f32() / 14.0;
                    let p = |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                    let r = point(px(5.4 * s), px(5.4 * s));
                    let mut pb = PathBuilder::stroke(px(1.4 * s));
                    pb.move_to(p(12.4, 7.0));
                    pb.arc_to(r, px(0.), false, true, p(7.0, 12.4));
                    pb.arc_to(r, px(0.), false, true, p(1.6, 7.0));
                    pb.arc_to(r, px(0.), false, true, p(7.0, 1.6));
                    pb.arc_to(r, px(0.), false, true, p(12.4, 7.0));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                    let mut hands = PathBuilder::stroke(px(1.4 * s));
                    hands.move_to(p(7.0, 4.1));
                    hands.line_to(p(7.0, 7.0));
                    hands.line_to(p(9.1, 8.2));
                    if let Ok(path) = hands.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn checkbox_tick(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(10.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width.as_f32() / 10.0;
                    let p = |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                    let mut pb = PathBuilder::stroke(px(1.8 * s));
                    pb.move_to(p(1.8, 5.2));
                    pb.line_to(p(4.1, 7.5));
                    pb.line_to(p(8.4, 2.6));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn resolved_check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width.as_f32() / 12.0;
                    let p = |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                    let mut pb = PathBuilder::stroke(px(1.8 * s));
                    pb.move_to(p(2.4, 6.3));
                    pb.line_to(p(4.9, 8.8));
                    pb.line_to(p(9.7, 3.5));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn resolved_x_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width.as_f32() / 12.0;
                    let p = |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                    let mut pb = PathBuilder::stroke(px(1.8 * s));
                    pb.move_to(p(3.2, 3.2));
                    pb.line_to(p(8.8, 8.8));
                    pb.move_to(p(8.8, 3.2));
                    pb.line_to(p(3.2, 8.8));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- State & Component ---------- */

struct ApprovalState {
    status: ApprovalStatus,
    always: bool,
    resolved_always: bool,
    deny_reason: DenyReason,
    card_hovered: bool,
    checkbox_hovered: bool,
    configured_expires: Option<u32>,
    remaining_ms: u64,
    paused: bool,
    tick_pending: bool,
    expired_fired: bool,
    measured_width: Cell<Pixels>,
    focus_handle: FocusHandle,
}

impl ApprovalState {
    fn new(
        default_status: ApprovalStatus,
        expires_in: Option<u32>,
        init_width: Pixels,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            status: default_status,
            always: false,
            resolved_always: false,
            deny_reason: DenyReason::User,
            card_hovered: false,
            checkbox_hovered: false,
            configured_expires: expires_in,
            remaining_ms: u64::from(expires_in.unwrap_or(0)) * 1000,
            paused: false,
            tick_pending: false,
            expired_fired: false,
            measured_width: Cell::new(init_width),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Focusable for ApprovalState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Interactive agent action approval card with risk badge, preview well,
/// pausing countdown, shortcuts, and resolved row morph.
#[derive(IntoElement)]
pub struct ApprovalCard {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    risk: Option<ApprovalRisk>,
    icon: ApprovalIcon,
    details: Vec<ApprovalDetail>,
    preview: Option<AnyElement>,
    status: Option<ApprovalStatus>,
    default_status: ApprovalStatus,
    on_approve: Option<ApproveHandler>,
    on_deny: Option<DenyHandler>,
    on_edit: Option<ApprovalVoidHandler>,
    expires_in: Option<u32>,
    on_expire: Option<ApprovalVoidHandler>,
    allow_always: bool,
    always_label: SharedString,
    approve_label: SharedString,
    deny_label: SharedString,
    edit_label: SharedString,
    shortcuts: bool,
    label: Option<SharedString>,
    actions: ApprovalActions,
    busy: bool,
    resolved_time: Option<SharedString>,
    resolved_always: Option<bool>,
    resolved_reason: Option<DenyReason>,
    width: Option<Pixels>,
    pin: Option<ApprovalCardPin>,
}

impl ApprovalCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            risk: None,
            icon: ApprovalIcon::default(),
            details: Vec::new(),
            preview: None,
            status: None,
            default_status: ApprovalStatus::Pending,
            on_approve: None,
            on_deny: None,
            on_edit: None,
            expires_in: None,
            on_expire: None,
            allow_always: true,
            always_label: "Always allow this action".into(),
            approve_label: "Approve".into(),
            deny_label: "Deny".into(),
            edit_label: "Edit".into(),
            shortcuts: true,
            label: None,
            actions: ApprovalActions::Tray,
            busy: false,
            resolved_time: None,
            resolved_always: None,
            resolved_reason: None,
            width: None,
            pin: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn risk(mut self, risk: ApprovalRisk) -> Self {
        self.risk = Some(risk);
        self
    }

    pub fn icon(mut self, icon: ApprovalIcon) -> Self {
        self.icon = icon;
        self
    }

    pub fn details(mut self, details: impl IntoIterator<Item = ApprovalDetail>) -> Self {
        self.details = details.into_iter().collect();
        self
    }

    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push(ApprovalDetail::new(label, value));
        self
    }

    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
        self
    }

    pub fn preview_text(mut self, text: impl Into<SharedString>) -> Self {
        self.preview = Some(div().child(text.into()).into_any_element());
        self
    }

    pub fn status(mut self, status: ApprovalStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn default_status(mut self, status: ApprovalStatus) -> Self {
        self.default_status = status;
        self
    }

    pub fn on_approve(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    pub fn on_deny(
        mut self,
        handler: impl Fn(DenyReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_deny = Some(Rc::new(handler));
        self
    }

    pub fn on_edit(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    pub fn expires_in(mut self, seconds: u32) -> Self {
        self.expires_in = Some(seconds);
        self
    }

    pub fn on_expire(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_expire = Some(Rc::new(handler));
        self
    }

    pub fn allow_always(mut self, allow: bool) -> Self {
        self.allow_always = allow;
        self
    }

    pub fn always_label(mut self, label: impl Into<SharedString>) -> Self {
        self.always_label = label.into();
        self
    }

    pub fn approve_label(mut self, label: impl Into<SharedString>) -> Self {
        self.approve_label = label.into();
        self
    }

    pub fn deny_label(mut self, label: impl Into<SharedString>) -> Self {
        self.deny_label = label.into();
        self
    }

    pub fn edit_label(mut self, label: impl Into<SharedString>) -> Self {
        self.edit_label = label.into();
        self
    }

    pub fn shortcuts(mut self, show: bool) -> Self {
        self.shortcuts = show;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let l = label.into();
        self.label = (!l.is_empty()).then_some(l);
        self
    }

    pub fn actions(mut self, actions: ApprovalActions) -> Self {
        self.actions = actions;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn resolved_time(mut self, time: impl Into<SharedString>) -> Self {
        self.resolved_time = Some(time.into());
        self
    }

    pub fn resolved_always(mut self, always: bool) -> Self {
        self.resolved_always = Some(always);
        self
    }

    pub fn resolved_reason(mut self, reason: DenyReason) -> Self {
        self.resolved_reason = Some(reason);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ApprovalCardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ApprovalCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_w = self.width.unwrap_or(px(480.));
        let init_status = self.default_status;
        let init_expires = self.expires_in;

        let state: Entity<ApprovalState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                ApprovalState::new(init_status, init_expires, init_w, cx)
            });

        let controlled_status = self.status.is_some();
        let (
            inner_status,
            inner_always,
            state_resolved_always,
            state_deny_reason,
            cb_hovered,
            measured_w,
            focus_handle,
            remaining_secs,
            just_expired,
        ) = state.update(cx, |s, cx| {
            if s.configured_expires != self.expires_in {
                s.configured_expires = self.expires_in;
                s.remaining_ms = u64::from(self.expires_in.unwrap_or(0)) * 1000;
                s.expired_fired = false;
            }
            let is_focused = s.focus_handle.contains_focused(window, cx);
            let cur_status = self.status.unwrap_or(s.status);
            let mut expired_now = false;

            let rem_secs = if let Some(secs) = self.expires_in {
                if frozen.is_some() {
                    s.paused = true;
                    secs
                } else if cur_status == ApprovalStatus::Pending && secs > 0 {
                    let paused = self.busy || s.card_hovered || is_focused;
                    s.paused = paused;
                    if s.remaining_ms == 0 && !s.expired_fired {
                        s.expired_fired = true;
                        s.deny_reason = DenyReason::Timeout;
                        if !controlled_status {
                            s.status = ApprovalStatus::Denied;
                        }
                        expired_now = true;
                    } else if !paused && s.remaining_ms > 0 && !s.tick_pending {
                        s.tick_pending = true;
                        let started = cx.background_executor().now();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(200))
                                .await;
                            let elapsed = cx
                                .background_executor()
                                .now()
                                .saturating_duration_since(started)
                                .as_millis() as u64;
                            let dt = elapsed.max(200);
                            let _ = this.update(cx, |s, cx| {
                                s.tick_pending = false;
                                if !s.paused && s.remaining_ms > 0 {
                                    s.remaining_ms = s.remaining_ms.saturating_sub(dt);
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                    s.remaining_ms.div_ceil(1000) as u32
                } else {
                    s.paused = true;
                    s.remaining_ms.div_ceil(1000) as u32
                }
            } else {
                s.paused = true;
                0
            };

            (
                s.status,
                s.always,
                s.resolved_always,
                s.deny_reason,
                s.checkbox_hovered,
                s.measured_width.get(),
                s.focus_handle.clone(),
                rem_secs,
                expired_now,
            )
        });

        if just_expired {
            let on_expire = self.on_expire.clone();
            let on_deny = self.on_deny.clone();
            window.defer(cx, move |window, cx| {
                if let Some(cb) = &on_expire {
                    cb(window, cx);
                }
                if let Some(cb) = &on_deny {
                    cb(DenyReason::Timeout, window, cx);
                }
                window.refresh();
            });
        }

        let effective_status = self.status.unwrap_or(inner_status);
        let always_checked = pin
            .as_ref()
            .and_then(|p| p.always_checked)
            .unwrap_or(inner_always);
        let effective_resolved_always = self.resolved_always.unwrap_or(state_resolved_always);
        let effective_reason = self.resolved_reason.unwrap_or(state_deny_reason);

        let width_now = self.width.unwrap_or(measured_w);
        let compact = width_now <= COMPACT_BP;
        let narrow = width_now <= NARROW_BP;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let tray_label_el = self.label.clone().map(|lbl| {
            div()
                .w_full()
                .pt(px(6.))
                .px(px(8.))
                .pb(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .line_height(px(16.))
                .text_color(look.muted)
                .child(lbl)
        });

        let body_els: Vec<AnyElement> = match effective_status {
            ApprovalStatus::Pending => {
                // Header
                let tile = div()
                    .flex_none()
                    .size(px(32.))
                    .rounded(px(9.))
                    .bg(look.tile)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(ImageSource::Render(raster_approval_icon(
                            self.icon, look.dark,
                        )))
                        .flex_none()
                        .size(px(16.))
                        .object_fit(ObjectFit::Contain),
                    );

                let titles = div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(1.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(self.title.clone()),
                    )
                    .when_some(self.description.clone(), |d, desc| {
                        d.child(
                            div()
                                .mt(px(1.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.text)
                                .child(desc),
                        )
                    });

                let risk_pill = self.risk.map(|risk| {
                    let (r_bg, r_ink) = match risk {
                        ApprovalRisk::Low => (look.low_bg, look.low_ink),
                        ApprovalRisk::Medium => (look.med_bg, look.med_ink),
                        ApprovalRisk::High => (look.high_bg, look.high_ink),
                    };
                    div()
                        .flex_none()
                        .h(px(22.))
                        .mt(px(1.))
                        .pl(px(8.))
                        .pr(px(9.))
                        .rounded_full()
                        .bg(r_bg)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(16.))
                        .text_color(r_ink)
                        .whitespace_nowrap()
                        .child(
                            div()
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(r_ink.opacity(0.8)),
                        )
                        .child(if narrow {
                            risk.short_label()
                        } else {
                            risk.full_label()
                        })
                });

                let header = div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(if narrow { px(10.) } else { px(12.) })
                    .child(tile)
                    .child(titles)
                    .when_some(risk_pill, |d, pill| d.child(pill));

                // Preview well (custom preview and/or key-value details)
                let has_preview = self.preview.is_some();
                let has_details = !self.details.is_empty();
                let preview_well = (has_preview || has_details).then(|| {
                    let detail_label_w = if has_details {
                        let label_font = font(theme.font_family.clone());
                        let max_natural = self
                            .details
                            .iter()
                            .map(|d| {
                                let run = TextRun {
                                    len: d.label.len(),
                                    font: label_font.clone(),
                                    color: look.muted,
                                    ..Default::default()
                                };
                                window
                                    .text_system()
                                    .shape_line(d.label.clone(), px(13.), &[run], None)
                                    .width
                            })
                            .fold(px(0.), Pixels::max);
                        let cap = px(180.).min(((width_now - px(64.)) * 0.4).max(px(64.)));
                        px(max_natural.as_f32().ceil()).min(cap)
                    } else {
                        px(0.)
                    };

                    let details_el = has_details.then(|| {
                        let mut list = div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .when(has_preview, |d| {
                                d.pt(px(12.)).border_t_1().border_color(look.line)
                            });
                        for detail in &self.details {
                            list = list.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_baseline()
                                    .gap(if narrow { px(12.) } else { px(16.) })
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(detail_label_w)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_color(look.muted)
                                            .child(detail.label.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_color(look.ink)
                                            .child(detail.value.clone()),
                                    ),
                            );
                        }
                        list
                    });

                    div()
                        .w_full()
                        .mt(px(14.))
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(look.soft)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .when_some(self.preview, |d, el| {
                            d.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(el),
                            )
                        })
                        .when_some(details_el, |d, dl| d.child(dl))
                });

                // Optional always checkbox
                let busy = self.busy;
                let always_row = self.allow_always.then(|| {
                    let st_cb_hov = state.clone();
                    let st_cb_click = state.clone();
                    let box_el = if always_checked {
                        div()
                            .flex_none()
                            .mt(px(1.))
                            .size(px(16.))
                            .rounded(px(5.))
                            .bg(look.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(checkbox_tick(look.primary_ink))
                    } else {
                        div()
                            .flex_none()
                            .mt(px(1.))
                            .size(px(16.))
                            .rounded(px(5.))
                            .bg(look.bg)
                            .border_1()
                            .border_color(if cb_hovered && !busy {
                                look.box_hover
                            } else {
                                look.box_border
                            })
                    };

                    div()
                        .id(ElementId::from((self.id.clone(), "always")))
                        .role(Role::CheckBox)
                        .aria_label(self.always_label.clone())
                        .aria_toggled(if always_checked {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .mt(px(14.))
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .when(busy, |d| d.opacity(0.5).cursor_not_allowed())
                        .when(!busy, |d| {
                            d.cursor_pointer()
                                .on_hover(move |over, _, cx| {
                                    st_cb_hov.update(cx, |s, cx| {
                                        if s.checkbox_hovered != *over {
                                            s.checkbox_hovered = *over;
                                            cx.notify();
                                        }
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    st_cb_click.update(cx, |s, cx| {
                                        s.always = !s.always;
                                        cx.notify();
                                    });
                                })
                        })
                        .child(box_el)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.text)
                                .child(self.always_label.clone()),
                        )
                        .test_support()
                });

                // Footer: optional timer + Edit / Deny / Approve buttons
                let timer_el = self.expires_in.map(|_| {
                    let is_low = remaining_secs <= 10;
                    let timer_color = if is_low { look.timer_low } else { look.muted };
                    let timer_text: SharedString =
                        format!("Expires in {}", format_countdown(remaining_secs)).into();
                    div()
                        .id(ElementId::from((self.id.clone(), "timer")))
                        .role(Role::Status)
                        .aria_label(timer_text.clone())
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(timer_color)
                        .whitespace_nowrap()
                        .child(clock_icon(timer_color))
                        .child(timer_text)
                        .test_support()
                });

                let show_kbd = self.shortcuts && !compact;
                let btn_hover = look.hover;
                let ink_color = look.ink;
                let primary_hover = look.primary_hover;

                let edit_btn = self.on_edit.clone().map(|on_edit| {
                    div()
                        .id(ElementId::from((self.id.clone(), "edit")))
                        .role(Role::Button)
                        .aria_label(self.edit_label.clone())
                        .when(compact, |d| d.flex_1())
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(look.text)
                        .whitespace_nowrap()
                        .when(busy, |d| d.opacity(0.5).cursor_not_allowed())
                        .when(!busy, |d| {
                            d.cursor_pointer()
                                .hover(move |s| s.bg(btn_hover).text_color(ink_color))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    on_edit(window, cx);
                                })
                        })
                        .child(self.edit_label.clone())
                        .test_support()
                });

                let deny_btn = {
                    let st_deny = state.clone();
                    let on_deny = self.on_deny.clone();
                    div()
                        .id(ElementId::from((self.id.clone(), "deny")))
                        .role(Role::Button)
                        .aria_label(self.deny_label.clone())
                        .when(compact, |d| d.flex_1())
                        .h(px(34.))
                        .pl(px(12.))
                        .pr(if show_kbd { px(8.) } else { px(12.) })
                        .rounded(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .when(busy, |d| d.opacity(0.5).cursor_not_allowed())
                        .when(!busy, |d| {
                            d.cursor_pointer()
                                .hover(move |s| s.bg(btn_hover))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    if !controlled_status {
                                        st_deny.update(cx, |s, cx| {
                                            s.status = ApprovalStatus::Denied;
                                            s.deny_reason = DenyReason::User;
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &on_deny {
                                        cb(DenyReason::User, window, cx);
                                    }
                                })
                        })
                        .child(self.deny_label.clone())
                        .when(show_kbd, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .min_w(px(20.))
                                    .h(px(20.))
                                    .px(px(5.))
                                    .rounded(px(6.))
                                    .bg(look.kbd)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(14.))
                                    .text_color(look.muted)
                                    .child("Esc"),
                            )
                        })
                        .test_support()
                };

                let approve_btn = {
                    let st_app = state.clone();
                    let on_approve = self.on_approve.clone();
                    let allow_always = self.allow_always;
                    let has_trailing = busy || show_kbd;

                    let trailing: Option<AnyElement> = if busy {
                        let mut sp = Spinner::new().size(px(14.)).color(look.primary_ink);
                        if let Some(at) = frozen {
                            sp = sp.freeze_motion_at(at);
                        }
                        Some(sp.into_any_element())
                    } else if show_kbd {
                        Some(
                            div()
                                .flex_none()
                                .min_w(px(20.))
                                .h(px(20.))
                                .px(px(5.))
                                .rounded(px(6.))
                                .bg(look.primary_kbd)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(14.))
                                .text_color(look.primary_kbd_ink)
                                .child(APPROVE_KBD)
                                .into_any_element(),
                        )
                    } else {
                        None
                    };

                    div()
                        .id(ElementId::from((self.id.clone(), "approve")))
                        .role(Role::Button)
                        .aria_label(self.approve_label.clone())
                        .when(compact, |d| d.flex_1())
                        .h(px(34.))
                        .pl(px(12.))
                        .pr(if has_trailing { px(8.) } else { px(12.) })
                        .rounded(px(10.))
                        .bg(look.primary)
                        .shadow(look.primary_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(look.primary_ink)
                        .whitespace_nowrap()
                        .when(busy, |d| d.cursor_not_allowed())
                        .when(!busy, |d| {
                            d.cursor_pointer()
                                .hover(move |s| s.bg(primary_hover))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    let chosen = if allow_always {
                                        st_app.read(cx).always
                                    } else {
                                        false
                                    };
                                    if !controlled_status {
                                        st_app.update(cx, |s, cx| {
                                            s.status = ApprovalStatus::Approved;
                                            s.resolved_always = chosen;
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &on_approve {
                                        cb(chosen, window, cx);
                                    }
                                })
                        })
                        .child(self.approve_label.clone())
                        .when_some(trailing, |d, el| d.child(el))
                        .test_support()
                };

                let actions_group = div()
                    .when(!compact, |d| d.ml_auto())
                    .when(compact, |d| d.w_full())
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .when_some(edit_btn, |d, b| d.child(b))
                    .child(deny_btn)
                    .child(approve_btn);

                let foot_base = div()
                    .w_full()
                    .flex()
                    .when(!compact, |d| d.items_center().gap(px(8.)))
                    .when(compact, |d| d.flex_col().gap(px(8.)))
                    .when_some(timer_el, |d, t| d.child(t))
                    .child(actions_group);

                let in_card = self.actions == ApprovalActions::Card;
                let mut card = div()
                    .w_full()
                    .p(if narrow { px(14.) } else { px(16.) })
                    .rounded(px(16.))
                    .bg(look.bg)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .child(header)
                    .when_some(preview_well, |d, el| d.child(el))
                    .when_some(always_row, |d, el| d.child(el));

                if in_card {
                    card = card.child(foot_base.mt(px(14.)));
                    vec![card.into_any_element()]
                } else {
                    let tray_foot = foot_base
                        .min_h(px(44.))
                        .pt(px(6.))
                        .pr(px(2.))
                        .pb(px(2.))
                        .pl(px(10.));
                    vec![card.into_any_element(), tray_foot.into_any_element()]
                }
            }
            ApprovalStatus::Approved | ApprovalStatus::Denied => {
                let is_approved = effective_status == ApprovalStatus::Approved;
                let mark = div()
                    .flex_none()
                    .size(px(22.))
                    .rounded_full()
                    .bg(if is_approved { look.ok_bg } else { look.no_bg })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if is_approved {
                        resolved_check_icon(look.ok_ink)
                    } else {
                        resolved_x_icon(look.no_ink)
                    });

                let word = if is_approved {
                    "Approved"
                } else if effective_reason == DenyReason::Timeout {
                    "Expired"
                } else {
                    "Denied"
                };
                let always_part = if is_approved && effective_resolved_always {
                    " · Always"
                } else {
                    ""
                };
                let resolved_time = self.resolved_time.unwrap_or_else(|| "just now".into());
                let time_part = if narrow {
                    String::new()
                } else {
                    format!(" · {resolved_time}")
                };
                let status_text: SharedString = format!("{word}{always_part}{time_part}").into();

                let resolved_card = div()
                    .w_full()
                    .min_h(px(48.))
                    .py(px(12.))
                    .px(px(14.))
                    .rounded(px(16.))
                    .bg(look.bg)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(18.))
                            .text_color(look.ink)
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "resolved-status")))
                            .role(Role::Status)
                            .aria_label(status_text.clone())
                            .flex_none()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(status_text)
                            .test_support(),
                    );
                vec![resolved_card.into_any_element()]
            }
        };

        let st_hov = state.clone();
        let st_key = state.clone();
        let st_measure = state;
        let fh_click = focus_handle.clone();
        let on_approve_key = self.on_approve.clone();
        let on_deny_key = self.on_deny.clone();
        let busy = self.busy;
        let shortcuts_enabled = self.shortcuts;
        let allow_always = self.allow_always;
        let explicit_width = self.width.is_some();

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .track_focus(&focus_handle)
            .tab_index(0)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .on_hover(move |over, _, cx| {
                st_hov.update(cx, |s, cx| {
                    if s.card_hovered != *over {
                        s.card_hovered = *over;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                fh_click.focus(window, cx);
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if effective_status != ApprovalStatus::Pending || busy || !shortcuts_enabled {
                    return;
                }
                if ev.keystroke.key == "escape"
                    && !ev.keystroke.modifiers.control
                    && !ev.keystroke.modifiers.platform
                    && !ev.keystroke.modifiers.alt
                {
                    window.prevent_default();
                    cx.stop_propagation();
                    if !controlled_status {
                        st_key.update(cx, |s, cx| {
                            s.status = ApprovalStatus::Denied;
                            s.deny_reason = DenyReason::User;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_deny_key {
                        cb(DenyReason::User, window, cx);
                    }
                } else if ev.keystroke.key == "enter"
                    && (ev.keystroke.modifiers.platform || ev.keystroke.modifiers.control)
                {
                    window.prevent_default();
                    cx.stop_propagation();
                    let chosen_always = if allow_always {
                        st_key.read(cx).always
                    } else {
                        false
                    };
                    if !controlled_status {
                        st_key.update(cx, |s, cx| {
                            s.status = ApprovalStatus::Approved;
                            s.resolved_always = chosen_always;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_approve_key {
                        cb(chosen_always, window, cx);
                    }
                }
            })
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b: Bounds<Pixels>, window, cx| {
                            if b.size.width > px(0.) {
                                let s = st_measure.read(cx);
                                if (s.measured_width.get() - b.size.width).abs() > px(1.) {
                                    s.measured_width.set(b.size.width);
                                    if !explicit_width {
                                        let st_resize = st_measure.clone();
                                        window.on_next_frame(move |_, cx| {
                                            st_resize.update(cx, |_, cx| cx.notify());
                                        });
                                    }
                                }
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .when_some(tray_label_el, |d, el| d.child(el))
            .children(body_els)
            .test_support()
    }
}
