//! riff-uiux `InspectComposer`: a chat composer tray tilted in 3D perspective
//! (mirrored left by default) with an optional faded card above it and an
//! animated design-tool selection walking through `Message`, `Toolbar`, and
//! `Footer` (which moves onto the faded above card when present), complete with
//! diagonal hatched padding, corner handles, spacing badges, vertical red
//! dashed guide, hand cursor, `W Fill` size pill, and dual-axis fade mask.

mod style;
#[cfg(test)]
mod tests;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, TestSupportExt as _, Window, div, img, px,
};

use crate::theme::RiffTheme;
use style::{
    DEFAULT_DELAY_MS, DEFAULT_HOLD_MS, Look, OUTER_H, OUTER_W, RenderComposerParams,
    render_composer_image,
};

pub const DEFAULT_MESSAGE: &str = "Ask the agents to ship the new pricing page";
pub const DEFAULT_ABOVE: &str = "Summarize the pricing research for the team";
pub const DEFAULT_MODE: &str = "Auto";

/// One of the 3 inspectable rows walked by [`InspectComposer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InspectComposerRow {
    #[default]
    Message = 0,
    Toolbar = 1,
    Footer = 2,
}

impl InspectComposerRow {
    pub const ALL: [Self; 3] = [Self::Message, Self::Toolbar, Self::Footer];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Message,
            1 => Self::Toolbar,
            _ => Self::Footer,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "message" | "Message" => Some(Self::Message),
            "toolbar" | "Toolbar" => Some(Self::Toolbar),
            "footer" | "Footer" => Some(Self::Footer),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Message => "Message",
            Self::Toolbar => "Toolbar",
            Self::Footer => "Footer",
        }
    }
}

/// Deterministic pin overrides for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InspectComposerPin {
    pub row: Option<InspectComposerRow>,
    pub freeze: Option<Duration>,
}

/// Evaluates the active row at elapsed milliseconds `elapsed_ms`.
pub(crate) fn row_at_elapsed(elapsed_ms: u64, delay_ms: u64, hold_ms: u64) -> InspectComposerRow {
    if elapsed_ms < delay_ms {
        return InspectComposerRow::Message;
    }
    let step = ((elapsed_ms - delay_ms) / hold_ms.max(1)) as usize;
    InspectComposerRow::from_index(step)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    row: InspectComposerRow,
    mirror: bool,
    flat: bool,
    dark: bool,
    sf_hundredths: u32,
    content_hash: u64,
}

fn content_hash(message: &str, above: Option<&str>, mode: &str) -> u64 {
    let mut h = DefaultHasher::new();
    message.hash(&mut h);
    above.hash(&mut h);
    mode.hash(&mut h);
    h.finish()
}

struct InspectComposerState {
    row: InspectComposerRow,
    playing_cfg: (bool, u64, u64),
    cache: Option<(FrameKey, Arc<RenderImage>)>,
    _cycle_task: Option<Task<()>>,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_ROW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 3D design-tool inspection showcase of a chat composer card.
#[derive(IntoElement)]
pub struct InspectComposer {
    id: ElementId,
    message: SharedString,
    above: Option<SharedString>,
    mode: SharedString,
    playing: bool,
    hold: u64,
    delay: u64,
    mirror: bool,
    flat: bool,
    aria_label: SharedString,
    pin: Option<InspectComposerPin>,
}

impl InspectComposer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            message: DEFAULT_MESSAGE.into(),
            above: Some(DEFAULT_ABOVE.into()),
            mode: DEFAULT_MODE.into(),
            playing: true,
            hold: DEFAULT_HOLD_MS,
            delay: DEFAULT_DELAY_MS,
            mirror: true,
            flat: false,
            aria_label: "Inspect composer".into(),
            pin: None,
        }
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = message.into();
        self
    }

    pub fn above(mut self, above: Option<SharedString>) -> Self {
        self.above = above;
        self
    }

    pub fn mode(mut self, mode: impl Into<SharedString>) -> Self {
        self.mode = mode.into();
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
    pub fn pin(mut self, pin: InspectComposerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for InspectComposer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);
        let pinned_row = self.pin.and_then(|p| p.row);
        let should_cycle =
            self.playing && !reduce_motion && frozen.is_none() && pinned_row.is_none();
        let hold_ms = self.hold;
        let delay_ms = self.delay;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                InspectComposerState {
                    row: InspectComposerRow::Message,
                    playing_cfg: (false, 0, 0),
                    cache: None,
                    _cycle_task: None,
                }
            });

        let live_row = state.update(cx, |s, cx| {
            let desired_cfg = (should_cycle, delay_ms, hold_ms);
            if s.playing_cfg != desired_cfg {
                s.playing_cfg = desired_cfg;
                if should_cycle {
                    s.row = InspectComposerRow::Message;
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
                                .update(cx, |this: &mut InspectComposerState, cx| {
                                    this.row = InspectComposerRow::from_index(this.row.index() + 1);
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
                    s.row = InspectComposerRow::Message;
                }
            }
            s.row
        });

        let active_row = if let Some(r) = pinned_row {
            r
        } else if let Some(dur) = frozen {
            if self.playing {
                row_at_elapsed(dur.as_millis() as u64, delay_ms, hold_ms)
            } else {
                InspectComposerRow::Message
            }
        } else if should_cycle {
            live_row
        } else {
            InspectComposerRow::Message
        };

        #[cfg(test)]
        LAST_ROW.set(active_row.index());

        let sf = 2.0_f32;
        let above_ref = self.above.as_deref();
        let frame_key = FrameKey {
            row: active_row,
            mirror: self.mirror,
            flat: self.flat,
            dark: look.dark,
            sf_hundredths: (sf * 100.0).round() as u32,
            content_hash: content_hash(self.message.as_ref(), above_ref, self.mode.as_ref()),
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.cache
                && k == frame_key
            {
                return Some(im.clone());
            }
            let built = render_composer_image(&RenderComposerParams {
                message: self.message.as_ref(),
                above: above_ref,
                mode: self.mode.as_ref(),
                row: active_row,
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
            .relative()
            .flex_none()
            .w(px(OUTER_W))
            .h(px(OUTER_H))
            .overflow_hidden();

        if let Some(im) = frame_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        root.role(Role::Image)
            .aria_label(self.aria_label)
            .test_support()
            .into_any_element()
    }
}
