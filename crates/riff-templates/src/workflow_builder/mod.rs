//! riff-uiux `Workflow Builder` (`workflow-builder`): interactive automation
//! canvas with floating path bar & Publish button, collapsible node palette,
//! Bezier-connected workflow cards (`Trigger`, `Agent`, `Tool`, `Logic`,
//! `Action`), and bottom canvas toolbar.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, point, px, size, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeKind {
    Trigger,
    Agent,
    Tool,
    Logic,
    Action,
}

impl NodeKind {
    fn label(self) -> &'static str {
        match self {
            Self::Trigger => "TRIGGER",
            Self::Agent => "AGENT",
            Self::Tool => "TOOL",
            Self::Logic => "LOGIC",
            Self::Action => "ACTION",
        }
    }

    fn colors(self, dark: bool) -> (Hsla, Hsla) {
        match self {
            Self::Trigger => (
                hex(if dark { 0x4fb0fe } else { 0x0060e2 }),
                if dark {
                    rgba(79, 176, 254, 0.16)
                } else {
                    rgba(0, 96, 226, 0.10)
                },
            ),
            Self::Agent => (
                hex(if dark { 0xb98af0 } else { 0xa651f0 }),
                if dark {
                    rgba(185, 138, 240, 0.16)
                } else {
                    rgba(166, 81, 240, 0.10)
                },
            ),
            Self::Tool => (
                if dark {
                    rgba(255, 255, 255, 0.62)
                } else {
                    rgba(0, 0, 0, 0.52)
                },
                if dark {
                    rgba(255, 255, 255, 0.08)
                } else {
                    rgba(0, 0, 0, 0.06)
                },
            ),
            Self::Logic => (
                hex(if dark { 0xf2a15c } else { 0xb25e00 }),
                if dark {
                    rgba(242, 161, 92, 0.16)
                } else {
                    rgba(242, 138, 46, 0.12)
                },
            ),
            Self::Action => (
                hex(if dark { 0x5fc88a } else { 0x1e8a4f }),
                if dark {
                    rgba(125, 207, 159, 0.14)
                } else {
                    rgba(95, 200, 138, 0.12)
                },
            ),
        }
    }
}

struct WfNodeSeed {
    id: &'static str,
    kind: NodeKind,
    icon: &'static str,
    title: &'static str,
    chip: &'static str,
    warn: bool,
    line: &'static str,
    well: &'static str,
    x: f32,
    y: f32,
}

const NODE_W: f32 = 228.;
const NODE_H: f32 = 96.;

const NODES: &[WfNodeSeed] = &[
    WfNodeSeed {
        id: "n1",
        kind: NodeKind::Trigger,
        icon: "icons/zap.svg",
        title: "New signup",
        chip: "Ready",
        warn: false,
        line: "When a user signs up",
        well: "auth.signup · Sign-up form",
        x: 150.,
        y: 36.,
    },
    WfNodeSeed {
        id: "n2",
        kind: NodeKind::Trigger,
        icon: "icons/upload.svg",
        title: "Document upload",
        chip: "Not configured",
        warn: true,
        line: "Choose where events come from",
        well: ".pdf   .docx",
        x: 416.,
        y: 36.,
    },
    WfNodeSeed {
        id: "n3",
        kind: NodeKind::Agent,
        icon: "icons/bot.svg",
        title: "Classify customer",
        chip: "2 tools",
        warn: false,
        line: "Classifies plan and size",
        well: "Auto · CRM lookup · Web search",
        x: 150.,
        y: 168.,
    },
    WfNodeSeed {
        id: "n4",
        kind: NodeKind::Tool,
        icon: "icons/globe.svg",
        title: "Enrich company",
        chip: "GET",
        warn: false,
        line: "Looks the company up by its domain",
        well: "GET api.clearbit.com/v2/companies…",
        x: 150.,
        y: 300.,
    },
    WfNodeSeed {
        id: "n5",
        kind: NodeKind::Logic,
        icon: "icons/git-branch.svg",
        title: "Branch",
        chip: "2 paths",
        warn: false,
        line: "plan = Pro",
        well: "Yes → Notify team · No → Create record",
        x: 150.,
        y: 432.,
    },
    WfNodeSeed {
        id: "n6",
        kind: NodeKind::Action,
        icon: "icons/bell.svg",
        title: "Notify team",
        chip: "Ready",
        warn: false,
        line: "#sales on Slack",
        well: "New Pro signup: {{user.name}}",
        x: 20.,
        y: 564.,
    },
    WfNodeSeed {
        id: "n7",
        kind: NodeKind::Action,
        icon: "icons/database.svg",
        title: "Create record",
        chip: "Ready",
        warn: false,
        line: "Adds the customer",
        well: "customers · insert",
        x: 280.,
        y: 564.,
    },
];

struct WfEdgeSeed {
    from: usize,
    to: usize,
    port_dx: f32,
    label: Option<&'static str>,
}

const EDGES: &[WfEdgeSeed] = &[
    WfEdgeSeed {
        from: 0,
        to: 2,
        port_dx: NODE_W * 0.5,
        label: None,
    },
    WfEdgeSeed {
        from: 2,
        to: 3,
        port_dx: NODE_W * 0.5,
        label: None,
    },
    WfEdgeSeed {
        from: 3,
        to: 4,
        port_dx: NODE_W * 0.5,
        label: None,
    },
    WfEdgeSeed {
        from: 4,
        to: 5,
        port_dx: NODE_W * 0.30,
        label: Some("YES"),
    },
    WfEdgeSeed {
        from: 4,
        to: 6,
        port_dx: NODE_W * 0.70,
        label: Some("NO"),
    },
];

const PALETTE: &[(&str, &[(&str, &str)])] = &[
    (
        "TRIGGERS",
        &[
            ("New signup", "icons/zap.svg"),
            ("Document upload", "icons/upload.svg"),
            ("Schedule", "icons/clock.svg"),
            ("Webhook", "icons/webhook.svg"),
        ],
    ),
    (
        "TOOLS",
        &[
            ("AI Agent", "icons/bot.svg"),
            ("HTTP request", "icons/globe.svg"),
            ("Calculation", "icons/calculator.svg"),
            ("File parser", "icons/file-text.svg"),
            ("Validation", "icons/file-check.svg"),
        ],
    ),
    (
        "LOGIC",
        &[
            ("Branch", "icons/git-branch.svg"),
            ("Merge", "icons/git-merge.svg"),
            ("Wait", "icons/hourglass.svg"),
            ("Loop", "icons/repeat.svg"),
        ],
    ),
    (
        "ACTIONS",
        &[
            ("Database", "icons/database.svg"),
            ("Notification", "icons/bell.svg"),
            ("Send email", "icons/mail.svg"),
            ("End", "icons/flag.svg"),
        ],
    ),
];

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

struct WorkflowState {
    selected: Option<&'static str>,
    palette_open: bool,
    zoom_pct: u32,
    toast: Option<SharedString>,
}

impl Default for WorkflowState {
    fn default() -> Self {
        Self {
            selected: None,
            palette_open: true,
            zoom_pct: 100,
            toast: None,
        }
    }
}

/// Visual workflow automation builder screen (`workflow-builder`).
#[derive(IntoElement)]
pub struct WorkflowBuilderScreen {
    id: ElementId,
    workspace: SharedString,
    project: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl WorkflowBuilderScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Northwind".into(),
            project: "Customer onboarding".into(),
            loading: false,
            empty: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
    }

    pub fn workspace(mut self, name: impl Into<SharedString>) -> Self {
        self.workspace = name.into();
        self
    }

    pub fn project(mut self, project: impl Into<SharedString>) -> Self {
        self.project = project.into();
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

impl RenderOnce for WorkflowBuilderScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| WorkflowState::default());
        let snap = state.read(cx);
        let selected = snap.selected;
        let palette_open = snap.palette_open;
        let zoom_pct = snap.zoom_pct;
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Workflows", "icons/git-branch.svg").count(4),
            ShellNavItem::new("Runs", "icons/activity.svg"),
            ShellNavItem::new("Tables", "icons/database.svg"),
            ShellNavItem::new("Integrations", "icons/blocks.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Recent",
            vec![
                ShellNavItem::new("Customer onboarding", "icons/zap.svg"),
                ShellNavItem::new("Invoice reminder", "icons/mail.svg"),
                ShellNavItem::new("Lead enrichment", "icons/globe.svg"),
            ],
        )];

        // Floating top bar (path pill + Publish button).
        let st_pub = state.clone();
        let top_float = div()
            .absolute()
            .top(px(10.))
            .left(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .h(px(36.))
                    .px(px(6.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(5.))
                            .bg(look.ink)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.panel)
                            .child("N"),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(self.workspace.clone()),
                    )
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(self.project.clone()),
                    )
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Main"),
                    )
                    .child(
                        div()
                            .px(px(5.))
                            .rounded(px(4.))
                            .bg(look.chip)
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("PRODUCTION"),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("{id_str}-publish")))
                    .label("Publish")
                    .size(ButtonSize::Sm)
                    .icon(ButtonIcon::path("icons/upload.svg"))
                    .on_click(move |_, _, cx| {
                        st_pub.update(cx, |st, cx| {
                            st.toast = Some("Published to Production".into());
                            cx.notify();
                        });
                    }),
            );

        // Floating left node palette (204px).
        let st_close_pal = state.clone();
        let palette = palette_open.then(|| {
            let mut groups_el = div()
                .flex_1()
                .px(px(6.))
                .pb(px(6.))
                .flex()
                .flex_col()
                .gap(px(6.));
            for (g_idx, (heading, items)) in PALETTE.iter().enumerate() {
                let mut g_el = div()
                    .when(g_idx > 0, |el| {
                        el.pt(px(6.)).border_t_1().border_color(look.line)
                    })
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .h(px(24.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(*heading)
                            .child(div().text_color(look.faint).child(items.len().to_string())),
                    );
                for (name, icon) in *items {
                    g_el = g_el.child(
                        div()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.5))
                            .text_color(look.ink)
                            .child(svg().path(*icon).size(px(13.)).text_color(look.muted))
                            .child(*name),
                    );
                }
                groups_el = groups_el.child(g_el);
            }

            div()
                .absolute()
                .top(px(56.))
                .left(px(10.))
                .bottom(px(10.))
                .w(px(204.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(38.))
                        .flex_none()
                        .pl(px(14.))
                        .pr(px(6.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.strong)
                                .child("Nodes"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-pal-close")))
                                .size(px(24.))
                                .rounded(px(6.))
                                .cursor(CursorStyle::PointingHand)
                                .hover(|s| s.bg(look.hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(move |_, _, cx| {
                                    st_close_pal.update(cx, |st, cx| {
                                        st.palette_open = false;
                                        cx.notify();
                                    });
                                })
                                .child(
                                    svg()
                                        .path("icons/x.svg")
                                        .size(px(13.))
                                        .text_color(look.muted),
                                ),
                        ),
                )
                .child(groups_el)
        });

        // Dotted background + curved edges painted on a single canvas layer.
        let dot_color = if look.is_dark {
            rgba(255, 255, 255, 0.12)
        } else {
            rgba(0, 0, 0, 0.14)
        };
        let edge_color = if look.is_dark {
            rgba(255, 255, 255, 0.24)
        } else {
            rgba(0, 0, 0, 0.20)
        };
        let offset_x = if palette_open { 218.0f32 } else { 80.0f32 };
        let offset_y = 42.0f32;
        let draw_edges = !is_empty;

        let backdrop_canvas = canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _| {
                let ox: f32 = bounds.origin.x.into();
                let oy: f32 = bounds.origin.y.into();
                let bw: f32 = bounds.size.width.into();
                let bh: f32 = bounds.size.height.into();
                // Dot grid at 20px pitch.
                let mut y = 10.0f32;
                while y < bh {
                    let mut x = 10.0f32;
                    while x < bw {
                        window.paint_quad(
                            fill(
                                Bounds::new(point(px(ox + x), px(oy + y)), size(px(1.5), px(1.5))),
                                dot_color,
                            )
                            .corner_radii(Corners::all(px(1.))),
                        );
                        x += 20.0;
                    }
                    y += 20.0;
                }

                // Cubic Bezier edges between nodes.
                if draw_edges {
                    for edge in EDGES {
                        let a = &NODES[edge.from];
                        let b = &NODES[edge.to];
                        let x1 = ox + offset_x + a.x + edge.port_dx;
                        let y1 = oy + offset_y + a.y + NODE_H;
                        let x2 = ox + offset_x + b.x + NODE_W * 0.5;
                        let y2 = oy + offset_y + b.y;
                        let c = ((y2 - y1).abs() * 0.5).max(24.0);
                        let mut pb = PathBuilder::stroke(px(1.35));
                        pb.move_to(point(px(x1), px(y1)));
                        pb.cubic_bezier_to(
                            point(px(x2), px(y2)),
                            point(px(x1), px(y1 + c)),
                            point(px(x2), px(y2 - c)),
                        );
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, edge_color);
                        }
                    }
                }
            },
        )
        .absolute()
        .inset_0();

        // Positioned workflow nodes layer.
        let mut world = div().absolute().inset_0();
        if is_empty {
            world = world.flex().items_center().justify_center().pl(if palette_open {
                px(200.)
            } else {
                px(0.)
            }).child(
                EmptyState::new("Add a trigger")
                    .icon(ButtonIcon::path("icons/zap.svg"))
                    .text("Every workflow starts with a trigger – drag one from the palette or start here.")
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-add-trig"))).label("Add trigger")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg")),
                    ),
            );
        } else {
            for (i, node) in NODES.iter().enumerate() {
                let (kind_fg, kind_bg) = node.kind.colors(look.is_dark);
                let is_sel = selected == Some(node.id);
                let st_sel = state.clone();
                let nid = node.id;

                let card = if self.loading {
                    div()
                        .w(px(NODE_W))
                        .h(px(NODE_H))
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Skeleton::new()
                                        .width(px(22.))
                                        .height(px(22.))
                                        .radius(px(6.)),
                                )
                                .child(Skeleton::new().width(px(96.)).height(px(10.))),
                        )
                        .child(Skeleton::new().width(px(156.)).height(px(8.)))
                        .child(Skeleton::new().height(px(22.)).radius(px(6.)))
                        .into_any_element()
                } else {
                    let warn_bg = if look.is_dark {
                        rgba(255, 107, 95, 0.16)
                    } else {
                        rgba(240, 68, 56, 0.10)
                    };
                    div()
                        .id((SharedString::from(format!("{id_str}-node")), i))
                        .w(px(NODE_W))
                        .h(px(NODE_H))
                        .px(px(10.))
                        .pt(px(10.))
                        .pb(px(4.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .when(is_sel, |el| el.border_1().border_color(look.accent))
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            st_sel.update(cx, |st, cx| {
                                st.selected = Some(nid);
                                cx.notify();
                            });
                        })
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .h(px(22.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .size(px(22.))
                                        .flex_none()
                                        .rounded(px(6.))
                                        .bg(if node.warn { warn_bg } else { look.chip })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(svg().path(node.icon).size(px(13.)).text_color(
                                            if node.warn { look.danger } else { look.text },
                                        )),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.strong)
                                        .truncate()
                                        .child(node.title),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .h(px(18.))
                                        .px(px(6.))
                                        .rounded(px(5.))
                                        .bg(if node.warn { warn_bg } else { look.chip })
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if node.warn {
                                            look.danger
                                        } else {
                                            look.muted
                                        })
                                        .child(node.chip),
                                ),
                        )
                        .child(
                            div()
                                .pl(px(29.))
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(if node.warn { look.danger } else { look.text })
                                .truncate()
                                .child(node.line),
                        )
                        .child(
                            div()
                                .h(px(28.))
                                .mx(px(-6.))
                                .px(px(8.))
                                .rounded(px(7.))
                                .bg(look.subtle)
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(look.muted)
                                        .truncate()
                                        .child(node.well),
                                ),
                        )
                        .into_any_element()
                };

                world = world.child(
                    div()
                        .absolute()
                        .left(px(offset_x + node.x))
                        .top(px(offset_y + node.y - 22.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div().flex().child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(kind_bg)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(kind_fg)
                                    .child(node.kind.label()),
                            ),
                        )
                        .child(card),
                );
            }

            // Branch Yes / No edge tags.
            if !self.loading {
                for edge in EDGES {
                    if let Some(lbl) = edge.label {
                        let a = &NODES[edge.from];
                        let b = &NODES[edge.to];
                        let mid_x = offset_x + ((a.x + edge.port_dx) + (b.x + NODE_W * 0.5)) * 0.5;
                        let mid_y = offset_y + (a.y + NODE_H + b.y) * 0.5;
                        world = world.child(
                            div()
                                .absolute()
                                .left(px(mid_x - 14.))
                                .top(px(mid_y - 8.))
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(look.card)
                                .shadow(look.card_shadow.clone())
                                .text_size(px(9.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child(lbl),
                        );
                    }
                }
            }
        }

        // Floating bottom canvas toolbar.
        let st_pal = state.clone();
        let st_zout = state.clone();
        let st_zin = state.clone();
        let st_run = state.clone();
        let bottom_toolbar = div()
            .absolute()
            .bottom(px(14.))
            .left(if palette_open { px(380.) } else { px(290.) })
            .h(px(38.))
            .px(px(6.))
            .rounded(px(11.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-tb-pal")))
                    .size(px(28.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(palette_open, |el| el.bg(look.chip))
                    .hover(|s| s.bg(look.hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| {
                        st_pal.update(cx, |st, cx| {
                            st.palette_open = !st.palette_open;
                            cx.notify();
                        });
                    })
                    .child(
                        svg()
                            .path("icons/plus.svg")
                            .size(px(15.))
                            .text_color(look.ink),
                    ),
            )
            .child(div().w(px(1.)).h(px(18.)).mx(px(2.)).bg(look.line))
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(7.))
                    .bg(look.chip)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path("icons/mouse-pointer.svg")
                            .size(px(14.))
                            .text_color(look.ink),
                    ),
            )
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path("icons/message-circle.svg")
                            .size(px(14.))
                            .text_color(look.muted),
                    ),
            )
            .child(div().w(px(1.)).h(px(18.)).mx(px(2.)).bg(look.line))
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-tb-zout")))
                    .size(px(28.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| {
                        st_zout.update(cx, |st, cx| {
                            st.zoom_pct = st.zoom_pct.saturating_sub(10).max(50);
                            cx.notify();
                        });
                    })
                    .child(
                        svg()
                            .path("icons/zoom-out.svg")
                            .size(px(14.))
                            .text_color(look.muted),
                    ),
            )
            .child(
                div()
                    .px(px(6.))
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child(format!("{zoom_pct}%")),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-tb-zin")))
                    .size(px(28.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| {
                        st_zin.update(cx, |st, cx| {
                            st.zoom_pct = (st.zoom_pct + 10).min(200);
                            cx.notify();
                        });
                    })
                    .child(
                        svg()
                            .path("icons/zoom-in.svg")
                            .size(px(14.))
                            .text_color(look.muted),
                    ),
            )
            .child(div().w(px(1.)).h(px(18.)).mx(px(2.)).bg(look.line))
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-tb-run")))
                    .size(px(28.))
                    .rounded(px(7.))
                    .bg(look.button)
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| {
                        st_run.update(cx, |st, cx| {
                            st.toast = Some("Test run finished · 5 steps · 1.96s".into());
                            cx.notify();
                        });
                    })
                    .child(
                        svg()
                            .path("icons/play.svg")
                            .size(px(13.))
                            .text_color(look.on_ink),
                    ),
            );

        let canvas_root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(look.panel)
            .child(backdrop_canvas)
            .child(world)
            .child(top_float)
            .children(palette)
            .child(bottom_toolbar);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Workflows")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .child(canvas_root);
        if let Some(msg) = toast {
            shell = shell.toast(msg);
        }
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
            WorkflowBuilderScreen::new("workflow-builder-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_workflow_builder_light_dark_and_empty(cx: &mut TestAppContext) {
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
