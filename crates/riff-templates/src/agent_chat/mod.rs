//! `agent-chat` — AI Chat / Agents screen.
//!
//! Matches upstream `AIChatAgents`: Acme workspace shell with live orchestrator
//! conversation, working sub-agent pills, composer with orchestrator routing
//! strip, and a structured `Summer launch` right panel (`Brief`, `Assets`,
//! `Activity`) with interactive selling-angle picker and channel switches.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize};
use riff_ui::chat_composer::ChatComposer;
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, pixel_mark_bare, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellChat, ShellLayout};

struct AgentChatState {
    panel_tab: &'static str,
    angle: usize,
    ig_on: bool,
    tt_on: bool,
    fb_on: bool,
    extra_reply: Option<SharedString>,
}

impl Default for AgentChatState {
    fn default() -> Self {
        Self {
            panel_tab: "brief",
            angle: 0,
            ig_on: true,
            tt_on: true,
            fb_on: false,
            extra_reply: None,
        }
    }
}

/// Full-page AI Chat / Agents screen.
#[derive(IntoElement)]
pub struct AgentChatScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentChatScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            loading: false,
            empty: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
    }

    pub fn workspace(mut self, workspace: impl Into<SharedString>) -> Self {
        self.workspace = workspace.into();
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    pub fn layout(mut self, layout: ShellLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for AgentChatScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| AgentChatState::default());
        let snap = state.read(cx);
        let panel_tab = snap.panel_tab;
        let angle = snap.angle;
        let ig_on = snap.ig_on;
        let tt_on = snap.tt_on;
        let fb_on = snap.fb_on;
        let extra_reply = snap.extra_reply.clone();

        let is_empty = self.empty && !self.loading;

        let chats = if is_empty {
            Vec::new()
        } else {
            vec![
                ShellChat::new("c-pin", "Q3 launch messaging").pinned(true),
                ShellChat::new("c-hooks", "Ad hooks for the linen overshirt")
                    .folder("Q3 Campaign")
                    .unread(true),
                ShellChat::new("c-budget", "Q3 budget split by channel").folder("Q3 Campaign"),
                ShellChat::new("c-onb", "Onboarding email draft"),
            ]
        };

        let angles = [
            ("Desire-driven", "The first warm evening", 3u8),
            ("Problem–solution", "Heat, itchy fabrics", 2u8),
            ("Social proof", "412 sold, top reviews", 2u8),
        ];
        let active_angle_label = angles[angle].0;

        let agents_working = [
            ("Campaign manager", "icons/target.svg", true),
            ("Brand research", "icons/sparkles.svg", false),
            ("Creative pipeline", "icons/layers.svg", false),
            ("Audience research", "icons/users.svg", false),
            ("Creative direction", "icons/brain.svg", false),
        ];

        // Center chat header + thread + composer.
        let top_bar = div()
            .h(px(46.))
            .flex_none()
            .px(px(20.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .child(
                svg()
                    .path("icons/square-pen.svg")
                    .size(px(14.))
                    .text_color(look.muted),
            )
            .child(div().text_color(look.muted).child("Home"))
            .child(div().text_color(look.faint).child("/"))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(if is_empty {
                        "New chat"
                    } else {
                        "Generate on-brand creative"
                    }),
            );

        let thread = if self.loading {
            div()
                .flex_1()
                .p(px(24.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div().flex().justify_end().child(
                        Skeleton::new()
                            .width(px(120.))
                            .height(px(34.))
                            .radius(px(14.)),
                    ),
                )
                .child(Skeleton::new().width(px(300.)).height(px(14.)))
                .child(Skeleton::new().width(px(380.)).height(px(14.)))
                .child(Skeleton::new().width(px(260.)).height(px(14.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No chats yet")
                        .icon(ButtonIcon::path("icons/message-square.svg"))
                        .text("Start a chat and the orchestrator will line up the agents and fill the brief beside it.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-start")))
                                .label("Start a chat")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut pills = div().flex().flex_wrap().gap(px(8.));
            for (name, icon, primary) in agents_working {
                pills = pills.child(
                    div()
                        .h(px(30.))
                        .px(px(11.))
                        .rounded_full()
                        .border_1()
                        .border_color(if primary { look.line_strong } else { look.line })
                        .bg(if primary { look.chip } else { look.card })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(svg().path(icon).size(px(13.)).text_color(if primary {
                            look.ink
                        } else {
                            look.muted
                        }))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(if primary {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if primary { look.ink } else { look.muted })
                                .child(name),
                        ),
                );
            }

            div()
                .flex_1()
                .px(px(24.))
                .py(px(12.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div().flex().justify_end().child(
                        div()
                            .px(px(14.))
                            .py(px(8.))
                            .rounded(px(14.))
                            .bg(look.chip)
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(active_angle_label),
                    ),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(21.))
                        .text_color(look.ink)
                        .child("I'll pull your bestseller first, then line up the creative generation."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(pixel_mark_bare("campaign", hex(0x0190fe), 3.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Worked for 3m 38s"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(21.))
                        .text_color(look.ink)
                        .child("Your bestseller is the Linen Overshirt (the only product synced so far – Shopify is still importing, so treat that ranking as provisional)."),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(21.))
                        .text_color(look.ink)
                        .child("Before I brief and generate the ads, I need one thing I can't infer, because it drives the whole copy structure: how should we sell this shirt?"),
                )
                .when_some(extra_reply, |el, msg| {
                    el.child(
                        div().flex().justify_end().child(
                            div()
                                .px(px(14.))
                                .py(px(8.))
                                .rounded(px(14.))
                                .bg(look.chip)
                                .text_size(px(13.))
                                .text_color(look.ink)
                                .child(msg),
                        ),
                    )
                })
                .child(
                    div()
                        .pt(px(4.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_size(px(12.)).text_color(look.muted).child("Agents working"))
                        .child(pills),
                )
        };

        let st_send = state.clone();
        let composer_area = div()
            .flex_none()
            .px(px(20.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        svg()
                            .path("icons/bot.svg")
                            .size(px(14.))
                            .text_color(look.ink),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Orchestrator"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(look.muted)
                            .child("Routes each request"),
                    ),
            )
            .child(
                ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
                    .placeholder("Ask anything or @ to add context")
                    .on_send(move |text, _model, _window, cx| {
                        let t = text.trim().to_owned();
                        if !t.is_empty() {
                            st_send.update(cx, |s, cx| {
                                s.extra_reply = Some(t.into());
                                cx.notify();
                            });
                        }
                    }),
            );

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(thread)
            .child(composer_area);

        // Right Brief / Assets / Activity panel.
        let panel_tabs = [
            ("brief", "Brief"),
            ("assets", "Assets"),
            ("activity", "Activity"),
        ];
        let mut tab_strip = div()
            .p(px(3.))
            .rounded(px(9.))
            .bg(look.subtle)
            .flex()
            .gap(px(2.));
        for (tid, lbl) in panel_tabs {
            let active = panel_tab == tid;
            let st_t = state.clone();
            tab_strip = tab_strip.child(
                div()
                    .id(SharedString::from(format!("{id_str}-ptab-{tid}")))
                    .flex_1()
                    .h(px(26.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| {
                        el.bg(look.card).shadow(look.card_shadow.clone())
                    })
                    .on_click(move |_, _, cx| {
                        st_t.update(cx, |s, cx| {
                            s.panel_tab = tid;
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { look.ink } else { look.muted })
                    .child(lbl),
            );
        }

        let active_channels = usize::from(ig_on) + usize::from(tt_on) + usize::from(fb_on);
        let ads_count = active_channels * 3;

        let panel_content = if self.loading {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().height(px(56.)).radius(px(10.)))
                .child(Skeleton::new().height(px(120.)).radius(px(10.)))
                .child(Skeleton::new().height(px(90.)).radius(px(10.)))
        } else if is_empty {
            div().py(px(36.)).child(
                EmptyState::new("Brief is empty")
                    .icon(ButtonIcon::path("icons/file-text.svg"))
                    .text(
                        "Product details, selling angle and target channels fill in as you chat.",
                    ),
            )
        } else if panel_tab == "assets" {
            let files = [
                ("brand-guide.md", "Updated 3d ago", "icons/file-text.svg"),
                ("launch-budget.csv", "Updated yesterday", "icons/table.svg"),
                (
                    "overshirt-front.png",
                    "412 KB · 2 days ago",
                    "icons/folder.svg",
                ),
                (
                    "overshirt-back.png",
                    "398 KB · 2 days ago",
                    "icons/folder.svg",
                ),
            ];
            let mut col = div().flex().flex_col().gap(px(6.));
            for (name, sub, icon) in files {
                col = col.child(
                    div()
                        .p(px(10.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(svg().path(icon).size(px(15.)).text_color(look.muted))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(name),
                                )
                                .child(div().text_size(px(11.)).text_color(look.muted).child(sub)),
                        ),
                );
            }
            col
        } else if panel_tab == "activity" {
            let events = [
                ("Synced bestseller from Shopify", "3m ago"),
                ("Loaded brand-guide.md", "3m ago"),
                ("Drafted 3 selling angles", "2m ago"),
                ("Waiting for selling angle choice", "Just now"),
            ];
            let mut col = div().flex().flex_col().gap(px(10.));
            for (txt, when) in events {
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(div().text_size(px(12.5)).text_color(look.ink).child(txt))
                        .child(div().text_size(px(11.)).text_color(look.faint).child(when)),
                );
            }
            col
        } else {
            let best_bg = if look.is_dark {
                rgba(16, 185, 129, 0.16)
            } else {
                rgba(16, 185, 129, 0.12)
            };
            let best_fg = look.success;

            let mut angle_list = div()
                .p(px(4.))
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(2.));
            for (i, (title, sub, strength)) in angles.iter().enumerate() {
                let active = angle == i;
                let st_a = state.clone();
                let mut bars = div().flex().items_end().gap(px(2.));
                for b in 0..3u8 {
                    let h = 5. + b as f32 * 3.;
                    bars = bars.child(div().w(px(2.5)).h(px(h)).rounded(px(1.)).bg(
                        if b < *strength {
                            look.success
                        } else {
                            look.line
                        },
                    ));
                }
                angle_list = angle_list.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-ang")), i))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(7.))
                        .cursor(CursorStyle::PointingHand)
                        .when(active, |el| el.bg(look.subtle))
                        .on_click(move |_, _, cx| {
                            st_a.update(cx, |s, cx| {
                                s.angle = i;
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .size(px(14.))
                                        .rounded_full()
                                        .when(active, |el| el.border_4().border_color(look.ink))
                                        .when(!active, |el| {
                                            el.border_1().border_color(look.line_strong)
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(*title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(look.muted)
                                                .child(*sub),
                                        ),
                                ),
                        )
                        .child(bars),
                );
            }

            let mut audience_chips = div()
                .p(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .flex()
                .flex_wrap()
                .gap(px(6.));
            for tag in [
                "Women 25–34",
                "Urban",
                "Warm climates",
                "Linen & natural fabrics",
            ] {
                audience_chips = audience_chips.child(
                    div()
                        .h(px(24.))
                        .px(px(9.))
                        .rounded_full()
                        .bg(look.subtle)
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child(tag),
                );
            }

            let st_ig = state.clone();
            let st_tt = state.clone();
            let st_fb = state.clone();
            type ToggleFn = Box<dyn Fn(bool, &mut App)>;
            let channel_row = |cid: String,
                               name: &'static str,
                               sub: &'static str,
                               checked: bool,
                               on_toggle: ToggleFn| {
                div()
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(name),
                            )
                            .child(div().text_size(px(11.)).text_color(look.muted).child(sub)),
                    )
                    .child(
                        Switch::new(SharedString::from(cid))
                            .checked(checked)
                            .on_change(move |v, _, cx| {
                                on_toggle(v, cx);
                            }),
                    )
            };

            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                // Product card
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .size(px(34.))
                                        .rounded(px(8.))
                                        .bg(if look.is_dark {
                                            rgba(217, 119, 6, 0.18)
                                        } else {
                                            hex(0xf5efe6)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/sparkles.svg")
                                                .size(px(15.))
                                                .text_color(hex(0xb45309)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child("Linen Overshirt"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child("$89 · 412 sold this month"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.))
                                .py(px(2.))
                                .rounded(px(6.))
                                .bg(best_bg)
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(best_fg)
                                .child("Bestseller"),
                        ),
                )
                // Selling angle
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Selling angle"),
                        )
                        .child(angle_list),
                )
                // Audience
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Audience"),
                        )
                        .child(audience_chips),
                )
                // Channels
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Channels"),
                        )
                        .child(
                            div()
                                .px(px(12.))
                                .py(px(4.))
                                .rounded(px(10.))
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .child(channel_row(
                                    format!("{id_str}-ig"),
                                    "Instagram",
                                    "Feed and Stories",
                                    ig_on,
                                    Box::new(move |v, cx| {
                                        st_ig.update(cx, |s, cx| {
                                            s.ig_on = v;
                                            cx.notify();
                                        })
                                    }),
                                ))
                                .child(channel_row(
                                    format!("{id_str}-tt"),
                                    "TikTok",
                                    "Story format only",
                                    tt_on,
                                    Box::new(move |v, cx| {
                                        st_tt.update(cx, |s, cx| {
                                            s.tt_on = v;
                                            cx.notify();
                                        })
                                    }),
                                ))
                                .child(channel_row(
                                    format!("{id_str}-fb"),
                                    "Facebook",
                                    "Feed and Banner",
                                    fb_on,
                                    Box::new(move |v, cx| {
                                        st_fb.update(cx, |s, cx| {
                                            s.fb_on = v;
                                            cx.notify();
                                        })
                                    }),
                                )),
                        ),
                )
                // Footer bar
                .child(
                    div()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(look.subtle)
                                        .text_size(px(11.))
                                        .text_color(look.muted)
                                        .child(format!("{ads_count} ads")),
                                )
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(look.subtle)
                                        .text_size(px(11.))
                                        .text_color(look.muted)
                                        .child("~2 min"),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{id_str}-gen")))
                                .label("Generate ads")
                                .size(ButtonSize::Sm),
                        ),
                )
        };

        let panel_body = div()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(tab_strip)
            .child(panel_content);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("New chat")
            .chats(chats)
            .side_cards(true)
            .no_header()
            .panel_width(335.)
            .panel("Summer launch", panel_body)
            .child(main_content);
        if let Some(w) = self.width {
            shell = shell.width(w);
        }
        if let Some(h) = self.height {
            shell = shell.height(h);
        }
        shell
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Render, TestAppContext, Window};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::*;

    struct Host {
        empty: bool,
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            AgentChatScreen::new("agent_chat-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_chat_states(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for (empty, loading) in [(false, false), (true, false), (false, true)] {
                let (_view, vcx) = cx.add_window_view(|_, _| Host { empty, loading });
                vcx.run_until_parked();
            }
        }
    }
}
