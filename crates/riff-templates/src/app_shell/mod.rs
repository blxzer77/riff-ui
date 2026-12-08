//! Shared `AppShell` frame (`.ui-as`) for both `app-shell` (Inset) and
//! `app-shell-flat` (Flat), and the base frame for Settings, Workspace, and
//! Agent screens in `riff-templates`.

pub mod style;
#[cfg(test)]
mod tests;
pub mod work_area;

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, hsla, px, svg,
};
use riff_ui::empty_state::EmptyState;
use riff_ui::kbd::Kbd;
use riff_ui::theme::RiffTheme;

use style::{
    COLLAPSED_SIDEBAR_WIDTH, DEFAULT_PANEL_WIDTH, DEFAULT_SIDEBAR_WIDTH, FRAME_GAP, HEAD_HEIGHT,
    PANEL_RADIUS, RAIL_WIDTH, ShellLook, drop_shadow, ring_shadow,
};
use work_area::{
    OpenTab, WorkspaceSource, render_artifact_body, render_new_tab_body, render_work_area_head,
};

pub use work_area::{
    ArtifactChips, ArtifactKind, BlockTone, CellFormat, CellStyle, DocArtifact, FolderEntry,
    ImageBlock, NewTabConfig, ShellArtifact, TableArtifact, WorkAreaOptions, WorkAreaTab,
    WorkspaceTool, artifact_icon_path, default_sources, default_tools, demo_artifacts,
    demo_sources, evaluate_sheet_cell,
};

/// Inset (rounded panel on gray page) vs Flat (edge-to-edge split by hairlines).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ShellLayout {
    #[default]
    Inset,
    Flat,
}

/// One navigation row in the sidebar.
#[derive(Clone, Debug)]
pub struct ShellNavItem {
    pub label: SharedString,
    pub icon: SharedString,
    pub count: Option<usize>,
    pub badge: Option<SharedString>,
}

impl ShellNavItem {
    pub fn new(label: impl Into<SharedString>, icon: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: icon.into(),
            count: None,
            badge: None,
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }
}

/// A labelled group of sidebar navigation items (used by Settings, Agents, etc.).
#[derive(Clone, Debug)]
pub struct ShellGroup {
    pub label: SharedString,
    pub items: Vec<ShellNavItem>,
}

impl ShellGroup {
    pub fn new(label: impl Into<SharedString>, items: Vec<ShellNavItem>) -> Self {
        Self {
            label: label.into(),
            items,
        }
    }
}

/// A chat entry in the sidebar when `chats` is supplied.
#[derive(Clone, Debug)]
pub struct ShellChat {
    pub id: SharedString,
    pub title: SharedString,
    pub folder: Option<SharedString>,
    pub pinned: bool,
    pub unread: bool,
    pub meta: Option<SharedString>,
}

impl ShellChat {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            folder: None,
            pinned: false,
            unread: false,
            meta: None,
        }
    }

    pub fn folder(mut self, folder: impl Into<SharedString>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }
}

/// One icon entry in the far-left `52px` primary rail (`agent-chat-rail`).
#[derive(Clone, Debug)]
pub struct ShellRailItem {
    pub label: SharedString,
    pub icon: SharedString,
    pub active: bool,
    pub badge: Option<usize>,
}

impl ShellRailItem {
    pub fn new(label: impl Into<SharedString>, icon: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: icon.into(),
            active: false,
            badge: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn badge(mut self, count: usize) -> Self {
        self.badge = Some(count);
        self
    }
}

/// Account metadata rendered at the bottom of the sidebar.
#[derive(Clone, Debug)]
pub struct ShellUser {
    pub name: SharedString,
    pub email: Option<SharedString>,
}

impl Default for ShellUser {
    fn default() -> Self {
        Self {
            name: "Alex Morgan".into(),
            email: Some("alex@acme.com".into()),
        }
    }
}

impl ShellUser {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            email: None,
        }
    }

    pub fn email(mut self, email: impl Into<SharedString>) -> Self {
        self.email = Some(email.into());
        self
    }

    pub fn initials(&self) -> String {
        let mut chars = self
            .name
            .split_whitespace()
            .filter_map(|part| part.chars().find(|c| c.is_alphanumeric()));
        let first = chars.next();
        let second = chars.next();
        match (first, second) {
            (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_uppercase()),
            (Some(a), None) => a.to_uppercase().to_string(),
            _ => "?".to_owned(),
        }
    }
}

/// Back header shown at the top of the sidebar (e.g. `← Settings`).
#[derive(Clone, Debug)]
pub struct ShellBack {
    pub title: SharedString,
}

/// Top header bar spanning the app (default in `Flat`, optional in `Inset`).
pub struct ShellHeader {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub actions: Vec<AnyElement>,
    pub default_actions: bool,
}

impl ShellHeader {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            actions: Vec::new(),
            default_actions: false,
        }
    }

    pub fn default_flat(active: &str) -> Self {
        Self {
            title: if active.is_empty() {
                "Home".into()
            } else {
                active.to_owned().into()
            },
            subtitle: None,
            actions: Vec::new(),
            default_actions: true,
        }
    }

    pub fn subtitle(mut self, sub: impl Into<SharedString>) -> Self {
        self.subtitle = Some(sub.into());
        self
    }

    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }
}

/// Interactive state persisted per shell id via `window.use_keyed_state`.
struct ShellState {
    sidebar_collapsed: bool,
    panel_open: bool,
    active: SharedString,
    news_count: usize,
    guide_open: bool,
    open_tabs: Vec<OpenTab>,
    active_tab_id: SharedString,
    tab_seq: usize,
    toast: Option<SharedString>,
    initialized: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            sidebar_collapsed: false,
            panel_open: true,
            active: "New chat".into(),
            news_count: 2,
            guide_open: false,
            open_tabs: Vec::new(),
            active_tab_id: SharedString::default(),
            tab_seq: 0,
            toast: None,
            initialized: false,
        }
    }
}

/// Default top nav matching upstream `AppShell`.
pub fn default_nav() -> Vec<ShellNavItem> {
    vec![
        ShellNavItem::new("New chat", "icons/square-pen.svg"),
        ShellNavItem::new("Folders", "icons/folder.svg"),
        ShellNavItem::new("Integrations", "icons/plug.svg"),
    ]
}

/// Default project names matching upstream `AppShell`.
pub fn default_projects() -> Vec<SharedString> {
    vec![
        "Q3 Campaign".into(),
        "Brand assets".into(),
        "Hiring".into(),
        "Research".into(),
    ]
}

fn first_grapheme_upper(text: &str) -> String {
    text.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

fn setup_cheer(pct: usize) -> &'static str {
    if pct >= 100 {
        "All done!"
    } else if pct >= 60 {
        "Almost there!"
    } else if pct > 0 {
        "Great start!"
    } else {
        "Let's go!"
    }
}

type NavigateCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Shared application shell (`AppShellInset` & `AppShellFlat`).
#[derive(IntoElement)]
pub struct AppShell {
    id: ElementId,
    layout: ShellLayout,
    active: SharedString,
    workspace: SharedString,
    user: ShellUser,
    nav: Option<Vec<ShellNavItem>>,
    groups: Vec<ShellGroup>,
    projects: Option<Vec<SharedString>>,
    chats: Vec<ShellChat>,
    rail: Vec<ShellRailItem>,
    back: Option<ShellBack>,
    side_cards: bool,
    setup_done_pct: usize,
    sidebar_width: f32,
    default_sidebar_collapsed: bool,
    panel_width: f32,
    default_panel_open: bool,
    header: Option<ShellHeader>,
    no_header: bool,
    work_area: Option<WorkAreaOptions>,
    plain_panel: Option<(SharedString, AnyElement)>,
    toast: Option<SharedString>,
    width: Option<Pixels>,
    height: Option<Pixels>,
    child: Option<AnyElement>,
    on_navigate: Option<NavigateCallback>,
}

impl AppShell {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            layout: ShellLayout::Inset,
            active: "New chat".into(),
            workspace: "Acme".into(),
            user: ShellUser::default(),
            nav: None,
            groups: Vec::new(),
            projects: None,
            chats: Vec::new(),
            rail: Vec::new(),
            back: None,
            side_cards: true,
            setup_done_pct: 13,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            default_sidebar_collapsed: false,
            panel_width: DEFAULT_PANEL_WIDTH,
            default_panel_open: true,
            header: None,
            no_header: false,
            work_area: None,
            plain_panel: None,
            toast: None,
            width: None,
            height: None,
            child: None,
            on_navigate: None,
        }
    }

    pub fn flat(id: impl Into<ElementId>) -> Self {
        Self::new(id).layout(ShellLayout::Flat)
    }

    pub fn layout(mut self, layout: ShellLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn active(mut self, active: impl Into<SharedString>) -> Self {
        self.active = active.into();
        self
    }

    pub fn workspace(mut self, workspace: impl Into<SharedString>) -> Self {
        self.workspace = workspace.into();
        self
    }

    pub fn user(mut self, user: ShellUser) -> Self {
        self.user = user;
        self
    }

    pub fn nav(mut self, nav: Vec<ShellNavItem>) -> Self {
        self.nav = Some(nav);
        self
    }

    pub fn groups(mut self, groups: Vec<ShellGroup>) -> Self {
        self.groups = groups;
        self
    }

    pub fn projects(mut self, projects: Vec<SharedString>) -> Self {
        self.projects = Some(projects);
        self
    }

    pub fn chats(mut self, chats: Vec<ShellChat>) -> Self {
        self.chats = chats;
        self
    }

    pub fn rail(mut self, rail: Vec<ShellRailItem>) -> Self {
        self.rail = rail;
        self
    }

    pub fn back(mut self, title: impl Into<SharedString>) -> Self {
        self.back = Some(ShellBack {
            title: title.into(),
        });
        self
    }

    pub fn side_cards(mut self, show: bool) -> Self {
        self.side_cards = show;
        self
    }

    pub fn setup_done_pct(mut self, pct: usize) -> Self {
        self.setup_done_pct = pct.min(100);
        self
    }

    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_width = width;
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.default_sidebar_collapsed = collapsed;
        self
    }

    pub fn panel_width(mut self, width: f32) -> Self {
        self.panel_width = width;
        self
    }

    pub fn default_panel_open(mut self, open: bool) -> Self {
        self.default_panel_open = open;
        self
    }

    pub fn header(mut self, header: ShellHeader) -> Self {
        self.header = Some(header);
        self.no_header = false;
        self
    }

    pub fn no_header(mut self) -> Self {
        self.header = None;
        self.no_header = true;
        self
    }

    pub fn work_area(mut self, work_area: WorkAreaOptions) -> Self {
        self.work_area = Some(work_area);
        self
    }

    pub fn panel(mut self, title: impl Into<SharedString>, content: impl IntoElement) -> Self {
        self.plain_panel = Some((title.into(), content.into_any_element()));
        self
    }

    pub fn toast(mut self, message: impl Into<SharedString>) -> Self {
        self.toast = Some(message.into());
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

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }

    pub fn on_navigate(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Standard demo content matching upstream `AppShellInsetDemo` / `AppShellFlatDemo`.
    pub fn demo_empty_page(layout: ShellLayout) -> AnyElement {
        let subtitle = match layout {
            ShellLayout::Inset => {
                "The shell brings both sidebars and the scroll container – put any screen inside."
            }
            ShellLayout::Flat => {
                "The flat shell brings both sidebars and the scroll container – put any screen inside."
            }
        };
        div()
            .size_full()
            .p(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                EmptyState::new("Your page goes here")
                    .text(subtitle)
                    .bare(true),
            )
            .into_any_element()
    }
}

impl RenderOnce for AppShell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = ShellLook::from_theme(theme);
        let font_family = theme.font_family.clone();
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ShellState::default());

        let has_work_area = self.work_area.is_some();
        let has_plain_panel = self.plain_panel.is_some();
        let has_right_panel = has_work_area || has_plain_panel;

        let initial_collapsed = self.default_sidebar_collapsed;
        let initial_panel_open = self.default_panel_open && has_right_panel;
        let initial_active = self.active.clone();

        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.sidebar_collapsed = initial_collapsed;
                st.panel_open = initial_panel_open;
                st.active = initial_active.clone();
                if let Some(wa) = &self.work_area {
                    if wa.tabs.is_empty() && wa.allow_new_tab {
                        st.open_tabs.push(OpenTab {
                            id: "new-1".into(),
                            title: "New tab".into(),
                            icon: Some("icons/globe.svg".into()),
                            count: None,
                            artifact: None,
                            from: None,
                            is_new_tab: true,
                            content: None,
                        });
                        st.tab_seq = 1;
                    } else {
                        for tab in &wa.tabs {
                            st.open_tabs.push(OpenTab {
                                id: tab.id.clone(),
                                title: tab.title.clone(),
                                icon: tab.icon.clone(),
                                count: tab.count,
                                artifact: tab.artifact.clone(),
                                from: tab.from.clone(),
                                is_new_tab: false,
                                content: tab.content.clone(),
                            });
                        }
                    }
                    st.active_tab_id = wa
                        .active_tab
                        .clone()
                        .or_else(|| st.open_tabs.first().map(|t| t.id.clone()))
                        .unwrap_or_default();
                }
            }
        });

        let snap = state.read(cx);
        let sidebar_collapsed = snap.sidebar_collapsed;
        let panel_open = snap.panel_open && has_right_panel;
        let current_active = snap.active.clone();
        let news_count = snap.news_count;
        let guide_open = snap.guide_open;
        let open_tabs = snap.open_tabs.clone();
        let active_tab_id = snap.active_tab_id.clone();
        let active_toast = self.toast.clone().or_else(|| snap.toast.clone());

        let is_flat = self.layout == ShellLayout::Flat;
        let effective_header = if self.no_header {
            None
        } else if self.header.is_some() {
            self.header
        } else if is_flat {
            Some(ShellHeader::default_flat(&current_active))
        } else {
            None
        };
        let has_header = effective_header.is_some();

        let nav_items = self.nav.unwrap_or_else(default_nav);
        let projects = if self.groups.is_empty() {
            self.projects.unwrap_or_else(default_projects)
        } else {
            self.projects.unwrap_or_default()
        };

        let on_nav = self.on_navigate.clone();
        let state_nav = state.clone();
        let navigate = Rc::new(
            move |label: SharedString, window: &mut Window, cx: &mut App| {
                state_nav.update(cx, |st, cx| {
                    st.active = label.clone();
                    cx.notify();
                });
                if let Some(cb) = &on_nav {
                    cb(&label, window, cx);
                }
            },
        );

        let state_toggle_side = state.clone();
        let toggle_sidebar = Rc::new(move |_: &mut Window, cx: &mut App| {
            state_toggle_side.update(cx, |st, cx| {
                st.sidebar_collapsed = !st.sidebar_collapsed;
                cx.notify();
            });
        });

        let state_toggle_panel = state.clone();
        let toggle_panel = Rc::new(move |_: &mut Window, cx: &mut App| {
            state_toggle_panel.update(cx, |st, cx| {
                st.panel_open = !st.panel_open;
                cx.notify();
            });
        });

        // --- Sidebar ---------------------------------------------------------
        let has_rail = !self.rail.is_empty();
        let side_w = if sidebar_collapsed {
            COLLAPSED_SIDEBAR_WIDTH
        } else {
            self.sidebar_width
        };

        let workspace_initial = first_grapheme_upper(&self.workspace);
        let logo_shadow = vec![
            ring_shadow(hsla(0., 0., 0., 0.08), 0.5),
            drop_shadow(1., 1., 0., hsla(0., 0., 0., 0.12)),
        ];

        let side_head = if sidebar_collapsed {
            let toggle = toggle_sidebar.clone();
            div()
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-side-expand")))
                        .size(px(28.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .hover(|s| s.bg(look.hover))
                        .on_click(move |_, window, cx| toggle(window, cx))
                        .child(
                            div()
                                .size(px(18.))
                                .rounded(px(5.))
                                .bg(look.logo_bg)
                                .shadow(logo_shadow.clone())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(workspace_initial.clone()),
                        ),
                )
                .into_any_element()
        } else if let Some(back) = &self.back {
            let nav_cb = navigate.clone();
            div()
                .h(px(28.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.))
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-back")))
                        .h(px(30.))
                        .pl(px(4.))
                        .pr(px(8.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(look.hover))
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .on_click(move |_, window, cx| nav_cb("Back to app".into(), window, cx))
                        .child(
                            svg()
                                .path("icons/arrow-left.svg")
                                .size(px(15.))
                                .text_color(look.muted),
                        )
                        .child(back.title.clone()),
                )
                .into_any_element()
        } else {
            let toggle = toggle_sidebar.clone();
            div()
                .h(px(28.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.))
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-ws")))
                        .h(px(30.))
                        .px(px(6.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(look.hover))
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .child(
                            div()
                                .size(px(18.))
                                .flex_none()
                                .rounded(px(5.))
                                .bg(look.logo_bg)
                                .shadow(logo_shadow.clone())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(workspace_initial.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(self.workspace.clone()),
                        )
                        .child(
                            svg()
                                .path("icons/chevron-down.svg")
                                .size(px(13.))
                                .text_color(look.muted),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-side-fold")))
                        .size(px(28.))
                        .flex_none()
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .hover(|s| s.bg(look.hover).text_color(look.ink))
                        .on_click(move |_, window, cx| toggle(window, cx))
                        .child(
                            svg()
                                .path("icons/panel-left.svg")
                                .size(px(15.))
                                .text_color(look.muted),
                        ),
                )
                .into_any_element()
        };

        let search_btn = if self.back.is_none() {
            Some(
                div()
                    .id(SharedString::from(format!("{id_str}-search")))
                    .mt(px(12.))
                    .h(px(30.))
                    .w_full()
                    .pl(px(8.))
                    .pr(if sidebar_collapsed { px(8.) } else { px(6.) })
                    .rounded(px(8.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .min_w_0()
                            .child(
                                svg()
                                    .path("icons/search.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            )
                            .when(!sidebar_collapsed, |el| {
                                el.child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(look.muted)
                                        .child("Search"),
                                )
                            }),
                    )
                    .when(!sidebar_collapsed, |el| {
                        el.child(Kbd::new().keys(["mod", "K"]))
                    }),
            )
        } else {
            None
        };

        let render_nav_row =
            |idx_key: (&'static str, usize), item: &ShellNavItem, active: &str, collapsed: bool| {
                let is_active = item.label.as_ref() == active;
                let nav_cb = navigate.clone();
                let lbl = item.label.clone();
                let hover_bg = look.hover;
                let select_bg = look.select;
                let ink = look.ink;
                let text = look.text;
                let muted = look.muted;
                let faint = look.faint;
                div()
                    .id((
                        SharedString::from(format!("{id_str}-{}", idx_key.0)),
                        idx_key.1,
                    ))
                    .h(px(30.))
                    .w_full()
                    .px(px(6.))
                    .rounded(px(8.))
                    .when(is_active, |s| s.bg(select_bg))
                    .when(!is_active, |s| s.hover(|h| h.bg(hover_bg)))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .when(collapsed, |s| s.justify_center())
                    .gap(px(8.))
                    .on_click(move |_, window, cx| nav_cb(lbl.clone(), window, cx))
                    .child(
                        svg()
                            .path(item.icon.clone())
                            .size(px(15.))
                            .text_color(if is_active { ink } else { muted }),
                    )
                    .when(!collapsed, |el| {
                        el.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .when(is_active, |s| s.font_weight(FontWeight::MEDIUM))
                                .text_color(if is_active { ink } else { text })
                                .child(item.label.clone()),
                        )
                        .when_some(item.count, |el, cnt| {
                            el.child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .text_color(faint)
                                    .child(cnt.to_string()),
                            )
                        })
                        .when_some(item.badge.clone(), |el, badge| {
                            el.child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .rounded(px(4.))
                                    .bg(look.chip)
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .text_color(muted)
                                    .child(badge),
                            )
                        })
                    })
            };

        let mut nav_col = div()
            .id(SharedString::from(format!("{id_str}-nav")))
            .mt(px(12.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        for (i, item) in nav_items.iter().enumerate() {
            nav_col = nav_col.child(render_nav_row(
                ("nav", i),
                item,
                &current_active,
                sidebar_collapsed,
            ));
        }

        for (gi, group) in self.groups.iter().enumerate() {
            let group_el = div()
                .mt(if gi == 0 && nav_items.is_empty() {
                    px(0.)
                } else {
                    px(14.)
                })
                .flex()
                .flex_col()
                .child(if sidebar_collapsed {
                    div()
                        .my(px(8.))
                        .mx(px(4.))
                        .h(px(1.))
                        .bg(look.line_strong)
                        .into_any_element()
                } else {
                    div()
                        .mb(px(4.))
                        .px(px(6.))
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .child(group.label.clone())
                        .into_any_element()
                })
                .children(group.items.iter().enumerate().map(|(ii, item)| {
                    render_nav_row(
                        ("grp", gi * 100 + ii),
                        item,
                        &current_active,
                        sidebar_collapsed,
                    )
                }));
            nav_col = nav_col.child(group_el);
        }

        if !projects.is_empty() {
            let proj_el = div()
                .mt(px(16.))
                .flex()
                .flex_col()
                .child(if sidebar_collapsed {
                    div()
                        .my(px(6.))
                        .mx(px(4.))
                        .h(px(1.))
                        .bg(look.line_strong)
                        .into_any_element()
                } else {
                    div()
                        .mb(px(4.))
                        .px(px(6.))
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .child("Projects")
                        .into_any_element()
                })
                .children(projects.iter().enumerate().map(|(i, proj)| {
                    let item = ShellNavItem::new(proj.clone(), "icons/folder.svg");
                    render_nav_row(("proj", i), &item, &current_active, sidebar_collapsed)
                }));
            nav_col = nav_col.child(proj_el);
        }

        if !self.chats.is_empty() && !sidebar_collapsed {
            let pinned: Vec<_> = self.chats.iter().filter(|c| c.pinned).collect();
            let regular: Vec<_> = self.chats.iter().filter(|c| !c.pinned).collect();
            for (sec_idx, (heading, list)) in [("Pinned", pinned), ("Chats", regular)]
                .into_iter()
                .enumerate()
            {
                if list.is_empty() {
                    continue;
                }
                nav_col = nav_col.child(
                    div()
                        .mt(px(16.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .mb(px(4.))
                                .px(px(6.))
                                .text_size(px(12.5))
                                .line_height(px(16.))
                                .text_color(look.faint)
                                .child(heading),
                        )
                        .children(list.into_iter().enumerate().map(|(ci, chat)| {
                            let is_active = chat.title.as_ref() == current_active.as_ref();
                            let nav_cb = navigate.clone();
                            let title = chat.title.clone();
                            div()
                                .id((SharedString::from(format!("{id_str}-chat-{sec_idx}")), ci))
                                .h(px(30.))
                                .px(px(6.))
                                .rounded(px(8.))
                                .when(is_active, |s| s.bg(look.select))
                                .when(!is_active, |s| s.hover(|h| h.bg(look.hover)))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .on_click(move |_, window, cx| nav_cb(title.clone(), window, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(13.))
                                        .when(is_active || chat.unread, |s| {
                                            s.font_weight(FontWeight::MEDIUM)
                                        })
                                        .text_color(if is_active || chat.unread {
                                            look.ink
                                        } else {
                                            look.text
                                        })
                                        .child(chat.title.clone()),
                                )
                                .when(chat.unread, |el| {
                                    el.child(
                                        div()
                                            .size(px(6.))
                                            .flex_none()
                                            .rounded(px(999.))
                                            .bg(look.accent),
                                    )
                                })
                        })),
                );
            }
        }

        // --- Sidebar footer: What's new + Getting started + User -------------
        let mut foot = div().flex_none().pt(px(8.)).flex().flex_col().gap(px(8.));

        let show_cards = !sidebar_collapsed && self.back.is_none() && self.side_cards;
        if show_cards && news_count > 0 {
            let state_dismiss = state.clone();
            let news_title = if news_count > 1 {
                "Shared folders"
            } else {
                "Scheduled chats"
            };
            foot = foot.child(
                div()
                    .relative()
                    .when(news_count > 1, |s| s.pt(px(28.)))
                    .when(news_count > 1, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(10.))
                                .right(px(10.))
                                .h(px(44.))
                                .pt(px(8.))
                                .px(px(9.))
                                .rounded(px(12.))
                                .bg(look.card)
                                .shadow(look.card_shadow.clone())
                                .flex()
                                .items_start()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(px(15.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.faint)
                                        .child(format!("New in {}", self.workspace)),
                                )
                                .child(
                                    svg()
                                        .path("icons/x.svg")
                                        .size(px(12.))
                                        .text_color(look.faint),
                                ),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .rounded(px(12.))
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .pt(px(10.))
                                    .px(px(10.))
                                    .pb(px(10.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .line_height(px(15.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.accent)
                                                    .child(format!("New in {}", self.workspace)),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "{id_str}-news-x"
                                                    )))
                                                    .size(px(18.))
                                                    .rounded(px(6.))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_color(look.faint)
                                                    .cursor(CursorStyle::PointingHand)
                                                    .hover(|s| {
                                                        s.bg(look.hover).text_color(look.ink)
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        state_dismiss.update(cx, |st, cx| {
                                                            st.news_count =
                                                                st.news_count.saturating_sub(1);
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(
                                                        svg()
                                                            .path("icons/x.svg")
                                                            .size(px(12.))
                                                            .text_color(look.faint),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(news_title),
                                    ),
                            )
                            .child(
                                div()
                                    .h(px(34.))
                                    .px(px(10.))
                                    .border_t_1()
                                    .border_color(look.line_soft)
                                    .hover(|s| s.bg(look.subtle))
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(12.5))
                                    .text_color(look.muted)
                                    .child("Full changelog")
                                    .child(
                                        svg()
                                            .path("icons/chevron-right.svg")
                                            .size(px(13.))
                                            .text_color(look.faint),
                                    ),
                            ),
                    ),
            );
        }

        if show_cards {
            let state_guide = state.clone();
            let pct = self.setup_done_pct;
            let bar_frac = (pct.max(4) as f32) / 100.;
            foot = foot.child(
                div()
                    .id(SharedString::from(format!("{id_str}-guide")))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .cursor(CursorStyle::PointingHand)
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .on_click(move |_, _, cx| {
                        state_guide.update(cx, |st, cx| {
                            st.guide_open = !st.guide_open;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Getting started")
                            .child(
                                svg()
                                    .path(if guide_open {
                                        "icons/chevron-down.svg"
                                    } else {
                                        "icons/chevron-right.svg"
                                    })
                                    .size(px(13.))
                                    .text_color(look.faint),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(look.muted)
                            .child(format!("{pct}% done · "))
                            .child(div().text_color(look.accent).child(setup_cheer(pct))),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .h(px(4.))
                            .w_full()
                            .rounded(px(2.))
                            .bg(look.tray)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui_kit::relative(bar_frac))
                                    .min_w(px(6.))
                                    .rounded(px(2.))
                                    .bg(look.accent),
                            ),
                    ),
            );
        }

        let user_initials = self.user.initials();
        let user_btn = div()
            .id(SharedString::from(format!("{id_str}-user")))
            .h(px(34.))
            .px(px(6.))
            .rounded(px(8.))
            .hover(|s| s.bg(look.hover))
            .cursor(CursorStyle::PointingHand)
            .flex()
            .items_center()
            .when(sidebar_collapsed, |s| s.justify_center())
            .gap(px(7.))
            .child(
                div()
                    .size(px(21.))
                    .flex_none()
                    .rounded(px(999.))
                    .bg(look.accent_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.accent)
                    .child(user_initials.clone()),
            )
            .when(!sidebar_collapsed, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(self.user.name.clone()),
                )
                .child(
                    svg()
                        .path("icons/chevron-down.svg")
                        .size(px(13.))
                        .text_color(look.faint),
                )
            });

        if !has_rail {
            foot = foot.child(user_btn);
        }

        let sidebar_col = div()
            .w(px(side_w))
            .flex_none()
            .h_full()
            .pt(if has_header { px(2.) } else { px(10.) })
            .pb(px(8.))
            .pl(px(10.))
            .pr(px(8.))
            .flex()
            .flex_col()
            .when(!has_header, |el| el.child(side_head))
            .when_some(search_btn, |el, s| el.child(s))
            .child(nav_col)
            .child(foot);

        let left_rail = if has_rail {
            Some(
                div()
                    .w(px(RAIL_WIDTH))
                    .flex_none()
                    .h_full()
                    .py(px(10.))
                    .border_r_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .mb(px(6.))
                                    .size(px(26.))
                                    .rounded(px(7.))
                                    .bg(look.logo_bg)
                                    .shadow(logo_shadow.clone())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(workspace_initial.clone()),
                            )
                            .children(self.rail.iter().enumerate().map(|(ri, item)| {
                                let nav_cb = navigate.clone();
                                let lbl = item.label.clone();
                                div()
                                    .id((SharedString::from(format!("{id_str}-rail")), ri))
                                    .relative()
                                    .size(px(34.))
                                    .rounded(px(8.))
                                    .when(item.active, |s| s.bg(look.select))
                                    .when(!item.active, |s| s.hover(|h| h.bg(look.hover)))
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(move |_, window, cx| nav_cb(lbl.clone(), window, cx))
                                    .child(svg().path(item.icon.clone()).size(px(16.)).text_color(
                                        if item.active { look.ink } else { look.muted },
                                    ))
                            })),
                    )
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(px(999.))
                            .bg(look.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.accent)
                            .child(user_initials),
                    ),
            )
        } else {
            None
        };

        // --- Right WorkArea / Plain Panel ------------------------------------
        let right_panel_el: Option<AnyElement> = if panel_open {
            if let Some(wa) = self.work_area {
                let st_sel = state.clone();
                let on_select = Rc::new(move |tid: SharedString, _: &mut Window, cx: &mut App| {
                    st_sel.update(cx, |st, cx| {
                        st.active_tab_id = tid;
                        cx.notify();
                    });
                });

                let st_cls = state.clone();
                let on_close = Rc::new(move |tid: SharedString, _: &mut Window, cx: &mut App| {
                    st_cls.update(cx, |st, cx| {
                        if let Some(pos) = st.open_tabs.iter().position(|t| t.id == tid) {
                            st.open_tabs.remove(pos);
                            if st.active_tab_id == tid {
                                st.active_tab_id = st
                                    .open_tabs
                                    .get(pos.saturating_sub(1))
                                    .or_else(|| st.open_tabs.first())
                                    .map(|t| t.id.clone())
                                    .unwrap_or_default();
                            }
                            if st.open_tabs.is_empty() {
                                st.panel_open = false;
                            }
                            cx.notify();
                        }
                    });
                });

                let st_new = state.clone();
                let on_new = Rc::new(move |_: &mut Window, cx: &mut App| {
                    st_new.update(cx, |st, cx| {
                        st.tab_seq += 1;
                        let id: SharedString = format!("new-{}", st.tab_seq).into();
                        st.open_tabs.push(OpenTab {
                            id: id.clone(),
                            title: "New tab".into(),
                            icon: Some("icons/globe.svg".into()),
                            count: None,
                            artifact: None,
                            from: None,
                            is_new_tab: true,
                            content: None,
                        });
                        st.active_tab_id = id;
                        cx.notify();
                    });
                });

                let st_tool = state.clone();
                let on_open_tool =
                    Rc::new(move |tool_id: SharedString, _: &mut Window, cx: &mut App| {
                        st_tool.update(cx, |st, cx| {
                            st.toast = Some(format!("Opened {tool_id}").into());
                            cx.notify();
                        });
                    });

                let st_src = state.clone();
                let on_open_source =
                    Rc::new(move |src: WorkspaceSource, _: &mut Window, cx: &mut App| {
                        st_src.update(cx, |st, cx| {
                            if let Some(art_name) = src.artifact {
                                if let Some(tab) =
                                    st.open_tabs.iter_mut().find(|t| t.id == st.active_tab_id)
                                {
                                    tab.title = art_name.clone();
                                    tab.artifact = Some(art_name);
                                    tab.from = Some(src.source);
                                    tab.icon = None;
                                    tab.is_new_tab = false;
                                }
                            } else {
                                st.toast = Some(format!("Opened {}", src.title).into());
                            }
                            cx.notify();
                        });
                    });

                let head = render_work_area_head(
                    &id_str,
                    &open_tabs,
                    &active_tab_id,
                    wa.allow_new_tab,
                    &look,
                    on_select,
                    on_close,
                    on_new,
                    toggle_panel.clone(),
                );

                let active_tab = open_tabs
                    .iter()
                    .find(|t| t.id == active_tab_id)
                    .or_else(|| open_tabs.first());

                let body_content: AnyElement = if let Some(tab) = active_tab {
                    if let Some(custom) = &tab.content {
                        custom(window, cx)
                    } else if let Some(art_name) = &tab.artifact {
                        if let Some(art) = wa.artifacts.get(art_name) {
                            render_artifact_body(art_name, tab.from.as_deref(), art, &look, cx)
                        } else {
                            EmptyState::new(art_name.clone())
                                .text("Artifact preview unavailable")
                                .bare(true)
                                .into_any_element()
                        }
                    } else if let Some(cfg) = &wa.new_tab {
                        render_new_tab_body(&id_str, cfg, &look, on_open_tool, on_open_source)
                    } else {
                        div().into_any_element()
                    }
                } else {
                    div().into_any_element()
                };

                let panel_w = if is_flat {
                    self.panel_width
                } else {
                    self.panel_width - 1.5 * FRAME_GAP
                };

                Some(
                    div()
                        .w(px(panel_w))
                        .flex_none()
                        .h_full()
                        .when(!is_flat, |s| {
                            s.my(px(FRAME_GAP))
                                .mr(px(FRAME_GAP))
                                .ml(px(FRAME_GAP * 0.5))
                                .rounded(px(PANEL_RADIUS))
                                .border_1()
                                .border_color(look.line)
                        })
                        .bg(look.ws_tray)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(head)
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-ws-body")))
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .pt(px(16.))
                                .px(px(14.))
                                .pb(px(14.))
                                .rounded_t(px(10.))
                                .bg(look.card)
                                .border_t_1()
                                .border_color(look.line)
                                .child(body_content),
                        )
                        .into_any_element(),
                )
            } else if let Some((panel_title, panel_body)) = self.plain_panel {
                let toggle = toggle_panel.clone();
                let panel_w = if is_flat {
                    self.panel_width
                } else {
                    self.panel_width - 1.5 * FRAME_GAP
                };
                Some(
                    div()
                        .w(px(panel_w))
                        .flex_none()
                        .h_full()
                        .when(!is_flat, |s| {
                            s.my(px(FRAME_GAP))
                                .mr(px(FRAME_GAP))
                                .ml(px(FRAME_GAP * 0.5))
                                .rounded(px(PANEL_RADIUS))
                                .border_1()
                                .border_color(look.line)
                        })
                        .bg(look.panel)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .h(px(HEAD_HEIGHT))
                                .px(px(12.))
                                .flex_none()
                                .border_b_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(panel_title),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_str}-panel-fold")))
                                        .size(px(28.))
                                        .rounded(px(8.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(look.muted)
                                        .cursor(CursorStyle::PointingHand)
                                        .hover(|s| s.bg(look.hover).text_color(look.ink))
                                        .on_click(move |_, window, cx| toggle(window, cx))
                                        .child(
                                            svg()
                                                .path("icons/panel-right.svg")
                                                .size(px(15.))
                                                .text_color(look.muted),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-panel-body")))
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(12.))
                                .child(panel_body),
                        )
                        .into_any_element(),
                )
            } else {
                None
            }
        } else {
            None
        };

        // --- Main Content Panel ----------------------------------------------
        let main_content = self
            .child
            .unwrap_or_else(|| Self::demo_empty_page(self.layout));

        let open_panel_btn = if has_right_panel && !panel_open {
            let toggle = toggle_panel.clone();
            Some(
                div()
                    .id(SharedString::from(format!("{id_str}-panel-open")))
                    .absolute()
                    .top(px(10.))
                    .right(px(10.))
                    .size(px(28.))
                    .rounded(px(8.))
                    .bg(look.panel)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(look.muted)
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.hover).text_color(look.ink))
                    .on_click(move |_, window, cx| toggle(window, cx))
                    .child(
                        svg()
                            .path("icons/panel-right.svg")
                            .size(px(15.))
                            .text_color(look.muted),
                    ),
            )
        } else {
            None
        };

        let main_panel = div()
            .id(SharedString::from(format!("{id_str}-main")))
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(look.panel)
            .overflow_y_scroll()
            .when(!is_flat, |s| {
                s.mt(if has_header { px(0.) } else { px(FRAME_GAP) })
                    .mb(px(FRAME_GAP))
                    .mr(if panel_open { px(0.) } else { px(FRAME_GAP) })
                    .border_1()
                    .border_color(look.line)
                    .rounded(px(PANEL_RADIUS))
            })
            .when(is_flat, |s| {
                s.border_l_1()
                    .border_color(look.line)
                    .when(panel_open, |s| s.border_r_1().border_color(look.line))
            })
            .child(main_content)
            .when_some(open_panel_btn, |el, btn| el.child(btn));

        // --- Full-width Header (Flat or explicit header) ---------------------
        let body_row = if let Some(hdr) = effective_header {
            let toggle = toggle_sidebar.clone();
            let bar_side = div()
                .w(px(if has_rail {
                    side_w + RAIL_WIDTH
                } else {
                    side_w
                }))
                .flex_none()
                .h(px(HEAD_HEIGHT))
                .px(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .h(px(30.))
                        .px(px(6.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(look.hover))
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .size(px(18.))
                                .rounded(px(5.))
                                .bg(look.logo_bg)
                                .shadow(logo_shadow)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(workspace_initial),
                        )
                        .when(!sidebar_collapsed, |el| {
                            el.child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(self.workspace.clone()),
                            )
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            )
                        }),
                )
                .when(!sidebar_collapsed, |el| {
                    el.child(
                        div()
                            .id(SharedString::from(format!("{id_str}-hdr-fold")))
                            .size(px(28.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(look.muted)
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover).text_color(look.ink))
                            .on_click(move |_, window, cx| toggle(window, cx))
                            .child(
                                svg()
                                    .path("icons/panel-left.svg")
                                    .size(px(15.))
                                    .text_color(look.muted),
                            ),
                    )
                });

            let bar_main = div()
                .flex_1()
                .min_w_0()
                .h(px(HEAD_HEIGHT))
                .pl(px(18.))
                .pr(px(12.))
                .when(is_flat, |s| {
                    s.bg(look.panel)
                        .border_l_1()
                        .border_b_1()
                        .border_color(look.line)
                        .when(panel_open, |s| s.border_r_1().border_color(look.line))
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(hdr.title)
                        .when_some(hdr.subtitle, |el, sub| {
                            el.child(div().text_color(look.faint).child("/"))
                                .child(div().text_color(look.muted).child(sub))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .children(hdr.actions)
                        .when(hdr.default_actions, |el| {
                            el.child(
                                div()
                                    .size(px(28.))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(look.muted)
                                    .hover(|s| s.bg(look.hover).text_color(look.ink))
                                    .cursor(CursorStyle::PointingHand)
                                    .child(
                                        svg()
                                            .path("icons/share.svg")
                                            .size(px(15.))
                                            .text_color(look.muted),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(28.))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(look.muted)
                                    .hover(|s| s.bg(look.hover).text_color(look.ink))
                                    .cursor(CursorStyle::PointingHand)
                                    .child(
                                        svg()
                                            .path("icons/ellipsis.svg")
                                            .size(px(15.))
                                            .text_color(look.muted),
                                    ),
                            )
                        }),
                );

            // In Flat + WorkArea, WorkArea spans full height on the right while
            // header spans sidebar + main (matching `.ui-as-app[data-header] > .ui-as-panel[data-ws] { grid-area: 1 / 3 / 3 / 4 }`).
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(div().flex().flex_row().child(bar_side).child(bar_main))
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_row()
                                .when_some(left_rail, |el, r| el.child(r))
                                .when(self.sidebar_width > 0., |el| el.child(sidebar_col))
                                .child(main_panel),
                        ),
                )
                .when_some(right_panel_el, |el, p| el.child(p))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .when_some(left_rail, |el, r| el.child(r))
                .when(self.sidebar_width > 0., |el| el.child(sidebar_col))
                .child(main_panel)
                .when_some(right_panel_el, |el, p| el.child(p))
                .into_any_element()
        };

        div()
            .relative()
            .when_some(self.width, |s, w| s.w(w))
            .when(self.width.is_none(), |s| s.w_full())
            .when_some(self.height, |s, h| s.h(h))
            .when(self.height.is_none(), |s| s.h_full())
            .bg(look.page)
            .font_family(font_family)
            .text_size(px(13.))
            .text_color(look.ink)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(body_row)
            .when_some(active_toast, |el, msg| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(20.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(36.))
                                .pl(px(12.))
                                .pr(px(14.))
                                .rounded(px(999.))
                                .bg(look.ink)
                                .text_color(look.on_ink)
                                .shadow(vec![drop_shadow(10., 24., -8., hsla(0., 0., 0., 0.35))])
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(13.))
                                .child(
                                    svg()
                                        .path("icons/check.svg")
                                        .size(px(14.))
                                        .text_color(look.on_ink),
                                )
                                .child(msg),
                        ),
                )
            })
    }
}
