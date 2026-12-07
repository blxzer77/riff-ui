//! riff-uiux `InspectAgentCard`: an agent card presented like an active
//! design-tool selection tilted back in 3D perspective (`perspective(1100px)
//! rotateX(30deg) rotateY(±14deg) rotateZ(±7deg)`), with an optional faded card
//! above it, a Figma-style blue selection frame, 10px diagonal hatched padding
//! band, 4 corner square handles, tag pill, `10` and `0` spacing badges,
//! vertical red dashed guide, pointer hand cursor, `W Fill 236px` size pill,
//! and right/bottom fade mask.

mod style;
#[cfg(test)]
mod tests;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TestSupportExt as _, Window, div, img, px,
};

use crate::theme::RiffTheme;
pub use style::InspectBrand;
use style::{
    DEFAULT_DELAY_MS, DEFAULT_HOLD_MS, Look, OUTER_H, OUTER_W, RenderInspectParams,
    SPINNER_PERIOD_MS, render_inspect_image,
};

/// Status pill shown in an [`InspectAgent`]'s header row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InspectAgentStatus {
    #[default]
    Running,
    Done,
}

impl InspectAgentStatus {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            _ => None,
        }
    }
}

/// One of the 3 inspectable rows walked by [`InspectAgentCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InspectRow {
    #[default]
    Header = 0,
    Task = 1,
    Meta = 2,
}

impl InspectRow {
    pub const ALL: [Self; 3] = [Self::Header, Self::Task, Self::Meta];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Header,
            1 => Self::Task,
            _ => Self::Meta,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Header => "Header",
            Self::Task => "Task",
            Self::Meta => "Meta",
        }
    }
}

/// Agent data displayed on either the main card or the faded `above` card.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InspectAgent {
    pub name: SharedString,
    pub model: SharedString,
    pub avatar: InspectBrand,
    pub tools: Vec<InspectBrand>,
    pub task: SharedString,
    pub status: InspectAgentStatus,
    pub cost: SharedString,
    pub time: SharedString,
}

impl InspectAgent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<SharedString>,
        model: impl Into<SharedString>,
        avatar: InspectBrand,
        tools: impl IntoIterator<Item = InspectBrand>,
        task: impl Into<SharedString>,
        status: InspectAgentStatus,
        cost: impl Into<SharedString>,
        time: impl Into<SharedString>,
    ) -> Self {
        Self {
            name: name.into(),
            model: model.into(),
            avatar,
            tools: tools.into_iter().collect(),
            task: task.into(),
            status,
            cost: cost.into(),
            time: time.into(),
        }
    }
}

/// Default main card agent matching `inspect-agent-card.tsx` (`Coder`).
pub fn default_agent() -> InspectAgent {
    InspectAgent::new(
        "Coder",
        "GPT-6 Sol",
        InspectBrand::OpenAi,
        [InspectBrand::GitHub, InspectBrand::Stripe],
        "Build the page and wire up checkout",
        InspectAgentStatus::Running,
        "$0.42",
        "48s",
    )
}

/// Default faded top card agent matching `inspect-agent-card.tsx` (`Researcher`).
pub fn default_above() -> InspectAgent {
    InspectAgent::new(
        "Researcher",
        "Sonnet 5.5",
        InspectBrand::Claude,
        [InspectBrand::Notion, InspectBrand::Slack],
        "Compare the pricing of five competitors",
        InspectAgentStatus::Done,
        "$0.18",
        "55s",
    )
}

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InspectAgentCardPin {
    pub freeze: Option<Duration>,
    pub row_index: Option<usize>,
}

/// Evaluates the active row index at elapsed milliseconds `elapsed_ms`.
pub(crate) fn row_at_elapsed(elapsed_ms: u64, delay_ms: u64, hold_ms: u64) -> InspectRow {
    if elapsed_ms < delay_ms {
        return InspectRow::Header;
    }
    let step = ((elapsed_ms - delay_ms) / hold_ms.max(1)) as usize;
    InspectRow::from_index(step)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    row: InspectRow,
    spin_bucket: u16,
    mirror: bool,
    flat: bool,
    dark: bool,
    sf_hundredths: u32,
    content_hash: u64,
}

fn content_hash(agent: &InspectAgent, above: Option<&InspectAgent>) -> u64 {
    let mut h = DefaultHasher::new();
    agent.hash(&mut h);
    above.hash(&mut h);
    h.finish()
}

struct InspectCardState {
    row: InspectRow,
    started: Instant,
    playing_cfg: (bool, u64, u64),
    cache: Option<(FrameKey, Arc<RenderImage>)>,
    _cycle_task: Option<Task<()>>,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_ROW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 3D design-tool inspection showcase of an agent card.
#[derive(IntoElement)]
pub struct InspectAgentCard {
    id: ElementId,
    agent: InspectAgent,
    above: Option<InspectAgent>,
    playing: bool,
    hold: u64,
    delay: u64,
    mirror: bool,
    flat: bool,
    aria_label: SharedString,
    pin: Option<InspectAgentCardPin>,
}

impl InspectAgentCard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            agent: default_agent(),
            above: Some(default_above()),
            playing: true,
            hold: DEFAULT_HOLD_MS,
            delay: DEFAULT_DELAY_MS,
            mirror: false,
            flat: false,
            aria_label: "Inspect agent card".into(),
            pin: None,
        }
    }

    pub fn agent(mut self, agent: InspectAgent) -> Self {
        self.agent = agent;
        self
    }

    pub fn above(mut self, above: Option<InspectAgent>) -> Self {
        self.above = above;
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    pub fn hold(mut self, hold_ms: u64) -> Self {
        self.hold = hold_ms.max(100);
        self
    }

    pub fn delay(mut self, delay_ms: u64) -> Self {
        self.delay = delay_ms;
        self
    }

    pub fn mirror(mut self, mirror: bool) -> Self {
        self.mirror = mirror;
        self
    }

    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: InspectAgentCardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for InspectAgentCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);
        let pinned_row = self
            .pin
            .and_then(|p| p.row_index)
            .map(InspectRow::from_index);
        let should_cycle =
            self.playing && !reduce_motion && frozen.is_none() && pinned_row.is_none();
        let hold_ms = self.hold;
        let delay_ms = self.delay;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                InspectCardState {
                    row: InspectRow::Header,
                    started: Instant::now(),
                    playing_cfg: (false, 0, 0),
                    cache: None,
                    _cycle_task: None,
                }
            });

        let (live_row, started) = state.update(cx, |s, cx| {
            let desired_cfg = (should_cycle, delay_ms, hold_ms);
            if s.playing_cfg != desired_cfg {
                s.playing_cfg = desired_cfg;
                if should_cycle {
                    s.row = InspectRow::Header;
                    s._cycle_task = Some(cx.spawn(async move |weak, cx| {
                        if delay_ms > 0 {
                            cx.background_executor()
                                .timer(Duration::from_millis(delay_ms))
                                .await;
                        }
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(hold_ms))
                                .await;
                            let cont = weak
                                .update(cx, |this: &mut InspectCardState, cx| {
                                    this.row = InspectRow::from_index(this.row.index() + 1);
                                    cx.notify();
                                    true
                                })
                                .unwrap_or(false);
                            if !cont {
                                break;
                            }
                        }
                    }));
                } else {
                    s._cycle_task = None;
                    s.row = InspectRow::Header;
                }
            }
            (s.row, s.started)
        });

        let active_row = if let Some(r) = pinned_row {
            r
        } else if let Some(dur) = frozen {
            if self.playing {
                row_at_elapsed(dur.as_millis() as u64, delay_ms, hold_ms)
            } else {
                InspectRow::Header
            }
        } else if should_cycle {
            live_row
        } else {
            InspectRow::Header
        };

        #[cfg(test)]
        LAST_ROW.set(active_row.index());

        let has_spinner = self.agent.status == InspectAgentStatus::Running
            || self
                .above
                .as_ref()
                .is_some_and(|a| a.status == InspectAgentStatus::Running);
        let spin_live = has_spinner && self.playing && !reduce_motion && frozen.is_none();

        let spin_deg = if let Some(dur) = frozen {
            ((dur.as_secs_f32() * 1000.0 / SPINNER_PERIOD_MS) * 360.0) % 360.0
        } else if spin_live {
            ((started.elapsed().as_secs_f32() * 1000.0 / SPINNER_PERIOD_MS) * 360.0) % 360.0
        } else {
            0.0
        };

        if spin_live {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let sf = 2.0_f32;
        let spin_bucket = if spin_live {
            ((spin_deg / 15.0).round() as u16) % 24
        } else {
            (spin_deg.round() as u16) % 360
        };
        let frame_key = FrameKey {
            row: active_row,
            spin_bucket,
            mirror: self.mirror,
            flat: self.flat,
            dark: look.dark,
            sf_hundredths: (sf * 100.0).round() as u32,
            content_hash: content_hash(&self.agent, self.above.as_ref()),
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.cache
                && k == frame_key
            {
                return Some(im.clone());
            }
            let built = render_inspect_image(&RenderInspectParams {
                agent: &self.agent,
                above: self.above.as_ref(),
                row: active_row,
                spin_deg: if spin_live {
                    f32::from(spin_bucket) * 15.0
                } else {
                    spin_deg
                },
                mirror: self.mirror,
                flat: self.flat,
                look: &look,
                sf,
            })?;
            s.cache = Some((frame_key, built.clone()));
            Some(built)
        });

        let mut root = div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.aria_label)
            .relative()
            .flex_none()
            .w(px(OUTER_W))
            .h(px(OUTER_H))
            .overflow_hidden()
            .test_support();

        if let Some(im) = frame_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        root.into_any_element()
    }
}
