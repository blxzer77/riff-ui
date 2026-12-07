//! riff-uiux `AppDirectory`: searchable, filterable SaaS integrations
//! directory with category sidebar, responsive 3/2/1-column card grid,
//! verified badges, connect/disconnect flow, and "Discover more" tile.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, Window, canvas, deferred, div, font, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, hex, tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{Look, MEDIUM_BP, NARROW_BP};

/// Built-in sidebar category icon kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryIcon {
    Essentials,
    All,
    Analytics,
    Automation,
    Billing,
    Communication,
    Crm,
    Design,
    Development,
    Docs,
    Product,
    Scheduling,
    Storage,
}

/// Sidebar category entry in [`AppDirectory`].
#[derive(Clone, Debug)]
pub struct AppCategory {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: CategoryIcon,
}

impl AppCategory {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: CategoryIcon,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon,
        }
    }
}

/// Built-in brand mark rendered inside an app's icon tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppBrandMark {
    Slack,
    Notion,
    Linear,
    Figma,
    GitHub,
    Stripe,
    Zapier,
    HubSpot,
    Zoom,
    Discord,
    Calendly,
    GoogleCalendar,
    Make,
    Mixpanel,
    GoogleAnalytics,
    Paddle,
    Dropbox,
    GoogleDrive,
    Typeform,
    Jira,
    Intercom,
    Airtable,
    Initial,
}

/// One integration card entry in [`AppDirectory`].
#[derive(Clone, Debug)]
pub struct AppEntry {
    pub id: SharedString,
    pub name: SharedString,
    pub vendor: Option<SharedString>,
    pub description: SharedString,
    pub categories: Vec<SharedString>,
    pub mark: AppBrandMark,
    pub tile: Option<Hsla>,
    pub essential: bool,
    pub connected: bool,
}

impl AppEntry {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            vendor: None,
            description: description.into(),
            categories: Vec::new(),
            mark: AppBrandMark::Initial,
            tile: None,
            essential: false,
            connected: false,
        }
    }

    pub fn vendor(mut self, vendor: impl Into<SharedString>) -> Self {
        self.vendor = Some(vendor.into());
        self
    }

    pub fn categories(mut self, cats: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.categories = cats.into_iter().map(Into::into).collect();
        self
    }

    pub fn mark(mut self, mark: AppBrandMark) -> Self {
        self.mark = mark;
        self
    }

    pub fn tile(mut self, color: Hsla) -> Self {
        self.tile = Some(color);
        self
    }

    pub fn essential(mut self, yes: bool) -> Self {
        self.essential = yes;
        self
    }

    pub fn connected(mut self, yes: bool) -> Self {
        self.connected = yes;
        self
    }
}

/// Connection filter status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectoryFilter {
    #[default]
    All,
    Connected,
    Available,
}

impl DirectoryFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Connected, Self::Available];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All apps",
            Self::Connected => "Connected",
            Self::Available => "Not connected",
        }
    }
}

/// Built-in 13 categories matching riff-uiux.
pub fn default_categories() -> Vec<AppCategory> {
    vec![
        AppCategory::new("essentials", "Essentials", CategoryIcon::Essentials),
        AppCategory::new("all", "All apps", CategoryIcon::All),
        AppCategory::new("analytics", "Analytics", CategoryIcon::Analytics),
        AppCategory::new("automation", "Automation", CategoryIcon::Automation),
        AppCategory::new("billing", "Billing", CategoryIcon::Billing),
        AppCategory::new(
            "communication",
            "Communication",
            CategoryIcon::Communication,
        ),
        AppCategory::new("crm", "CRM", CategoryIcon::Crm),
        AppCategory::new("design", "Design", CategoryIcon::Design),
        AppCategory::new("development", "Development", CategoryIcon::Development),
        AppCategory::new("docs", "Docs", CategoryIcon::Docs),
        AppCategory::new("product", "Product", CategoryIcon::Product),
        AppCategory::new("scheduling", "Scheduling", CategoryIcon::Scheduling),
        AppCategory::new("storage", "Storage", CategoryIcon::Storage),
    ]
}

/// Built-in 22 SaaS apps matching riff-uiux.
pub fn default_apps() -> Vec<AppEntry> {
    vec![
        AppEntry::new(
            "slack",
            "Slack",
            "Get alerts in your channels and act on them without leaving the conversation.",
        )
        .vendor("Slack")
        .categories(["communication"])
        .mark(AppBrandMark::Slack)
        .essential(true)
        .connected(true),
        AppEntry::new(
            "notion",
            "Notion",
            "Turn records into pages and keep project docs in sync both ways.",
        )
        .vendor("Notion")
        .categories(["docs"])
        .mark(AppBrandMark::Notion)
        .essential(true),
        AppEntry::new(
            "linear",
            "Linear",
            "Create issues from customer feedback and track them to release.",
        )
        .vendor("Linear")
        .categories(["product"])
        .mark(AppBrandMark::Linear)
        .tile(hex(0x5e6ad2))
        .essential(true),
        AppEntry::new(
            "figma",
            "Figma",
            "Preview designs inline and link frames to the work they belong to.",
        )
        .vendor("Figma")
        .categories(["design"])
        .mark(AppBrandMark::Figma)
        .essential(true),
        AppEntry::new(
            "github",
            "GitHub",
            "Link pull requests and see deploy status next to every task.",
        )
        .vendor("GitHub")
        .categories(["development"])
        .mark(AppBrandMark::GitHub)
        .tile(hex(0x171717))
        .essential(true),
        AppEntry::new(
            "stripe",
            "Stripe",
            "Sync customers, invoices and subscriptions in real time.",
        )
        .vendor("Stripe")
        .categories(["billing"])
        .mark(AppBrandMark::Stripe)
        .tile(hex(0x635bff))
        .essential(true),
        AppEntry::new(
            "zapier",
            "Zapier",
            "Connect 6,000 apps with no-code workflows and triggers.",
        )
        .vendor("Zapier")
        .categories(["automation"])
        .mark(AppBrandMark::Zapier)
        .tile(hex(0xff4f00))
        .essential(true),
        AppEntry::new(
            "hubspot",
            "HubSpot",
            "Keep contacts, companies and deals matched across both tools.",
        )
        .vendor("HubSpot")
        .categories(["crm"])
        .mark(AppBrandMark::HubSpot)
        .essential(true),
        AppEntry::new(
            "zoom",
            "Zoom",
            "Start meetings from any record and save the recording link.",
        )
        .vendor("Zoom")
        .categories(["communication", "scheduling"])
        .mark(AppBrandMark::Zoom)
        .tile(hex(0x0b5cff)),
        AppEntry::new(
            "discord",
            "Discord",
            "Post updates to community channels when something ships.",
        )
        .vendor("Discord")
        .categories(["communication"])
        .mark(AppBrandMark::Discord)
        .tile(hex(0x5865f2)),
        AppEntry::new(
            "calendly",
            "Calendly",
            "Log booked meetings and the answers people gave when booking.",
        )
        .vendor("Calendly")
        .categories(["scheduling"])
        .mark(AppBrandMark::Calendly)
        .tile(hex(0x006bff)),
        AppEntry::new(
            "google-calendar",
            "Google Calendar",
            "See upcoming meetings with every contact in one timeline.",
        )
        .vendor("Google")
        .categories(["scheduling"])
        .mark(AppBrandMark::GoogleCalendar),
        AppEntry::new(
            "make",
            "Make",
            "Build visual multi-step automations with branches and filters.",
        )
        .vendor("Make")
        .categories(["automation"])
        .mark(AppBrandMark::Make)
        .tile(hex(0x6d00cc)),
        AppEntry::new(
            "mixpanel",
            "Mixpanel",
            "Send product events and build reports from real usage.",
        )
        .vendor("Mixpanel")
        .categories(["analytics"])
        .mark(AppBrandMark::Mixpanel)
        .tile(hex(0x7856ff)),
        AppEntry::new(
            "google-analytics",
            "Google Analytics",
            "Attribute signups to the campaigns and pages that brought them.",
        )
        .vendor("Google")
        .categories(["analytics"])
        .mark(AppBrandMark::GoogleAnalytics),
        AppEntry::new(
            "paddle",
            "Paddle",
            "Handle checkout, tax and subscriptions as merchant of record.",
        )
        .vendor("Paddle")
        .categories(["billing"])
        .mark(AppBrandMark::Paddle)
        .tile(hex(0xfddd35)),
        AppEntry::new(
            "dropbox",
            "Dropbox",
            "Attach files from Dropbox and keep shared folders linked.",
        )
        .vendor("Dropbox")
        .categories(["storage"])
        .mark(AppBrandMark::Dropbox),
        AppEntry::new(
            "google-drive",
            "Google Drive",
            "Pick files from Drive and preview them without downloading.",
        )
        .vendor("Google")
        .categories(["storage", "docs"])
        .mark(AppBrandMark::GoogleDrive),
        AppEntry::new(
            "typeform",
            "Typeform",
            "Create records from form answers the moment they come in.",
        )
        .vendor("Typeform")
        .categories(["product"])
        .mark(AppBrandMark::Typeform)
        .tile(hex(0x262627)),
        AppEntry::new(
            "jira",
            "Jira",
            "Sync issues, statuses and assignees with your Jira projects.",
        )
        .vendor("Atlassian")
        .categories(["product", "development"])
        .mark(AppBrandMark::Jira),
        AppEntry::new(
            "intercom",
            "Intercom",
            "See conversations next to the customer and reply from one place.",
        )
        .vendor("Intercom")
        .categories(["communication", "crm"])
        .mark(AppBrandMark::Intercom)
        .tile(hex(0x1f8ded)),
        AppEntry::new(
            "airtable",
            "Airtable",
            "Mirror bases as tables and keep fields in sync automatically.",
        )
        .vendor("Airtable")
        .categories(["storage"])
        .mark(AppBrandMark::Airtable),
    ]
}

type ToggleCb = Arc<dyn Fn(&AppEntry, bool, &mut Window, &mut App)>;

pub(crate) fn matches_category(app: &AppEntry, cat_id: &str) -> bool {
    match cat_id {
        "all" => true,
        "essentials" => app.essential,
        other => app.categories.iter().any(|c| c.as_ref() == other),
    }
}

pub(crate) fn filter_apps<'a>(
    apps: &'a [AppEntry],
    query: &str,
    category: &str,
    filter: DirectoryFilter,
    connected: &BTreeSet<String>,
) -> Vec<&'a AppEntry> {
    let q = query.trim().to_lowercase();
    apps.iter()
        .filter(|app| {
            if !q.is_empty() {
                let hay = format!(
                    "{} {} {}",
                    app.name,
                    app.vendor.as_deref().unwrap_or(""),
                    app.description
                )
                .to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            } else if !matches_category(app, category) {
                return false;
            }
            let is_on = connected.contains(app.id.as_ref());
            match filter {
                DirectoryFilter::All => true,
                DirectoryFilter::Connected => is_on,
                DirectoryFilter::Available => !is_on,
            }
        })
        .collect()
}

struct DirectoryState {
    connected: BTreeSet<String>,
    category: SharedString,
    filter: DirectoryFilter,
    filter_open: bool,
    hovered_connect: Option<String>,
    root_width: Cell<Pixels>,
    search_input: Entity<InputState>,
    _sub: Subscription,
}

/// Interactive SaaS integrations directory with search, filter menu, category
/// sidebar, responsive card grid, and connect/disconnect actions.
#[derive(IntoElement)]
pub struct AppDirectory {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    apps: Vec<AppEntry>,
    categories: Vec<AppCategory>,
    on_toggle: Option<ToggleCb>,
}

impl AppDirectory {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Integrations".into(),
            subtitle: "Connect the tools your team already works in.".into(),
            apps: default_apps(),
            categories: default_categories(),
            on_toggle: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    pub fn apps(mut self, apps: impl IntoIterator<Item = AppEntry>) -> Self {
        self.apps = apps.into_iter().collect();
        self
    }

    pub fn categories(mut self, cats: impl IntoIterator<Item = AppCategory>) -> Self {
        self.categories = cats.into_iter().collect();
        self
    }

    pub fn on_toggle(
        mut self,
        cb: impl Fn(&AppEntry, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Arc::new(cb));
        self
    }
}

fn stroke_rect(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    pt: &impl Fn(f32, f32) -> gpui_kit::Point<Pixels>,
    col: Hsla,
    window: &mut Window,
) {
    let mut pb = PathBuilder::stroke(px(1.2));
    pb.move_to(pt(x, y));
    pb.line_to(pt(x + w, y));
    pb.line_to(pt(x + w, y + h));
    pb.line_to(pt(x, y + h));
    pb.line_to(pt(x, y));
    if let Ok(p) = pb.build() {
        window.paint_path(p, col);
    }
}

fn stroke_circle(
    cx: f32,
    cy: f32,
    r: f32,
    pt: &impl Fn(f32, f32) -> gpui_kit::Point<Pixels>,
    col: Hsla,
    window: &mut Window,
) {
    let mut pb = PathBuilder::stroke(px(1.2));
    let steps = 16;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let p = pt(cx + a.cos() * r, cy + a.sin() * r);
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    if let Ok(p) = pb.build() {
        window.paint_path(p, col);
    }
}

fn fill_circle(
    cx: f32,
    cy: f32,
    r: f32,
    pt: &impl Fn(f32, f32) -> gpui_kit::Point<Pixels>,
    col: Hsla,
    window: &mut Window,
) {
    let mut pb = PathBuilder::fill();
    let steps = 14;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let p = pt(cx + a.cos() * r, cy + a.sin() * r);
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    if let Ok(p) = pb.build() {
        window.paint_path(p, col);
    }
}

fn category_icon_el(kind: CategoryIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let seg = |x0: f32, y0: f32, x1: f32, y1: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.25));
                        pb.move_to(pt(x0, y0));
                        pb.line_to(pt(x1, y1));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    match kind {
                        CategoryIcon::Essentials => {
                            let mut pb = PathBuilder::stroke(px(1.2));
                            let pts = [
                                (8.0, 1.8),
                                (9.9, 5.7),
                                (14.2, 6.3),
                                (11.1, 9.3),
                                (11.8, 13.6),
                                (8.0, 11.6),
                                (4.2, 13.6),
                                (4.9, 9.3),
                                (1.8, 6.3),
                                (6.1, 5.7),
                                (8.0, 1.8),
                            ];
                            for (i, (x, y)) in pts.into_iter().enumerate() {
                                if i == 0 {
                                    pb.move_to(pt(x, y));
                                } else {
                                    pb.line_to(pt(x, y));
                                }
                            }
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        CategoryIcon::All => {
                            stroke_rect(2.5, 2.5, 4.0, 4.0, &pt, color, window);
                            stroke_rect(9.5, 2.5, 4.0, 4.0, &pt, color, window);
                            stroke_rect(2.5, 9.5, 4.0, 4.0, &pt, color, window);
                            stroke_rect(9.5, 9.5, 4.0, 4.0, &pt, color, window);
                        }
                        CategoryIcon::Analytics => {
                            stroke_rect(2.5, 2.5, 11.0, 11.0, &pt, color, window);
                            seg(5.5, 10.5, 5.5, 8.5, window);
                            seg(8.0, 10.5, 8.0, 5.5, window);
                            seg(10.5, 10.5, 10.5, 7.0, window);
                        }
                        CategoryIcon::Automation => {
                            let mut pb = PathBuilder::stroke(px(1.25));
                            pb.move_to(pt(9.0, 1.5));
                            pb.line_to(pt(3.5, 9.0));
                            pb.line_to(pt(8.0, 9.0));
                            pb.line_to(pt(7.0, 14.5));
                            pb.line_to(pt(12.5, 7.0));
                            pb.line_to(pt(8.0, 7.0));
                            pb.line_to(pt(9.0, 1.5));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        CategoryIcon::Billing => {
                            stroke_circle(8.0, 8.0, 6.2, &pt, color, window);
                            seg(8.0, 4.2, 8.0, 11.8, window);
                            seg(6.2, 6.0, 9.8, 6.0, window);
                            seg(6.2, 10.0, 9.8, 10.0, window);
                        }
                        CategoryIcon::Communication => {
                            let mut pb = PathBuilder::stroke(px(1.25));
                            pb.move_to(pt(2.5, 3.5));
                            pb.line_to(pt(13.5, 3.5));
                            pb.line_to(pt(13.5, 11.0));
                            pb.line_to(pt(7.0, 11.0));
                            pb.line_to(pt(4.0, 13.5));
                            pb.line_to(pt(4.0, 11.0));
                            pb.line_to(pt(2.5, 11.0));
                            pb.line_to(pt(2.5, 3.5));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        CategoryIcon::Crm => {
                            stroke_circle(6.0, 5.0, 2.3, &pt, color, window);
                            let mut arc = PathBuilder::stroke(px(1.25));
                            arc.move_to(pt(1.8, 13.5));
                            arc.curve_to(pt(10.2, 13.5), pt(6.0, 8.8));
                            if let Ok(p) = arc.build() {
                                window.paint_path(p, color);
                            }
                            stroke_circle(11.2, 5.3, 1.8, &pt, color, window);
                        }
                        CategoryIcon::Design => {
                            let mut pb = PathBuilder::stroke(px(1.25));
                            pb.move_to(pt(10.5, 2.5));
                            pb.line_to(pt(13.5, 5.5));
                            pb.line_to(pt(6.0, 13.0));
                            pb.line_to(pt(3.0, 13.0));
                            pb.line_to(pt(3.0, 10.0));
                            pb.line_to(pt(10.5, 2.5));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        CategoryIcon::Development => {
                            let mut l = PathBuilder::stroke(px(1.25));
                            l.move_to(pt(5.5, 4.5));
                            l.line_to(pt(2.0, 8.0));
                            l.line_to(pt(5.5, 11.5));
                            if let Ok(p) = l.build() {
                                window.paint_path(p, color);
                            }
                            let mut r = PathBuilder::stroke(px(1.25));
                            r.move_to(pt(10.5, 4.5));
                            r.line_to(pt(14.0, 8.0));
                            r.line_to(pt(10.5, 11.5));
                            if let Ok(p) = r.build() {
                                window.paint_path(p, color);
                            }
                        }
                        CategoryIcon::Docs => {
                            let mut pb = PathBuilder::stroke(px(1.25));
                            pb.move_to(pt(4.0, 1.8));
                            pb.line_to(pt(9.5, 1.8));
                            pb.line_to(pt(12.5, 4.8));
                            pb.line_to(pt(12.5, 14.2));
                            pb.line_to(pt(4.0, 14.2));
                            pb.line_to(pt(4.0, 1.8));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                            seg(6.0, 8.0, 10.5, 8.0, window);
                            seg(6.0, 10.5, 10.5, 10.5, window);
                        }
                        CategoryIcon::Product => {
                            stroke_rect(2.5, 2.5, 3.0, 11.0, &pt, color, window);
                            stroke_rect(6.5, 2.5, 3.0, 7.0, &pt, color, window);
                            stroke_rect(10.5, 2.5, 3.0, 4.0, &pt, color, window);
                        }
                        CategoryIcon::Scheduling => {
                            stroke_rect(2.5, 3.5, 11.0, 10.0, &pt, color, window);
                            seg(2.5, 6.5, 13.5, 6.5, window);
                            seg(5.5, 1.5, 5.5, 4.2, window);
                            seg(10.5, 1.5, 10.5, 4.2, window);
                        }
                        CategoryIcon::Storage => {
                            stroke_rect(2.5, 3.0, 11.0, 10.0, &pt, color, window);
                            seg(2.5, 6.3, 13.5, 6.3, window);
                            seg(2.5, 9.7, 13.5, 9.7, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn verified_badge(bg: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut seal = PathBuilder::fill();
                    let pts = [
                        (8.00, 0.80),
                        (9.55, 2.20),
                        (11.60, 1.76),
                        (12.24, 3.76),
                        (14.24, 4.40),
                        (13.80, 6.45),
                        (15.20, 8.00),
                        (13.80, 9.55),
                        (14.24, 11.60),
                        (12.24, 12.24),
                        (11.60, 14.24),
                        (9.55, 13.80),
                        (8.00, 15.20),
                        (6.45, 13.80),
                        (4.40, 14.24),
                        (3.76, 12.24),
                        (1.76, 11.60),
                        (2.20, 9.55),
                        (0.80, 8.00),
                        (2.20, 6.45),
                        (1.76, 4.40),
                        (3.76, 3.76),
                        (4.40, 1.76),
                        (6.45, 2.20),
                    ];
                    for (i, (x, y)) in pts.into_iter().enumerate() {
                        if i == 0 {
                            seal.move_to(pt(x, y));
                        } else {
                            seal.line_to(pt(x, y));
                        }
                    }
                    seal.line_to(pt(8.00, 0.80));
                    if let Ok(p) = seal.build() {
                        window.paint_path(p, bg);
                    }
                    let mut chk = PathBuilder::stroke(px(1.45));
                    chk.move_to(pt(5.3, 8.1));
                    chk.line_to(pt(7.1, 9.9));
                    chk.line_to(pt(10.7, 6.2));
                    if let Ok(p) = chk.build() {
                        window.paint_path(p, hex(0xffffff));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn brand_mark_el(app: &AppEntry, size: Pixels, look: &Look) -> AnyElement {
    let initial = app
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    let text_col = if app.tile.is_some() {
        hex(0xffffff)
    } else {
        look.text
    };
    let ink = look.ink;

    match app.mark {
        AppBrandMark::Slack => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        let pill =
                            |x0: f32, y0: f32, x1: f32, y1: f32, col: Hsla, w: &mut Window| {
                                let mut pb = PathBuilder::stroke(b.size.width * (4.4 / 24.0));
                                pb.move_to(pt(x0, y0));
                                pb.line_to(pt(x1, y1));
                                if let Ok(p) = pb.build() {
                                    w.paint_path(p, col);
                                }
                            };
                        pill(3.0, 9.0, 9.5, 9.0, hex(0x36c5f0), window);
                        fill_circle(8.8, 3.2, 2.3, &pt, hex(0x36c5f0), window);
                        pill(15.0, 3.0, 15.0, 9.5, hex(0x2eb67d), window);
                        fill_circle(20.8, 8.8, 2.3, &pt, hex(0x2eb67d), window);
                        pill(14.5, 15.0, 21.0, 15.0, hex(0xecb22e), window);
                        fill_circle(15.2, 20.8, 2.3, &pt, hex(0xecb22e), window);
                        pill(9.0, 14.5, 9.0, 21.0, hex(0xe01e5a), window);
                        fill_circle(3.2, 15.2, 2.3, &pt, hex(0xe01e5a), window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::Figma => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        fill_circle(9.0, 5.0, 3.4, &pt, hex(0xf24e1e), window);
                        fill_circle(15.0, 5.0, 3.4, &pt, hex(0xff7262), window);
                        fill_circle(9.0, 12.0, 3.4, &pt, hex(0xa259ff), window);
                        fill_circle(15.0, 12.0, 3.4, &pt, hex(0x1abcfe), window);
                        fill_circle(9.0, 19.0, 3.4, &pt, hex(0x0acf83), window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::Linear => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        let mut c = PathBuilder::fill();
                        for i in 0..=20 {
                            let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                            let p = pt(12.0 + a.cos() * 10.0, 12.0 + a.sin() * 10.0);
                            if i == 0 {
                                c.move_to(p);
                            } else {
                                c.line_to(p);
                            }
                        }
                        if let Ok(p) = c.build() {
                            window.paint_path(p, hex(0xffffff));
                        }
                        for (x0, y0, x1, y1) in [
                            (3.5, 8.0, 16.0, 20.5),
                            (2.2, 12.0, 12.0, 21.8),
                            (4.0, 17.0, 7.0, 20.0),
                        ] {
                            let mut s = PathBuilder::stroke(px(1.8));
                            s.move_to(pt(x0, y0));
                            s.line_to(pt(x1, y1));
                            if let Ok(p) = s.build() {
                                window.paint_path(p, hex(0x5e6ad2));
                            }
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::HubSpot => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        let col = hex(0xff7a59);
                        let mut seg = |x0: f32, y0: f32, x1: f32, y1: f32| {
                            let mut pb = PathBuilder::stroke(px(2.0));
                            pb.move_to(pt(x0, y0));
                            pb.line_to(pt(x1, y1));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, col);
                            }
                        };
                        seg(16.0, 4.0, 16.0, 12.0);
                        seg(5.0, 5.0, 13.0, 11.5);
                        seg(13.0, 16.0, 8.5, 20.5);
                        fill_circle(16.0, 3.5, 2.2, &pt, col, window);
                        fill_circle(4.5, 4.5, 2.4, &pt, col, window);
                        fill_circle(8.0, 20.5, 2.0, &pt, col, window);
                        fill_circle(16.0, 13.5, 5.2, &pt, col, window);
                        fill_circle(16.0, 13.5, 2.6, &pt, hex(0xffffff), window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::Notion => div()
            .flex_none()
            .w(size)
            .h(size)
            .rounded(px(4.))
            .border_2()
            .border_color(ink)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.62)
            .font_weight(FontWeight::BOLD)
            .text_color(ink)
            .child("N")
            .into_any_element(),
        AppBrandMark::Stripe => div()
            .flex_none()
            .w(size)
            .h(size)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.85)
            .font_weight(FontWeight::BOLD)
            .text_color(hex(0xffffff))
            .child("S")
            .into_any_element(),
        AppBrandMark::GitHub => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        fill_circle(12.0, 12.0, 9.5, &pt, hex(0xffffff), window);
                        fill_circle(12.0, 14.5, 5.0, &pt, hex(0x171717), window);
                        fill_circle(9.0, 9.2, 1.8, &pt, hex(0x171717), window);
                        fill_circle(15.0, 9.2, 1.8, &pt, hex(0x171717), window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::Zapier => div()
            .flex_none()
            .w(size)
            .h(size)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.72)
            .font_weight(FontWeight::BOLD)
            .text_color(hex(0xffffff))
            .child("z")
            .into_any_element(),
        AppBrandMark::Zoom => div()
            .flex_none()
            .w(size)
            .h(size)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.45)
            .font_weight(FontWeight::BOLD)
            .text_color(hex(0xffffff))
            .child("zm")
            .into_any_element(),
        AppBrandMark::Discord => div()
            .flex_none()
            .w(size)
            .h(size)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 24.0),
                                b.origin.y + b.size.height * (y / 24.0),
                            )
                        };
                        fill_circle(12.0, 12.5, 8.0, &pt, hex(0xffffff), window);
                        fill_circle(9.2, 12.5, 1.7, &pt, hex(0x5865f2), window);
                        fill_circle(14.8, 12.5, 1.7, &pt, hex(0x5865f2), window);
                    },
                )
                .size_full(),
            )
            .into_any_element(),
        AppBrandMark::Calendly => div()
            .flex_none()
            .w(size)
            .h(size)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.78)
            .font_weight(FontWeight::BOLD)
            .text_color(hex(0xffffff))
            .child("C")
            .into_any_element(),
        _ => div()
            .flex_none()
            .w(size)
            .h(size)
            .flex()
            .items_center()
            .justify_center()
            .text_size(size * 0.72)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_col)
            .child(initial)
            .into_any_element(),
    }
}

fn search_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    stroke_circle(7.0, 7.0, 5.0, &pt, color, window);
                    let mut pb = PathBuilder::stroke(px(1.3));
                    pb.move_to(pt(11.0, 11.0));
                    pb.line_to(pt(14.5, 14.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn filter_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    for (x0, x1, y) in [(2.5, 13.5, 4.5), (4.5, 11.5, 8.0), (6.5, 9.5, 11.5)] {
                        let mut pb = PathBuilder::stroke(px(1.3));
                        pb.move_to(pt(x0, y));
                        pb.line_to(pt(x1, y));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn link_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.3));
                    pb.move_to(pt(6.5, 9.5));
                    pb.line_to(pt(9.5, 6.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    stroke_circle(10.5, 5.5, 2.3, &pt, color, window);
                    stroke_circle(5.5, 10.5, 2.3, &pt, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn arrow_up_right_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut p1 = PathBuilder::stroke(px(1.3));
                    p1.move_to(pt(5.0, 11.0));
                    p1.line_to(pt(11.0, 5.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.3));
                    p2.move_to(pt(6.0, 5.0));
                    p2.line_to(pt(11.0, 5.0));
                    p2.line_to(pt(11.0, 10.0));
                    if let Ok(p) = p2.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(3.5, 8.5));
                    pb.line_to(pt(6.5, 11.5));
                    pb.line_to(pt(12.5, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for AppDirectory {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_connected: BTreeSet<String> = self
            .apps
            .iter()
            .filter(|a| a.connected)
            .map(|a| a.id.to_string())
            .collect();
        let look_init = look.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search apps");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search apps".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.subtle,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st
                });
                let sub = cx.subscribe(&search_input, |_: &mut DirectoryState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                DirectoryState {
                    connected: init_connected,
                    category: "essentials".into(),
                    filter: DirectoryFilter::All,
                    filter_open: false,
                    hovered_connect: None,
                    root_width: Cell::new(px(0.)),
                    search_input,
                    _sub: sub,
                }
            },
        );

        let (connected, category, filter, filter_open, hovered_connect, root_w, search_input) = {
            let s = state.read(cx);
            (
                s.connected.clone(),
                s.category.clone(),
                s.filter,
                s.filter_open,
                s.hovered_connect.clone(),
                s.root_width.get(),
                s.search_input.clone(),
            )
        };

        search_input.update(cx, |inp, _| {
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.subtle,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
            inp.set_editor_paddings(Edges::all(px(0.)));
        });

        let query = search_input.read(cx).value().to_string();
        let q_trim = query.trim();
        let medium = root_w > px(0.) && root_w <= MEDIUM_BP;
        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        let cols = if narrow {
            1usize
        } else if medium {
            2
        } else {
            3
        };

        let visible = filter_apps(&self.apps, q_trim, category.as_ref(), filter, &connected);
        let non_essentials: Vec<&AppEntry> = self.apps.iter().filter(|a| !a.essential).collect();
        let show_discover = q_trim.is_empty()
            && category.as_ref() == "essentials"
            && filter == DirectoryFilter::All
            && !non_essentials.is_empty();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top tray bar
        let bar = div()
            .w_full()
            .pt(px(11.))
            .px(px(20.))
            .pb(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child("Apps"),
            )
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(format!(
                        "{} connected",
                        format_grouped(connected.len() as u64)
                    )),
            );

        // Intro heading
        let mut h2_font = font(theme.font_family.clone());
        h2_font.weight = FontWeight::SEMIBOLD;
        let h2_el = tracked_font_text_el(
            self.title,
            h2_font,
            px(26.),
            px(32.),
            px(26. * -0.02),
            look.ink,
            window,
        );
        let intro = div().flex().flex_col().child(h2_el).child(
            div()
                .mt(px(6.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.))
                .text_size(px(15.))
                .line_height(px(22.))
                .text_color(look.muted)
                .child(self.subtitle)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .border_b_1()
                        .border_color(look.underline)
                        .text_color(look.text)
                        .cursor(CursorStyle::PointingHand)
                        .child("Learn more")
                        .child(arrow_up_right_icon(look.text)),
                ),
        );

        // Tools row: search + filter
        let st_fbtn = state.clone();
        let f_hov = look.field_hover;
        let filter_active = filter != DirectoryFilter::All;
        let filter_btn = div()
            .id(ElementId::from((self.id.clone(), "filter-btn")))
            .role(Role::Button)
            .aria_label(if filter_active {
                filter.label()
            } else {
                "Filter"
            })
            .test_support()
            .h(px(38.))
            .px(px(14.))
            .rounded(look.field_radius)
            .bg(look.field)
            .shadow(if filter_active {
                look.active_btn_shadow.clone()
            } else {
                look.btn_shadow.clone()
            })
            .hover(move |s| s.bg(f_hov))
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if filter_active {
                look.accent_text
            } else {
                look.ink
            })
            .whitespace_nowrap()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_fbtn.update(cx, |s, cx| {
                    s.filter_open = !s.filter_open;
                    cx.notify();
                });
            })
            .child(filter_icon(if filter_active {
                look.accent_text
            } else {
                look.ink
            }))
            .child(if filter_active {
                filter.label()
            } else {
                "Filter"
            });

        let mut filter_wrap = div().relative().flex_none().child(filter_btn);
        if filter_open {
            let st_out = state.clone();
            let mut fmenu = div()
                .min_w(px(180.))
                .p(px(4.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.menu_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.filter_open {
                            s.filter_open = false;
                            cx.notify();
                        }
                    });
                });
            for opt in DirectoryFilter::ALL {
                let checked = filter == opt;
                let st_opt = state.clone();
                let mh = look.menu_hover;
                fmenu = fmenu.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("flt-{}", opt.label()),
                        )))
                        .role(Role::MenuItem)
                        .aria_label(opt.label())
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(theme.radius_sm + px(1.))
                        .hover(move |s| s.bg(mh))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(13.))
                        .when(checked, |d| {
                            d.font_weight(FontWeight::MEDIUM)
                                .text_color(look.accent_text)
                        })
                        .when(!checked, |d| d.text_color(look.ink))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_opt.update(cx, |s, cx| {
                                s.filter = opt;
                                s.filter_open = false;
                                cx.notify();
                            });
                        })
                        .child(opt.label())
                        .when(checked, |d| d.child(check_icon(look.accent_text))),
                );
            }
            filter_wrap = filter_wrap.child(
                deferred(div().absolute().top(px(44.)).right_0().child(fmenu)).with_priority(3),
            );
        }

        let tools = div()
            .mt(px(28.))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(38.))
                    .px(px(12.))
                    .rounded(look.field_radius)
                    .bg(look.field)
                    .shadow(look.field_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(search_icon(look.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .font_family(theme.font_family.clone())
                            .text_size(px(14.))
                            .text_color(look.ink)
                            .child(Input::new(&search_input)),
                    ),
            )
            .child(filter_wrap);

        // Categories nav
        let mut nav = div()
            .id(ElementId::from((self.id.clone(), "cat-nav")))
            .when(medium, |d| {
                d.w_full().overflow_x_scroll().flex().gap(px(2.))
            })
            .when(!medium, |d| {
                d.flex_none().w(px(200.)).flex().flex_col().gap(px(2.))
            });

        for cat in &self.categories {
            let cnt = self
                .apps
                .iter()
                .filter(|a| matches_category(a, cat.id.as_ref()))
                .count();
            let current = q_trim.is_empty() && category == cat.id;
            let st_cat = state.clone();
            let search_clr = search_input.clone();
            let cid = cat.id.clone();
            let nh = look.nav_hover;
            let ink_c = look.ink;

            nav = nav.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("cat-{}", cat.id),
                    )))
                    .role(Role::Button)
                    .aria_label(cat.label.clone())
                    .test_support()
                    .when(medium, |d| d.flex_none().max_w(px(240.)))
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(look.nav_radius)
                    .when(current, |d| {
                        d.bg(look.nav_current)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                    })
                    .when(!current, |d| {
                        d.text_color(look.text)
                            .hover(move |s| s.bg(nh).text_color(ink_c))
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(14.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_cat.update(cx, |s, cx| {
                            s.category = cid.clone();
                            cx.notify();
                        });
                        search_clr.update(cx, |inp, cx| inp.set_value("", window, cx));
                    })
                    .child(category_icon_el(
                        cat.icon,
                        if current { look.ink } else { look.muted },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(cat.label.clone()),
                    )
                    .when(!medium, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .text_color(look.count)
                                .child(format_grouped(cnt as u64)),
                        )
                    }),
            );
        }

        // Main heading + cards grid
        let heading_text = if !q_trim.is_empty() {
            format!("Results for “{q_trim}”")
        } else {
            self.categories
                .iter()
                .find(|c| c.id == category)
                .map(|c| c.label.to_string())
                .unwrap_or_else(|| "Apps".to_owned())
        };

        let main_head = div()
            .mt(px(4.))
            .mb(px(14.))
            .flex()
            .items_baseline()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(24.))
                    .text_color(look.ink)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(heading_text),
            )
            .child(
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(format_grouped(visible.len() as u64)),
            );

        let main_body: AnyElement = if visible.is_empty() {
            let st_clr = state.clone();
            let search_clr2 = search_input.clone();
            let f_hov2 = look.field_hover;
            div()
                .w_full()
                .py(px(48.))
                .border_1()
                .border_dashed()
                .border_color(look.dashed)
                .rounded(look.card_radius)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .child(div().text_size(px(14.)).text_color(look.muted).child(
                    if !q_trim.is_empty() || filter != DirectoryFilter::All {
                        "No apps match."
                    } else if !self.apps.is_empty() {
                        "No apps in this category yet."
                    } else {
                        "No apps yet."
                    },
                ))
                .when(!q_trim.is_empty() || filter != DirectoryFilter::All, |d| {
                    d.child(
                        div()
                            .id(ElementId::from((self.id.clone(), "clear-search")))
                            .role(Role::Button)
                            .aria_label("Clear search")
                            .test_support()
                            .h(px(38.))
                            .px(px(14.))
                            .rounded(look.field_radius)
                            .bg(look.field)
                            .shadow(look.btn_shadow.clone())
                            .hover(move |s| s.bg(f_hov2))
                            .flex()
                            .items_center()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_clr.update(cx, |s, cx| {
                                    s.filter = DirectoryFilter::All;
                                    cx.notify();
                                });
                                search_clr2.update(cx, |inp, cx| inp.set_value("", window, cx));
                            })
                            .child("Clear search"),
                    )
                })
                .into_any_element()
        } else {
            let mut card_els: Vec<AnyElement> = Vec::with_capacity(visible.len() + 1);
            for app in visible {
                let is_on = connected.contains(app.id.as_ref());
                let is_btn_hov = hovered_connect.as_deref() == Some(app.id.as_ref());
                let st_conn = state.clone();
                let st_hov = state.clone();
                let on_tog = self.on_toggle.clone();
                let app_clone = app.clone();
                let app_id_hov = app.id.to_string();
                let ah_line = look.app_hover_line;
                let ah_sh = look.app_hover_shadow.clone();
                let f_hov3 = look.field_hover;

                let tile = div()
                    .flex_none()
                    .w(px(40.))
                    .h(px(40.))
                    .rounded(px(11.))
                    .bg(app.tile.unwrap_or(look.tile))
                    .border_1()
                    .border_color(if app.tile.is_some() {
                        look.tile_filled_line
                    } else {
                        look.tile_line
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(brand_mark_el(app, px(21.), &look));

                let show_disconnect = is_on && is_btn_hov;
                let connect_btn = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("conn-{}", app.id),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{} {}",
                        if is_on { "Disconnect" } else { "Connect" },
                        app.name
                    )))
                    .test_support()
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(look.connect_radius)
                    .when(!is_on, |d| {
                        d.bg(look.field)
                            .shadow(look.btn_shadow.clone())
                            .text_color(look.ink)
                            .hover(move |s| s.bg(f_hov3))
                    })
                    .when(is_on && !show_disconnect, |d| {
                        d.bg(look.ok_bg)
                            .shadow(look.ok_btn_shadow.clone())
                            .text_color(look.ok)
                    })
                    .when(show_disconnect, |d| {
                        d.bg(look.danger_bg)
                            .shadow(look.danger_btn_shadow.clone())
                            .text_color(look.danger)
                    })
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            if *h {
                                s.hovered_connect = Some(app_id_hov.clone());
                            } else if s.hovered_connect.as_deref() == Some(app_id_hov.as_str()) {
                                s.hovered_connect = None;
                            }
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next_on = st_conn.update(cx, |s, cx| {
                            let id_str = app_clone.id.to_string();
                            let now_on = if s.connected.contains(&id_str) {
                                s.connected.remove(&id_str);
                                false
                            } else {
                                s.connected.insert(id_str);
                                true
                            };
                            cx.notify();
                            now_on
                        });
                        if let Some(cb) = &on_tog {
                            cb(&app_clone, next_on, window, cx);
                        }
                    })
                    .when(is_on, |d| {
                        d.child(link_icon(if show_disconnect {
                            look.danger
                        } else {
                            look.ok
                        }))
                    })
                    .child(if show_disconnect {
                        "Disconnect"
                    } else if is_on {
                        "Connected"
                    } else {
                        "Connect"
                    });

                let app_card = div()
                    .w_full()
                    .h_full()
                    .p(px(16.))
                    .border_1()
                    .border_color(look.line)
                    .rounded(look.card_radius)
                    .bg(look.app)
                    .hover(move |s| s.border_color(ah_line).shadow(ah_sh.clone()))
                    .flex()
                    .flex_col()
                    .child(
                        div().flex().items_center().gap(px(12.)).child(tile).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .text_size(px(15.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .line_height(px(20.))
                                                .text_color(look.ink)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(app.name.clone()),
                                        )
                                        .child(verified_badge(look.accent)),
                                )
                                .when_some(app.vendor.clone(), |d, v| {
                                    d.child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .text_color(look.muted)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(format!("By {v}")),
                                    )
                                }),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .mt(px(10.))
                            .mb(px(14.))
                            .h(px(38.))
                            .min_h(px(38.))
                            .overflow_hidden()
                            .line_clamp(2)
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.muted)
                            .child(app.description.clone()),
                    )
                    .child(div().flex().child(connect_btn))
                    .into_any_element();

                card_els.push(app_card);
            }

            if show_discover {
                let st_all = state.clone();
                let f_hov4 = look.field_hover;
                let mut stack = div().flex().items_center();
                for (i, a) in non_essentials.iter().take(3).enumerate() {
                    stack = stack.child(
                        div()
                            .flex_none()
                            .w(px(34.))
                            .h(px(34.))
                            .when(i > 0, |d| d.ml(px(-10.)))
                            .rounded(px(10.))
                            .bg(a.tile.unwrap_or(look.tile))
                            .border_2()
                            .border_color(look.discover)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(brand_mark_el(a, px(17.), &look)),
                    );
                }
                let more_lbl = format!(
                    "+{} {}",
                    format_grouped(non_essentials.len() as u64),
                    if non_essentials.len() == 1 {
                        "app"
                    } else {
                        "apps"
                    }
                );
                card_els.push(
                    div()
                        .w_full()
                        .h_full()
                        .p(px(16.))
                        .border_1()
                        .border_dashed()
                        .border_color(look.dashed)
                        .rounded(look.card_radius)
                        .bg(look.discover)
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(15.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .line_height(px(20.))
                                                .text_color(look.ink)
                                                .child("Discover more"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .line_height(px(18.))
                                                .text_color(look.muted)
                                                .child(more_lbl),
                                        ),
                                )
                                .child(stack),
                        )
                        .child(
                            div().mt(px(18.)).flex().child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "view-all")))
                                    .role(Role::Button)
                                    .aria_label("View all")
                                    .test_support()
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(look.connect_radius)
                                    .bg(look.field)
                                    .shadow(look.btn_shadow.clone())
                                    .hover(move |s| s.bg(f_hov4))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, _, cx| {
                                        st_all.update(cx, |s, cx| {
                                            s.category = "all".into();
                                            cx.notify();
                                        });
                                    })
                                    .child("View all"),
                            ),
                        )
                        .into_any_element(),
                );
            }

            let mut grid = div().w_full().flex().flex_col().gap(px(14.));
            let mut it = card_els.into_iter();
            loop {
                let mut row_items: Vec<AnyElement> = Vec::with_capacity(cols);
                for _ in 0..cols {
                    if let Some(el) = it.next() {
                        row_items.push(el);
                    }
                }
                if row_items.is_empty() {
                    break;
                }
                let missing = cols - row_items.len();
                let mut row = div().w_full().flex().items_stretch().gap(px(14.));
                for el in row_items {
                    row = row.child(div().flex_1().min_w_0().child(el));
                }
                for _ in 0..missing {
                    row = row.child(div().flex_1().min_w_0());
                }
                grid = grid.child(row);
            }
            grid.into_any_element()
        };

        let main_col = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(main_head)
            .child(main_body);

        let layout = div()
            .mt(px(28.))
            .w_full()
            .flex()
            .when(medium, |d| d.flex_col().gap(px(18.)))
            .when(!medium, |d| d.items_start().gap(px(32.)))
            .child(nav)
            .child(main_col);

        let card = div()
            .w_full()
            .when(narrow, |d| d.pt(px(24.)).px(px(18.)).pb(px(28.)))
            .when(!narrow, |d| d.pt(px(40.)).px(px(40.)).pb(px(44.)))
            .bg(look.card)
            .border_1()
            .border_color(look.card_line)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .flex()
            .flex_col()
            .child(intro)
            .child(tools)
            .child(layout);

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(bar)
            .child(card)
    }
}
