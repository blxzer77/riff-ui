//! riff-uiux `PermissionRequest`: single-right permission card that lets a user
//! inspect what an agent will do, pick a grant scope (`Just once`, timed, or
//! `Always`), allow or deny, and folds into a compact 1-line status bar with
//! live drain bar and revoke/change/ask-again action.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledText, TestSupportExt as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{hex, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

/// Brand mark rendered in [`PermissionAgent`]'s 32×32 avatar tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionAgentAvatar {
    Claude,
    OpenAi,
    Gemini,
    Initials,
}

/// Requesting agent identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionAgent {
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<PermissionAgentAvatar>,
}

impl PermissionAgent {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            model: None,
            avatar: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn avatar(mut self, avatar: PermissionAgentAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    fn resolved_avatar(&self) -> PermissionAgentAvatar {
        if let Some(a) = self.avatar {
            return a;
        }
        let lower = self.name.to_lowercase();
        if lower.contains("claude") {
            PermissionAgentAvatar::Claude
        } else if lower.contains("openai") || lower.contains("chatgpt") || lower.contains("gpt") {
            PermissionAgentAvatar::OpenAi
        } else if lower.contains("gemini") {
            PermissionAgentAvatar::Gemini
        } else {
            PermissionAgentAvatar::Initials
        }
    }
}

/// Built-in 12px target tool icon displayed beside the target/model subtitle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionToolIcon {
    GitHub,
    Stripe,
    Mail,
}

/// Risk level controlling the header pill, primary allow color, and `Always`
/// scope eligibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionRisk {
    Safe,
    #[default]
    Risky,
    Destructive,
}

/// Row icon inside the `"What will happen"` preview list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionPreviewIcon {
    File,
    Branch,
    Mail,
    User,
    Dollar,
    #[default]
    Dot,
}

/// One impact preview row in [`PermissionRequest`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionPreviewItem {
    pub id: SharedString,
    pub label: SharedString,
    pub meta: Option<SharedString>,
    pub icon: PermissionPreviewIcon,
}

impl PermissionPreviewItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            meta: None,
            icon: PermissionPreviewIcon::Dot,
        }
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        let m = meta.into();
        self.meta = (!m.is_empty()).then_some(m);
        self
    }

    pub fn icon(mut self, icon: PermissionPreviewIcon) -> Self {
        self.icon = icon;
        self
    }
}

/// Duration scope selectable before allowing a permission request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionScope {
    #[default]
    Once,
    Timed,
    Always,
}

/// Recorded allow/deny decision for a [`PermissionRequest`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionDecision {
    pub allow: bool,
    pub scope: PermissionScope,
    /// Epoch milliseconds when the decision was made.
    pub at: i64,
    /// Epoch milliseconds when a [`PermissionScope::Timed`] grant expires.
    pub until: Option<i64>,
}

impl PermissionDecision {
    pub fn allowed(scope: PermissionScope, at: i64, until: Option<i64>) -> Self {
        Self {
            allow: true,
            scope,
            at,
            until,
        }
    }

    pub fn denied(scope: PermissionScope, at: i64) -> Self {
        Self {
            allow: false,
            scope,
            at,
            until: None,
        }
    }
}

pub type ScopeChangeHandler = Rc<dyn Fn(PermissionScope, &mut Window, &mut App) + 'static>;
pub type DecisionChangeHandler =
    Rc<dyn Fn(Option<PermissionDecision>, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct PermissionRequestPin {
    pub expanded_preview: Option<bool>,
}

/// Formats timed grant duration in minutes matching `permission-request.tsx` `p(min)`:
/// multiples of 1440 -> `"{d} day(s)"`, multiples of 60 -> `"{h} hour(s)"`, else `"{m} min"`.
pub fn format_duration_mins(mins: u32) -> String {
    if mins >= 1440 && mins.is_multiple_of(1440) {
        let d = mins / 1440;
        format!("{d} {}", if d == 1 { "day" } else { "days" })
    } else if mins >= 60 && mins.is_multiple_of(60) {
        let h = mins / 60;
        format!("{h} {}", if h == 1 { "hour" } else { "hours" })
    } else {
        format!("{mins} min")
    }
}

/// Formats remaining time in milliseconds for a timed grant (`ee(ms)`).
pub fn format_remaining_ms(remaining_ms: i64) -> String {
    let ms = remaining_ms.max(0) as u64;
    let secs = ms.div_ceil(1000).max(1);
    if secs < 60 {
        return format!("{secs}s left");
    }
    let mins = secs.div_ceil(60);
    if mins < 60 {
        return format!("{mins} min left");
    }
    if mins < 1440 {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h left")
        } else {
            format!("{h}h {m}m left")
        }
    } else {
        let d = mins / 1440;
        let h = (mins % 1440) / 60;
        if h == 0 {
            format!("{d}d left")
        } else {
            format!("{d}d {h}h left")
        }
    }
}

/// Formats an epoch-ms timestamp as local wall-clock time (`HH:MM` in 24h mode or
/// `hh:mm AM/PM` in 12h mode matching `en-US` `toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })`).
pub fn format_clock_time(ts_ms: i64, tz_offset_mins: i32, clock_24h: bool) -> String {
    let total_secs = ts_ms.div_euclid(1000) + i64::from(tz_offset_mins) * 60;
    let day_secs = total_secs.rem_euclid(86_400);
    let hour24 = (day_secs / 3600) as u32;
    let minute = ((day_secs % 3600) / 60) as u32;
    if clock_24h {
        format!("{hour24:02}:{minute:02}")
    } else {
        let (period, hour12) = if hour24 == 0 {
            ("AM", 12)
        } else if hour24 < 12 {
            ("AM", hour24)
        } else if hour24 == 12 {
            ("PM", 12)
        } else {
            ("PM", hour24 - 12)
        };
        format!("{hour12:02}:{minute:02} {period}")
    }
}

/// Filters `scopes` according to `risk`: destructive requests cannot be allowed
/// for [`PermissionScope::Always`].
pub(crate) fn effective_scopes(
    input: &[PermissionScope],
    risk: PermissionRisk,
) -> (Vec<PermissionScope>, bool) {
    let had_always = input.contains(&PermissionScope::Always);
    let mut out: Vec<PermissionScope> = input
        .iter()
        .copied()
        .filter(|s| !(risk == PermissionRisk::Destructive && *s == PermissionScope::Always))
        .collect();
    if out.is_empty() {
        out.push(PermissionScope::Once);
    }
    let always_blocked = risk == PermissionRisk::Destructive && had_always;
    (out, always_blocked)
}

fn agent_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        let mut out = String::new();
        for w in words.iter().take(2) {
            if let Some(c) = w.chars().find(|c| c.is_alphanumeric()) {
                for u in c.to_uppercase() {
                    out.push(u);
                }
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hovered {
    More,
    Scope(PermissionScope),
    Deny,
    Allow,
    ResultAction,
}

struct RequestState {
    scope: PermissionScope,
    decision: Option<PermissionDecision>,
    initialized: bool,
    expanded_preview: bool,
    hovered: Option<Hovered>,
    measured_width: Cell<Pixels>,
}

impl RequestState {
    fn new(
        default_scope: PermissionScope,
        default_decision: Option<PermissionDecision>,
        init_width: Pixels,
    ) -> Self {
        Self {
            scope: default_scope,
            decision: default_decision,
            initialized: true,
            expanded_preview: false,
            hovered: None,
            measured_width: Cell::new(init_width),
        }
    }
}

/// Single-right permission request card with preview rows, scope segmented
/// control, destructive guardrails, and folded decided status bar.
#[derive(IntoElement)]
pub struct PermissionRequest {
    id: ElementId,
    agent: PermissionAgent,
    action: SharedString,
    target: Option<SharedString>,
    tool_icon: Option<PermissionToolIcon>,
    risk: PermissionRisk,
    reason: Option<SharedString>,
    preview: Vec<PermissionPreviewItem>,
    preview_title: SharedString,
    preview_limit: usize,
    scopes: Vec<PermissionScope>,
    scope: Option<PermissionScope>,
    default_scope: PermissionScope,
    duration_mins: u32,
    decision: Option<Option<PermissionDecision>>,
    default_decision: Option<PermissionDecision>,
    now_ms: Option<i64>,
    tz_offset_mins: i32,
    clock_24h: bool,
    width: Option<Pixels>,
    on_scope_change: Option<ScopeChangeHandler>,
    on_decision_change: Option<DecisionChangeHandler>,
    pin: PermissionRequestPin,
}

impl PermissionRequest {
    pub fn new(
        id: impl Into<ElementId>,
        agent: PermissionAgent,
        action: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            agent,
            action: action.into(),
            target: None,
            tool_icon: None,
            risk: PermissionRisk::Risky,
            reason: None,
            preview: Vec::new(),
            preview_title: "What will happen".into(),
            preview_limit: 3,
            scopes: vec![
                PermissionScope::Once,
                PermissionScope::Timed,
                PermissionScope::Always,
            ],
            scope: None,
            default_scope: PermissionScope::Once,
            duration_mins: 60,
            decision: None,
            default_decision: None,
            now_ms: None,
            tz_offset_mins: 0,
            clock_24h: false,
            width: None,
            on_scope_change: None,
            on_decision_change: None,
            pin: PermissionRequestPin::default(),
        }
    }

    pub fn target(mut self, target: impl Into<SharedString>) -> Self {
        let t = target.into();
        self.target = (!t.is_empty()).then_some(t);
        self
    }

    pub fn tool_icon(mut self, icon: PermissionToolIcon) -> Self {
        self.tool_icon = Some(icon);
        self
    }

    pub fn risk(mut self, risk: PermissionRisk) -> Self {
        self.risk = risk;
        self
    }

    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        let r = reason.into();
        self.reason = (!r.is_empty()).then_some(r);
        self
    }

    pub fn preview(mut self, items: impl IntoIterator<Item = PermissionPreviewItem>) -> Self {
        self.preview = items.into_iter().collect();
        self
    }

    pub fn preview_title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.preview_title = t;
        }
        self
    }

    pub fn preview_limit(mut self, limit: usize) -> Self {
        self.preview_limit = limit.max(1);
        self
    }

    pub fn scopes(mut self, scopes: impl IntoIterator<Item = PermissionScope>) -> Self {
        self.scopes = scopes.into_iter().collect();
        self
    }

    /// Controlled selected scope.
    pub fn scope(mut self, scope: PermissionScope) -> Self {
        self.scope = Some(scope);
        self
    }

    /// Uncontrolled initial scope.
    pub fn default_scope(mut self, scope: PermissionScope) -> Self {
        self.default_scope = scope;
        self
    }

    pub fn duration_mins(mut self, mins: u32) -> Self {
        self.duration_mins = mins.max(1);
        self
    }

    /// Controlled decision (`Some(None)` = pending, `Some(Some(d))` = decided).
    pub fn decision(mut self, decision: Option<PermissionDecision>) -> Self {
        self.decision = Some(decision);
        self
    }

    /// Uncontrolled initial decision.
    pub fn default_decision(mut self, decision: PermissionDecision) -> Self {
        self.default_decision = Some(decision);
        self
    }

    /// Deterministic clock in epoch milliseconds for timed remaining/expiry.
    pub fn now_ms(mut self, now_ms: i64) -> Self {
        self.now_ms = Some(now_ms);
        self
    }

    /// Offset from UTC in minutes (e.g. `-480` for PST) used when formatting
    /// wall-clock decision times.
    pub fn tz_offset_mins(mut self, mins: i32) -> Self {
        self.tz_offset_mins = mins;
        self
    }

    /// Whether to format wall-clock times in 24-hour (`14:13`) vs 12-hour (`02:13 PM`) format.
    pub fn clock_24h(mut self, use_24h: bool) -> Self {
        self.clock_24h = use_24h;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_scope_change(
        mut self,
        handler: impl Fn(PermissionScope, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_scope_change = Some(Rc::new(handler));
        self
    }

    pub fn on_decision_change(
        mut self,
        handler: impl Fn(Option<PermissionDecision>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decision_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: PermissionRequestPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for PermissionRequest {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(MAX_WIDTH);
        let def_scope = self.default_scope;
        let def_dec = self.default_decision;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                RequestState::new(def_scope, def_dec, init_w)
            });

        let (inner_scope, inner_decision, expanded_live, hovered, measured_width) =
            state.update(cx, |s, _| {
                if !s.initialized {
                    s.scope = def_scope;
                    s.decision = def_dec;
                    s.initialized = true;
                }
                (
                    s.scope,
                    s.decision,
                    s.expanded_preview,
                    s.hovered,
                    s.measured_width.get(),
                )
            });

        let scope_controlled = self.scope.is_some();
        let decision_controlled = self.decision.is_some();
        let (eff_scopes, always_blocked) = effective_scopes(&self.scopes, self.risk);

        let raw_scope = self.scope.unwrap_or(inner_scope);
        let active_scope = if eff_scopes.contains(&raw_scope) {
            raw_scope
        } else {
            eff_scopes[0]
        };
        let active_decision = self.decision.unwrap_or(inner_decision);
        let expanded_preview = self.pin.expanded_preview.unwrap_or(expanded_live);

        let width_now = self.width.unwrap_or(measured_width);
        let narrow = width_now <= NARROW_BP;
        let now_ms = self.now_ms.unwrap_or_else(current_epoch_ms);
        let duration_label = format_duration_mins(self.duration_mins);
        let duration_ms = i64::from(self.duration_mins) * 60_000;

        let content: AnyElement = if let Some(dec) = active_decision {
            // --- Decided state (.ui-pr__result) ------------------------------
            let expired = dec.allow
                && dec.scope == PermissionScope::Timed
                && dec.until.is_some_and(|u| now_ms >= u);

            let status_icon = if !dec.allow {
                icon_circle_x(look.danger_fg)
            } else if expired {
                icon_circle_clock(look.muted)
            } else {
                icon_circle_check(look.ok_fg)
            };

            let status_head: String = if !dec.allow {
                "Denied".to_owned()
            } else if expired {
                "Access expired".to_owned()
            } else {
                match dec.scope {
                    PermissionScope::Once => "Allowed once".to_owned(),
                    PermissionScope::Timed => format!("Allowed for {duration_label}"),
                    PermissionScope::Always => "Always allowed".to_owned(),
                }
            };

            let head_full = format!("{status_head} · {}", self.action);
            let head_styled = StyledText::new(head_full).with_highlights([
                (
                    0..status_head.len(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::SEMIBOLD),
                        color: Some(look.ink),
                        ..Default::default()
                    },
                ),
                (
                    status_head.len()..(status_head.len() + 3 + self.action.len()),
                    HighlightStyle {
                        color: Some(look.muted),
                        ..Default::default()
                    },
                ),
            ]);

            let note_text = if !dec.allow {
                format!("{} was told and won't do it", self.agent.name)
            } else if expired {
                format!("{} will ask again", self.agent.name)
            } else {
                match dec.scope {
                    PermissionScope::Always => {
                        format!("{} won't ask for this again", self.agent.name)
                    }
                    PermissionScope::Once => format!(
                        "At {} · it won't carry over",
                        format_clock_time(dec.at, self.tz_offset_mins, self.clock_24h)
                    ),
                    PermissionScope::Timed => {
                        let until = dec.until.unwrap_or(dec.at + duration_ms);
                        format!(
                            "{} · until {}",
                            format_remaining_ms(until - now_ms),
                            format_clock_time(until, self.tz_offset_mins, self.clock_24h)
                        )
                    }
                }
            };

            let action_btn_label = if expired {
                "Ask again"
            } else if dec.allow && dec.scope != PermissionScope::Once {
                "Revoke"
            } else {
                "Change"
            };

            let st_ah = state.clone();
            let st_ac = state.clone();
            let act_hov = hovered == Some(Hovered::ResultAction);
            let on_dec_reset = self.on_decision_change.clone();

            let drain_bar =
                (dec.allow && dec.scope == PermissionScope::Timed && !expired).then(|| {
                    let until = dec.until.unwrap_or(dec.at + duration_ms);
                    let total = (until - dec.at).max(1) as f32;
                    let frac = ((until - now_ms) as f32 / total).clamp(0.0, 1.0);
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(3.))
                        .bg(look.chip)
                        .child(div().h_full().w(relative(frac)).bg(look.ok_fg).opacity(0.6))
                });

            div()
                .id(ElementId::from((self.id.clone(), "result-status")))
                .role(Role::Status)
                .relative()
                .overflow_hidden()
                .min_h(px(60.))
                .py(px(10.))
                .pl(px(16.))
                .pr(px(10.))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .items_center()
                .gap(px(12.))
                .child(status_icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .line_height(px(19.))
                                .child(head_styled),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .font_features(tabular_figures())
                                .text_color(look.muted)
                                .child(note_text),
                        ),
                )
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "result-action")))
                        .role(Role::Button)
                        .aria_label(action_btn_label)
                        .test_support()
                        .flex_none()
                        .h(px(32.))
                        .px(px(12.))
                        .rounded_full()
                        .bg(look.chip)
                        .opacity(if act_hov { 0.84 } else { 1.0 })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_ah.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(Hovered::ResultAction)
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !decision_controlled {
                                st_ac.update(cx, |s, cx| {
                                    s.decision = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_dec_reset {
                                cb(None, window, cx);
                            }
                        })
                        .child(action_btn_label),
                )
                .when_some(drain_bar, |d, b| d.child(b))
                .into_any_element()
        } else {
            // --- Pending state (.ui-pr__ask) ---------------------------------
            let avatar_tile = render_agent_avatar(&self.agent, &look);

            // `<b>{agent}</b> wants to <b>{action}</b>`
            let sep = " wants to ";
            let heading_full = format!("{}{sep}{}", self.agent.name, self.action);
            let agent_end = self.agent.name.len();
            let action_start = agent_end + sep.len();
            let heading_styled = StyledText::new(heading_full).with_highlights([
                (
                    0..agent_end,
                    HighlightStyle {
                        font_weight: Some(FontWeight::SEMIBOLD),
                        color: Some(look.ink),
                        ..Default::default()
                    },
                ),
                (
                    agent_end..action_start,
                    HighlightStyle {
                        color: Some(look.text),
                        ..Default::default()
                    },
                ),
                (
                    action_start..(action_start + self.action.len()),
                    HighlightStyle {
                        font_weight: Some(FontWeight::SEMIBOLD),
                        color: Some(look.ink),
                        ..Default::default()
                    },
                ),
            ]);

            let sub_text = self.target.clone().or_else(|| self.agent.model.clone());
            let sub_row = (sub_text.is_some() || self.tool_icon.is_some()).then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .when_some(self.tool_icon, |d, ti| {
                        d.child(render_tool_icon(ti, look.muted))
                    })
                    .when_some(sub_text, |d, txt| {
                        d.child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(txt),
                        )
                    })
            });

            let risk_pill: Option<AnyElement> = match self.risk {
                PermissionRisk::Safe => None,
                PermissionRisk::Risky => Some(
                    div()
                        .flex_none()
                        .h(px(22.))
                        .pl(px(6.))
                        .pr(px(8.))
                        .rounded_full()
                        .bg(look.warn_bg)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.warn_fg)
                        .child(icon_warn_triangle(look.warn_fg))
                        .child("Risky")
                        .into_any_element(),
                ),
                PermissionRisk::Destructive => Some(
                    div()
                        .flex_none()
                        .h(px(22.))
                        .pl(px(6.))
                        .pr(px(8.))
                        .rounded_full()
                        .bg(look.danger_bg)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.danger_fg)
                        .child(icon_octagon_alert(look.danger_fg))
                        .child("Destructive")
                        .into_any_element(),
                ),
            };

            let head = div()
                .pt(px(16.))
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(avatar_tile)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .child(heading_styled),
                        )
                        .when_some(sub_row, |d, el| d.child(el)),
                )
                .when_some(risk_pill, |d, pill| d.child(pill));

            let reason_el = self.reason.clone().map(|reason| {
                div()
                    .mt(px(12.))
                    .mr(px(16.))
                    .ml(if narrow { px(16.) } else { px(60.) })
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(look.line)
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(look.text)
                    .child(reason)
            });

            let has_preview = !self.preview.is_empty();
            let preview_el = has_preview.then(|| {
                let total_items = self.preview.len();
                let visible_count = if expanded_preview {
                    total_items
                } else {
                    total_items.min(self.preview_limit)
                };
                let hidden_count = total_items.saturating_sub(self.preview_limit);

                let mut section = div()
                    .mt(px(14.))
                    .pt(px(12.))
                    .px(px(8.))
                    .pb(px(6.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mx(px(8.))
                            .mb(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child(self.preview_title.clone()),
                            )
                            .child(
                                div()
                                    .min_w(px(18.))
                                    .h(px(18.))
                                    .px(px(5.))
                                    .rounded(px(6.))
                                    .bg(look.chip)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.))
                                    .font_features(tabular_figures())
                                    .text_color(look.text)
                                    .child(total_items.to_string()),
                            ),
                    );

                for item in self.preview.iter().take(visible_count) {
                    section = section.child(
                        div()
                            .min_h(px(32.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(render_preview_icon(item.icon, look.muted))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_size(px(13.5))
                                    .line_height(px(20.))
                                    .text_color(look.ink)
                                    .child(item.label.clone()),
                            )
                            .when_some(item.meta.clone(), |d, meta| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(12.5))
                                        .line_height(px(18.))
                                        .font_features(tabular_figures())
                                        .text_color(look.muted)
                                        .child(meta),
                                )
                            }),
                    );
                }

                if hidden_count > 0 {
                    let st_mh = state.clone();
                    let st_mc = state.clone();
                    let more_hov = hovered == Some(Hovered::More);
                    let more_label = if expanded_preview {
                        "Show less".to_owned()
                    } else {
                        format!("{hidden_count} more")
                    };
                    section = section.child(
                        div()
                            .id(ElementId::from((self.id.clone(), "preview-more")))
                            .role(Role::Button)
                            .aria_label(more_label.clone())
                            .test_support()
                            .ml(px(34.))
                            .mb(px(6.))
                            .self_start()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if more_hov { look.ink } else { look.muted })
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_mh.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::More) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_mc.update(cx, |s, cx| {
                                    s.expanded_preview = !s.expanded_preview;
                                    cx.notify();
                                });
                            })
                            .child(more_label),
                    );
                }

                section
            });

            let body_card = div()
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .when(!has_preview, |d| d.pb(px(16.)))
                .flex()
                .flex_col()
                .child(head)
                .when_some(reason_el, |d, el| d.child(el))
                .when_some(preview_el, |d, el| d.child(el));

            // Scope segmented radio
            let scopes_row = (eff_scopes.len() > 1).then(|| {
                let mut group = div()
                    .id(ElementId::from((self.id.clone(), "scope-group")))
                    .role(Role::RadioGroup)
                    .aria_label("Permission duration")
                    .p(px(3.))
                    .rounded(px(12.))
                    .bg(look.track)
                    .flex()
                    .items_center()
                    .gap(px(2.));

                for sc in &eff_scopes {
                    let sc = *sc;
                    let is_sel = sc == active_scope;
                    let is_hov = hovered == Some(Hovered::Scope(sc));
                    let sc_label: String = match sc {
                        PermissionScope::Once => "Just once".to_owned(),
                        PermissionScope::Timed => duration_label.clone(),
                        PermissionScope::Always => "Always".to_owned(),
                    };
                    let st_sh = state.clone();
                    let st_sc = state.clone();
                    let on_sc = self.on_scope_change.clone();

                    group = group.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("scope-{sc:?}"))))
                            .role(Role::RadioButton)
                            .aria_label(sc_label.clone())
                            .test_support()
                            .flex_1()
                            .h(px(30.))
                            .rounded(px(9.))
                            .when(is_sel, |d| {
                                d.bg(look.card).shadow(look.scope_shadow.clone())
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_sel || is_hov {
                                look.ink
                            } else {
                                look.text
                            })
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_sh.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::Scope(sc)) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if !scope_controlled {
                                    st_sc.update(cx, |s, cx| {
                                        s.scope = sc;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_sc {
                                    cb(sc, window, cx);
                                }
                            })
                            .child(sc_label),
                    );
                }

                group
            });

            let destructive_hint = always_blocked.then(|| {
                div()
                    .mt(px(-6.))
                    .mx(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("Destructive actions can't be allowed for always")
            });

            // Deny & Allow buttons
            let st_dh = state.clone();
            let st_dc = state.clone();
            let deny_hov = hovered == Some(Hovered::Deny);
            let on_dec_deny = self.on_decision_change.clone();

            let deny_btn = div()
                .id(ElementId::from((self.id.clone(), "deny")))
                .role(Role::Button)
                .aria_label("Deny")
                .test_support()
                .w(relative(1.0 / 2.4))
                .h(px(40.))
                .px(px(12.))
                .rounded(px(12.))
                .bg(if deny_hov { look.chip } else { look.card })
                .shadow(look.btn_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |h, _, cx| {
                    st_dh.update(cx, |s, cx| {
                        s.hovered = if *h { Some(Hovered::Deny) } else { None };
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let dec = PermissionDecision::denied(active_scope, now_ms);
                    if !decision_controlled {
                        st_dc.update(cx, |s, cx| {
                            s.decision = Some(dec);
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_dec_deny {
                        cb(Some(dec), window, cx);
                    }
                })
                .child("Deny")
                .when(!narrow, |d| {
                    d.child(
                        div()
                            .min_w(px(20.))
                            .h(px(20.))
                            .px(px(5.))
                            .rounded(px(6.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(look.muted)
                            .child("Esc"),
                    )
                });

            let allow_label: String = match active_scope {
                PermissionScope::Once => "Allow once".to_owned(),
                PermissionScope::Timed => format!("Allow for {duration_label}"),
                PermissionScope::Always => "Always allow".to_owned(),
            };
            let is_destructive = self.risk == PermissionRisk::Destructive;
            let allow_bg = if is_destructive {
                look.destructive_primary
            } else {
                look.primary
            };
            let allow_fg = if is_destructive {
                look.on_destructive
            } else {
                look.on_primary
            };
            let allow_kbd_bg = if is_destructive {
                gpui_kit::Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.18,
                }
                .into()
            } else {
                look.kbd_on_primary
            };

            let st_ah = state.clone();
            let st_ac = state.clone();
            let allow_hov = hovered == Some(Hovered::Allow);
            let on_dec_allow = self.on_decision_change.clone();

            let allow_btn = div()
                .id(ElementId::from((self.id.clone(), "allow")))
                .role(Role::Button)
                .aria_label(allow_label.clone())
                .test_support()
                .flex_1()
                .h(px(40.))
                .px(px(12.))
                .rounded(px(12.))
                .bg(allow_bg)
                .opacity(if allow_hov { 0.88 } else { 1.0 })
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(allow_fg)
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |h, _, cx| {
                    st_ah.update(cx, |s, cx| {
                        s.hovered = if *h { Some(Hovered::Allow) } else { None };
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let until =
                        (active_scope == PermissionScope::Timed).then_some(now_ms + duration_ms);
                    let dec = PermissionDecision::allowed(active_scope, now_ms, until);
                    if !decision_controlled {
                        st_ac.update(cx, |s, cx| {
                            s.decision = Some(dec);
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_dec_allow {
                        cb(Some(dec), window, cx);
                    }
                })
                .child(allow_label)
                .when(!narrow, |d| {
                    d.child(
                        div()
                            .min_w(px(20.))
                            .h(px(20.))
                            .px(px(5.))
                            .rounded(px(6.))
                            .bg(allow_kbd_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(allow_fg)
                            .child("\u{21b5}"),
                    )
                });

            let answer = div()
                .pt(px(12.))
                .px(px(8.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .when_some(scopes_row, |d, el| d.child(el))
                .when_some(destructive_hint, |d, el| d.child(el))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(deny_btn)
                        .child(allow_btn),
                );

            div()
                .flex()
                .flex_col()
                .child(body_card)
                .child(answer)
                .into_any_element()
        };

        let st_measure = state.clone();
        let st_key = state;
        let on_dec_key = self.on_decision_change;
        let is_pending = active_decision.is_none();

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(format!("{} wants to {}", self.agent.name, self.action))
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .when(is_pending, |d| {
                d.on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let dec = match ev.keystroke.key.as_str() {
                        "escape" => Some(PermissionDecision::denied(active_scope, now_ms)),
                        "enter" => {
                            let until = (active_scope == PermissionScope::Timed)
                                .then_some(now_ms + duration_ms);
                            Some(PermissionDecision::allowed(active_scope, now_ms, until))
                        }
                        _ => None,
                    };
                    if let Some(dec) = dec {
                        cx.stop_propagation();
                        if !decision_controlled {
                            st_key.update(cx, |s, cx| {
                                s.decision = Some(dec);
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_dec_key {
                            cb(Some(dec), window, cx);
                        }
                    }
                })
            })
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(content)
    }
}

// --- Avatar & Vector Icons ---------------------------------------------------

fn render_agent_avatar(agent: &PermissionAgent, look: &Look) -> AnyElement {
    let inner: AnyElement = match agent.resolved_avatar() {
        PermissionAgentAvatar::Claude => icon_claude_lg(),
        PermissionAgentAvatar::OpenAi => icon_openai_lg(look.ink),
        PermissionAgentAvatar::Gemini => icon_gemini_lg(),
        PermissionAgentAvatar::Initials => div()
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(look.ink)
            .child(agent_initials(&agent.name))
            .into_any_element(),
    };

    div()
        .flex_none()
        .w(px(32.))
        .h(px(32.))
        .rounded(px(10.))
        .bg(look.card)
        .shadow(look.avatar_shadow.clone())
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn paint_ring(b: Bounds<Pixels>, cx: f32, cy: f32, r: f32, sw: Pixels, col: Hsla, w: &mut Window) {
    let mut pb = PathBuilder::stroke(sw);
    let steps = 28;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * 2.0 * PI;
        let pt = p16(b, cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    if let Ok(p) = pb.build() {
        w.paint_path(p, col);
    }
}

fn icon_claude_lg() -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let w = b.size.width;
                    let cx = b.origin.x + w * 0.5;
                    let cy = b.origin.y + b.size.height * 0.5;
                    let r_out = w * 0.46;
                    let r_in = w * 0.14;
                    let mut pb = PathBuilder::stroke(w * 0.09);
                    for i in 0..12 {
                        let a = (i as f32) * (PI / 6.0) - 0.15;
                        let len = if i % 2 == 0 { r_out } else { r_out * 0.88 };
                        pb.move_to(point(cx + r_in * a.cos(), cy + r_in * a.sin()));
                        pb.line_to(point(cx + len * a.cos(), cy + len * a.sin()));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, hex(0xd97757));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_openai_lg(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let w = b.size.width;
                    let cx = b.origin.x + w * 0.5;
                    let cy = b.origin.y + b.size.height * 0.5;
                    let r_hex = w * 0.15;
                    let r_petal = w * 0.27;
                    let r_offset = w * 0.21;
                    let mut pb = PathBuilder::stroke(w * 0.075);
                    for i in 0..6 {
                        let a = (i as f32) * (PI / 3.0) - PI / 6.0;
                        let a_next = ((i + 1) as f32) * (PI / 3.0) - PI / 6.0;
                        pb.move_to(point(cx + r_hex * a.cos(), cy + r_hex * a.sin()));
                        pb.line_to(point(cx + r_hex * a_next.cos(), cy + r_hex * a_next.sin()));
                        let mid = (a + a_next) * 0.5;
                        let lx = cx + r_offset * mid.cos();
                        let ly = cy + r_offset * mid.sin();
                        let steps = 10;
                        let s0 = mid - 0.72 * PI;
                        let s1 = mid + 0.52 * PI;
                        for s in 0..=steps {
                            let t = s0 + (s1 - s0) * (s as f32 / steps as f32);
                            let pt = point(lx + r_petal * t.cos(), ly + r_petal * t.sin());
                            if s == 0 {
                                pb.move_to(pt);
                            } else {
                                pb.line_to(pt);
                            }
                        }
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_gemini_lg() -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(p16(b, 8.0, 1.5));
                    pb.cubic_bezier_to(p16(b, 14.5, 8.0), p16(b, 8.8, 5.8), p16(b, 10.2, 7.2));
                    pb.cubic_bezier_to(p16(b, 8.0, 14.5), p16(b, 10.2, 8.8), p16(b, 8.8, 10.2));
                    pb.cubic_bezier_to(p16(b, 1.5, 8.0), p16(b, 7.2, 10.2), p16(b, 5.8, 8.8));
                    pb.cubic_bezier_to(p16(b, 8.0, 1.5), p16(b, 5.8, 7.2), p16(b, 7.2, 5.8));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, hex(0x4285f4));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn render_tool_icon(icon: PermissionToolIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    match icon {
                        PermissionToolIcon::GitHub => {
                            paint_ring(b, 8.0, 8.0, 5.8, sw, color, window);
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 6.0, 12.8));
                            pb.line_to(p16(b, 6.0, 10.4));
                            pb.line_to(p16(b, 10.0, 10.4));
                            pb.line_to(p16(b, 10.0, 12.8));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionToolIcon::Stripe => {
                            let mut pb = PathBuilder::stroke(sw * 1.1);
                            pb.move_to(p16(b, 11.2, 5.0));
                            pb.cubic_bezier_to(
                                p16(b, 5.0, 6.4),
                                p16(b, 9.0, 3.6),
                                p16(b, 5.0, 4.4),
                            );
                            pb.cubic_bezier_to(
                                p16(b, 11.2, 10.2),
                                p16(b, 5.0, 8.4),
                                p16(b, 11.2, 8.2),
                            );
                            pb.cubic_bezier_to(
                                p16(b, 4.8, 11.4),
                                p16(b, 11.2, 12.4),
                                p16(b, 7.2, 12.6),
                            );
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionToolIcon::Mail => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 2.2, 4.2));
                            pb.line_to(p16(b, 13.8, 4.2));
                            pb.line_to(p16(b, 13.8, 11.8));
                            pb.line_to(p16(b, 2.2, 11.8));
                            pb.close();
                            pb.move_to(p16(b, 2.6, 4.8));
                            pb.line_to(p16(b, 8.0, 8.6));
                            pb.line_to(p16(b, 13.4, 4.8));
                            if let Ok(p) = pb.build() {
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

fn render_preview_icon(icon: PermissionPreviewIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.35 / 16.0);
                    match icon {
                        PermissionPreviewIcon::Dot => {
                            paint_circle(b.center(), b.size.width * (2.0 / 16.0), color, window);
                        }
                        PermissionPreviewIcon::File => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 4.0, 2.5));
                            pb.line_to(p16(b, 9.5, 2.5));
                            pb.line_to(p16(b, 12.5, 5.5));
                            pb.line_to(p16(b, 12.5, 13.5));
                            pb.line_to(p16(b, 4.0, 13.5));
                            pb.close();
                            pb.move_to(p16(b, 9.5, 2.5));
                            pb.line_to(p16(b, 9.5, 5.5));
                            pb.line_to(p16(b, 12.5, 5.5));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionPreviewIcon::Branch => {
                            paint_ring(b, 5.0, 4.2, 1.5, sw, color, window);
                            paint_ring(b, 5.0, 11.8, 1.5, sw, color, window);
                            paint_ring(b, 11.2, 6.2, 1.5, sw, color, window);
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 5.0, 5.7));
                            pb.line_to(p16(b, 5.0, 10.3));
                            pb.move_to(p16(b, 11.2, 7.7));
                            pb.cubic_bezier_to(
                                p16(b, 5.0, 10.3),
                                p16(b, 11.2, 10.0),
                                p16(b, 7.6, 10.3),
                            );
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionPreviewIcon::Mail => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 2.5, 4.2));
                            pb.line_to(p16(b, 13.5, 4.2));
                            pb.line_to(p16(b, 13.5, 11.8));
                            pb.line_to(p16(b, 2.5, 11.8));
                            pb.close();
                            pb.move_to(p16(b, 2.8, 4.6));
                            pb.line_to(p16(b, 8.0, 8.6));
                            pb.line_to(p16(b, 13.2, 4.6));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionPreviewIcon::User => {
                            paint_ring(b, 8.0, 5.5, 2.4, sw, color, window);
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 3.4, 13.2));
                            pb.cubic_bezier_to(
                                p16(b, 12.6, 13.2),
                                p16(b, 4.2, 9.6),
                                p16(b, 11.8, 9.6),
                            );
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        PermissionPreviewIcon::Dollar => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(p16(b, 8.0, 2.5));
                            pb.line_to(p16(b, 8.0, 13.5));
                            pb.move_to(p16(b, 10.8, 5.2));
                            pb.cubic_bezier_to(
                                p16(b, 5.4, 6.2),
                                p16(b, 9.6, 3.8),
                                p16(b, 5.4, 4.0),
                            );
                            pb.cubic_bezier_to(
                                p16(b, 10.8, 9.8),
                                p16(b, 5.4, 8.2),
                                p16(b, 10.8, 7.8),
                            );
                            pb.cubic_bezier_to(
                                p16(b, 5.2, 10.8),
                                p16(b, 10.8, 12.0),
                                p16(b, 6.4, 12.2),
                            );
                            if let Ok(p) = pb.build() {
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

fn icon_warn_triangle(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.45 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 8.0, 2.6));
                    pb.line_to(p16(b, 13.8, 13.0));
                    pb.line_to(p16(b, 2.2, 13.0));
                    pb.close();
                    pb.move_to(p16(b, 8.0, 6.2));
                    pb.line_to(p16(b, 8.0, 9.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(
                        p16(b, 8.0, 11.2),
                        b.size.width * (0.75 / 16.0),
                        color,
                        window,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_octagon_alert(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.45 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 5.4, 2.4));
                    pb.line_to(p16(b, 10.6, 2.4));
                    pb.line_to(p16(b, 13.6, 5.4));
                    pb.line_to(p16(b, 13.6, 10.6));
                    pb.line_to(p16(b, 10.6, 13.6));
                    pb.line_to(p16(b, 5.4, 13.6));
                    pb.line_to(p16(b, 2.4, 10.6));
                    pb.line_to(p16(b, 2.4, 5.4));
                    pb.close();
                    pb.move_to(p16(b, 8.0, 5.4));
                    pb.line_to(p16(b, 8.0, 8.8));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(
                        p16(b, 8.0, 10.9),
                        b.size.width * (0.8 / 16.0),
                        color,
                        window,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_circle_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.45 / 16.0);
                    paint_ring(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 5.3, 8.2));
                    pb.line_to(p16(b, 7.2, 10.2));
                    pb.line_to(p16(b, 10.9, 6.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_circle_x(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.45 / 16.0);
                    paint_ring(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 5.8, 5.8));
                    pb.line_to(p16(b, 10.2, 10.2));
                    pb.move_to(p16(b, 10.2, 5.8));
                    pb.line_to(p16(b, 5.8, 10.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_circle_clock(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.45 / 16.0);
                    paint_ring(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 8.0, 5.0));
                    pb.line_to(p16(b, 8.0, 8.2));
                    pb.line_to(p16(b, 10.1, 9.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
