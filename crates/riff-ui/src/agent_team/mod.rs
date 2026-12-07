//! riff-uiux `AgentTeam`: 3:2 card illustration of a prompt pill with glowing
//! halo connected by three dashed curves to three agent avatar nodes and role
//! pills with overlapping brand tool badges.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, FontWeight, ImageSource, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, img, prelude::FluentBuilder as _, px,
};

use crate::paint::paint_circle;
use crate::theme::RiffTheme;
use style::{
    AGENT_TOP, AGENT_XS, DEFAULT_PROMPT, Look, NODE_PAD, NODE_SIZE, VIEW_H, VIEW_W, halo_image,
    lines_image, paint_send_arrow, paint_tool_icon, sample_choreography,
};
pub use style::{AgentTeamPhase, AgentTool};

/// One agent member in [`AgentTeam`].
#[derive(Clone)]
pub struct AgentTeamMember {
    pub role: SharedString,
    pub avatar: Option<ImageSource>,
    pub tools: Vec<AgentTool>,
}

impl AgentTeamMember {
    pub fn new(role: impl Into<SharedString>) -> Self {
        Self {
            role: role.into(),
            avatar: None,
            tools: Vec::new(),
        }
    }

    pub fn avatar(mut self, avatar: impl Into<ImageSource>) -> Self {
        self.avatar = Some(avatar.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = AgentTool>) -> Self {
        self.tools = tools.into_iter().take(2).collect();
        self
    }

    fn initial(&self) -> String {
        self.role
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "A".to_owned())
    }
}

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct AgentTeamPin {
    /// Freeze the live choreography at this elapsed timestamp.
    pub freeze: Option<Duration>,
    /// Show the settled finished `"team"` state immediately (as with
    /// `prefers-reduced-motion`).
    pub settled: Option<bool>,
}

struct AgentTeamState {
    started: Instant,
    root_width: Cell<Pixels>,
}

/// Animated AI agent team builder illustration: prompt bar with gradient halo,
/// dashed connectors, three agent avatars with online dots, and role+tool pills.
#[derive(IntoElement)]
pub struct AgentTeam {
    id: ElementId,
    prompt: SharedString,
    members: [AgentTeamMember; 3],
    label: Option<SharedString>,
    width: Option<Pixels>,
    pin: Option<AgentTeamPin>,
}

impl AgentTeam {
    pub fn new(id: impl Into<ElementId>, members: [AgentTeamMember; 3]) -> Self {
        Self {
            id: id.into(),
            prompt: DEFAULT_PROMPT.into(),
            members,
            label: None,
            width: None,
            pin: None,
        }
    }

    pub fn prompt(mut self, prompt: impl Into<SharedString>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentTeamPin) -> Self {
        self.pin = Some(pin);
        self
    }

    fn resolved_label(&self) -> SharedString {
        if let Some(label) = &self.label {
            return label.clone();
        }
        format!(
            "Prompt \"{}\" fans out into three agents: {}, {}, and {}",
            self.prompt, self.members[0].role, self.members[1].role, self.members[2].role,
        )
        .into()
    }
}

fn render_member_column(
    member: &AgentTeamMember,
    cx_u: f32,
    u: f32,
    opacity: f32,
    y_offset_u: f32,
    dot_scale: f32,
    look: &Look,
) -> AnyElement {
    let col_w = 190.0 * u;
    let left_px = cx_u * u - col_w * 0.5;
    let top_px = (AGENT_TOP + y_offset_u) * u;

    // Avatar node: 84u × 84u circle with 5u padding and green online dot
    let node_px = NODE_SIZE * u;
    let pad_px = NODE_PAD * u;
    let avatar_inner: AnyElement = if let Some(src) = &member.avatar {
        img(src.clone())
            .size_full()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else {
        div()
            .size_full()
            .rounded_full()
            .bg(look.fallback_bg)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(24.0 * u))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.fallback_ink)
            .child(member.initial())
            .into_any_element()
    };

    let dot = (dot_scale > 0.01).then(|| {
        let halo_r = 14.0 * dot_scale * u;
        let ring_r = 12.0 * dot_scale * u;
        let core_r = 5.0 * dot_scale * u;
        let center_x = 71.0 * u;
        let center_y = 69.0 * u;
        let dot_halo = look.dot_halo;
        let dot_border = look.dot_border;
        let dot_fill = look.dot_fill;

        div()
            .absolute()
            .left(px(center_x - halo_r))
            .top(px(center_y - halo_r))
            .size(px(halo_r * 2.0))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                        let c = bounds.center();
                        paint_circle(c, px(halo_r), dot_halo, window);
                        paint_circle(c, px(ring_r), dot_border, window);
                        paint_circle(c, px(core_r), dot_fill, window);
                    },
                )
                .size_full(),
            )
    });

    let avatar_node = div()
        .relative()
        .flex_none()
        .size(px(node_px))
        .p(px(pad_px))
        .rounded_full()
        .bg(look.surface)
        .shadow(look.node_shadows(u))
        .child(
            div()
                .size_full()
                .rounded_full()
                .overflow_hidden()
                .bg(look.fallback_bg)
                .child(avatar_inner),
        )
        .when_some(dot, |d, el| d.child(el));

    // Role pill: h=42u, max-w=184u, padding 0 15u 0 7u (or pl=15u if no tools), gap 10u
    let shown_tools: Vec<AgentTool> = member.tools.iter().copied().take(2).collect();
    let has_tools = !shown_tools.is_empty();
    let pad_left = if has_tools { 7.0 * u } else { 15.0 * u };

    let tools_row = has_tools.then(|| {
        let mut row = div().flex_none().flex().items_center();
        for (idx, tool) in shown_tools.into_iter().enumerate() {
            let tool_bg = look.tool_bg;
            row = row.child(
                div()
                    .flex_none()
                    .size(px(26.0 * u))
                    .rounded_full()
                    .bg(tool_bg)
                    .shadow(look.tool_shadows(u))
                    .when(idx > 0, |d| d.ml(px(-8.0 * u)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div().flex_none().size(px(14.0 * u)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                                    paint_tool_icon(tool, bounds, tool_bg, window);
                                },
                            )
                            .size_full(),
                        ),
                    ),
            );
        }
        row
    });

    let role_pill = div()
        .flex_none()
        .h(px(42.0 * u))
        .max_w(px(184.0 * u))
        .pl(px(pad_left))
        .pr(px(15.0 * u))
        .rounded_full()
        .bg(look.surface)
        .shadow(look.role_shadows(u))
        .flex()
        .items_center()
        .gap(px(10.0 * u))
        .when_some(tools_row, |d, el| d.child(el))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5 * u))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(16.0 * u))
                .text_color(look.ink)
                .child(member.role.clone()),
        );

    div()
        .absolute()
        .left(px(left_px))
        .top(px(top_px))
        .w(px(col_w))
        .opacity(opacity)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.0 * u))
        .child(avatar_node)
        .child(role_pill)
        .into_any_element()
}

impl RenderOnce for AgentTeam {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = look.dark;
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let aria_label = self.resolved_label();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                AgentTeamState {
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let (root_w, started) = {
            let s = state.read(cx);
            (s.root_width.get().as_f32(), s.started)
        };

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            VIEW_W
        };
        let disp_h = disp_w * (VIEW_H / VIEW_W);
        let u = disp_w / VIEW_W;

        let settled = pin
            .as_ref()
            .and_then(|p| p.settled)
            .unwrap_or_else(|| reduce_motion || frozen == Some(Duration::ZERO));

        let elapsed_ms = if settled {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            started.elapsed().as_secs_f32() * 1000.0
        };

        if !settled && frozen.is_none() {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let prompt_chars = self.prompt.chars().count();
        let frame = sample_choreography(prompt_chars, elapsed_ms, settled);
        let visible_prompt: String = self.prompt.chars().take(frame.typed_chars).collect();

        // Prompt pill: centered top=60u, w=380u, h=52u, padding 0 8u 0 20u, gap 12u
        let prompt_pill = div()
            .absolute()
            .left(px(110.0 * u))
            .top(px(60.0 * u))
            .w(px(380.0 * u))
            .h(px(52.0 * u))
            .pl(px(20.0 * u))
            .pr(px(8.0 * u))
            .rounded_full()
            .bg(look.surface)
            .shadow(look.node_shadows(u))
            .flex()
            .items_center()
            .gap(px(12.0 * u))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .text_size(px(15.0 * u))
                    .line_height(px(20.0 * u))
                    .text_color(look.ink)
                    .child(visible_prompt)
                    .when(frame.show_caret, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .ml(px(1.0 * u))
                                .w(px(1.6 * u))
                                .h(px(17.0 * u))
                                .bg(look.ink),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .size(px(36.0 * u))
                    .rounded_full()
                    .bg(look.send_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div().flex_none().size(px(18.0 * u)).child(
                            canvas(
                                |_, _, _| {},
                                |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                                    paint_send_arrow(bounds, window);
                                },
                            )
                            .size_full(),
                        ),
                    ),
            );

        let st_w = state.clone();
        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .font_family(theme.font_family)
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                            let st_resize = st_w.clone();
                            window.on_next_frame(move |_, cx| {
                                st_resize.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );

        // Halo behind prompt pill
        if frame.halo_opacity > 0.01 {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .opacity(frame.halo_opacity)
                    .child(
                        img(halo_image(dark))
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        }

        // Dashed curves
        if frame.lines_opacity > 0.01 {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .opacity(frame.lines_opacity)
                    .child(
                        img(lines_image(dark))
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        }

        root = root.child(prompt_pill);

        for (i, member) in self.members.iter().enumerate() {
            if frame.agent_opacities[i] > 0.01 {
                root = root.child(render_member_column(
                    member,
                    AGENT_XS[i],
                    u,
                    frame.agent_opacities[i],
                    frame.agent_y_offsets[i],
                    frame.dot_scales[i],
                    &look,
                ));
            }
        }

        root
    }
}
