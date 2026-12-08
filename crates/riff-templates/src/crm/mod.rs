//! riff-uiux `CRM` screen (`crm`): sales pipeline navigation, view switcher
//! tabs (`Company CRM`, `Deals`, `Contacts`, `Renewals`), and an editable
//! [`DataTable`].

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::data_table::{
    CellValue, ColumnIcon, ColumnType, ColumnWidth, DataColumn, DataRow, DataTable, TagTone,
};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum CrmView {
    #[default]
    Companies,
    Deals,
    Contacts,
    Renewals,
}

impl CrmView {
    const ALL: [Self; 4] = [Self::Companies, Self::Deals, Self::Contacts, Self::Renewals];

    fn label(self) -> &'static str {
        match self {
            Self::Companies => "Company CRM",
            Self::Deals => "Deals",
            Self::Contacts => "Contacts",
            Self::Renewals => "Renewals",
        }
    }

    fn badge_color(self) -> u32 {
        match self {
            Self::Companies => 0xff7a59,
            Self::Deals => 0x635bff,
            Self::Contacts => 0x18bfff,
            Self::Renewals => 0x171717,
        }
    }

    fn badge_letter(self) -> &'static str {
        match self {
            Self::Companies => "H",
            Self::Deals => "S",
            Self::Contacts => "A",
            Self::Renewals => "N",
        }
    }

    fn empty_copy(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Companies => (
                "No companies yet",
                "Companies you add or import show up here with owner, stage and value.",
                "Add company",
                "icons/building-2.svg",
            ),
            Self::Deals => (
                "No deals yet",
                "Deals show up here with their stage and value once you add your first company.",
                "Add company",
                "icons/briefcase.svg",
            ),
            Self::Contacts => (
                "No contacts yet",
                "The people you talk to at each company show up here.",
                "Add contact",
                "icons/users.svg",
            ),
            Self::Renewals => (
                "No renewals coming up",
                "Contracts up for renewal show up here with their date and health.",
                "Add company",
                "icons/repeat.svg",
            ),
        }
    }
}

struct CompanySeed {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    domain: &'static str,
    owner: &'static str,
    value: f64,
    stage: &'static str,
    contact: &'static str,
}

const COMPANIES: &[CompanySeed] = &[
    CompanySeed {
        id: "notion",
        name: "Notion",
        category: "Productivity",
        domain: "notion.so",
        owner: "Mara Klein",
        value: 48_000.,
        stage: "Negotiation",
        contact: "Today",
    },
    CompanySeed {
        id: "linear",
        name: "Linear",
        category: "Planning",
        domain: "linear.app",
        owner: "Jonas Weber",
        value: 12_500.,
        stage: "Proposal",
        contact: "Yesterday",
    },
    CompanySeed {
        id: "figma",
        name: "Figma",
        category: "Design",
        domain: "figma.com",
        owner: "Mara Klein",
        value: 86_000.,
        stage: "Won",
        contact: "Mar 6",
    },
    CompanySeed {
        id: "stripe",
        name: "Stripe",
        category: "Payments",
        domain: "stripe.com",
        owner: "Lea Braun",
        value: 124_000.,
        stage: "Qualified",
        contact: "Mar 5",
    },
    CompanySeed {
        id: "shopify",
        name: "Shopify",
        category: "E-commerce",
        domain: "shopify.com",
        owner: "Jonas Weber",
        value: 9_800.,
        stage: "New",
        contact: "Mar 4",
    },
    CompanySeed {
        id: "vercel",
        name: "Vercel",
        category: "Developer Tools",
        domain: "vercel.com",
        owner: "Lea Braun",
        value: 62_000.,
        stage: "Proposal",
        contact: "Mar 3",
    },
    CompanySeed {
        id: "airtable",
        name: "Airtable",
        category: "Productivity",
        domain: "airtable.com",
        owner: "Mara Klein",
        value: 37_500.,
        stage: "Qualified",
        contact: "Mar 1",
    },
    CompanySeed {
        id: "hubspot",
        name: "HubSpot",
        category: "CRM",
        domain: "hubspot.com",
        owner: "Tom Fischer",
        value: 21_000.,
        stage: "New",
        contact: "Feb 27",
    },
    CompanySeed {
        id: "clickup",
        name: "ClickUp",
        category: "Planning",
        domain: "clickup.com",
        owner: "Tom Fischer",
        value: 6_400.,
        stage: "Lost",
        contact: "Feb 25",
    },
    CompanySeed {
        id: "webflow",
        name: "Webflow",
        category: "Design",
        domain: "webflow.com",
        owner: "Lea Braun",
        value: 18_900.,
        stage: "Negotiation",
        contact: "Feb 24",
    },
];

const CONTACT_NAMES: &[&str] = &[
    "Nina Hartmann",
    "Omar Haddad",
    "Sofia Lind",
    "Daniel Okafor",
    "Clara Wenzel",
    "Ravi Mehta",
    "Elena Rossi",
    "Jakob Berg",
    "Mei Tanaka",
    "Lucas Moreau",
];
const CONTACT_ROLES: &[&str] = &[
    "Founder",
    "Head of Ops",
    "VP Sales",
    "Procurement",
    "Head of Design",
];
const CLOSE_DATES: &[&str] = &[
    "Apr 12", "Apr 30", "Mar 2", "May 15", "Jun 1", "Apr 18", "May 3", "Jun 20", "Feb 28", "Apr 25",
];
const RENEW_DATES: &[&str] = &[
    "May 1", "Jun 14", "Jul 3", "Aug 22", "Sep 9", "Oct 1", "Nov 18", "Dec 5", "Jan 12", "Feb 2",
];
const HEALTH_STATES: &[&str] = &["Healthy", "Healthy", "At risk", "Healthy", "Watch"];

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn format_currency(v: f64) -> String {
    let n = v.round() as i64;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    let len = s.len();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    format!("${out}")
}

fn crm_tag_tones() -> HashMap<SharedString, TagTone> {
    let pairs = [
        ("Productivity", TagTone::Gray),
        ("Planning", TagTone::Blue),
        ("Design", TagTone::Pink),
        ("Payments", TagTone::Violet),
        ("E-commerce", TagTone::Amber),
        ("Developer Tools", TagTone::Gray),
        ("CRM", TagTone::Blue),
        ("New", TagTone::Gray),
        ("Qualified", TagTone::Blue),
        ("Proposal", TagTone::Violet),
        ("Negotiation", TagTone::Amber),
        ("Won", TagTone::Green),
        ("Lost", TagTone::Pink),
        ("Founder", TagTone::Violet),
        ("Head of Ops", TagTone::Gray),
        ("VP Sales", TagTone::Blue),
        ("Procurement", TagTone::Amber),
        ("Head of Design", TagTone::Pink),
        ("Team", TagTone::Gray),
        ("Business", TagTone::Blue),
        ("Enterprise", TagTone::Violet),
        ("Healthy", TagTone::Green),
        ("Watch", TagTone::Amber),
        ("At risk", TagTone::Pink),
    ];
    pairs.into_iter().map(|(k, v)| (k.into(), v)).collect()
}

fn build_view_table(view: CrmView) -> (Vec<DataColumn>, Vec<DataRow>) {
    match view {
        CrmView::Companies => {
            let cols = vec![
                DataColumn::new("company", "Company")
                    .col_type(ColumnType::Title)
                    .icon(ColumnIcon::Text)
                    .width(ColumnWidth::Percent(18.)),
                DataColumn::new("category", "Category")
                    .col_type(ColumnType::Tag)
                    .icon(ColumnIcon::Tag)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("domain", "Domain")
                    .col_type(ColumnType::Link)
                    .icon(ColumnIcon::Link)
                    .width(ColumnWidth::Percent(15.)),
                DataColumn::new("owner", "Owner")
                    .col_type(ColumnType::Text)
                    .icon(ColumnIcon::Text)
                    .width(ColumnWidth::Percent(13.)),
                DataColumn::new("value", "Value")
                    .col_type(ColumnType::Number)
                    .format(format_currency)
                    .width(ColumnWidth::Percent(12.)),
                DataColumn::new("stage", "Stage")
                    .col_type(ColumnType::Tag)
                    .icon(ColumnIcon::Tag)
                    .width(ColumnWidth::Percent(13.)),
                DataColumn::new("contact", "Last contact")
                    .col_type(ColumnType::Text)
                    .icon(ColumnIcon::Calendar)
                    .width(ColumnWidth::Percent(15.)),
            ];
            let rows = COMPANIES
                .iter()
                .map(|c| {
                    DataRow::new(c.id)
                        .set("company", CellValue::Text(c.name.into()))
                        .set("category", CellValue::Text(c.category.into()))
                        .set(
                            "domain",
                            CellValue::Text(SharedString::from(format!("https://{}", c.domain))),
                        )
                        .set("owner", CellValue::Text(c.owner.into()))
                        .set("value", CellValue::Number(c.value))
                        .set("stage", CellValue::Text(c.stage.into()))
                        .set("contact", CellValue::Text(c.contact.into()))
                })
                .collect();
            (cols, rows)
        }
        CrmView::Deals => {
            let cols = vec![
                DataColumn::new("deal", "Deal")
                    .col_type(ColumnType::Title)
                    .width(ColumnWidth::Percent(24.)),
                DataColumn::new("stage", "Stage")
                    .col_type(ColumnType::Tag)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("amount", "Amount")
                    .col_type(ColumnType::Number)
                    .format(format_currency)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("chance", "Probability")
                    .col_type(ColumnType::Number)
                    .format(|v| format!("{}%", v.round() as i64))
                    .width(ColumnWidth::Percent(12.)),
                DataColumn::new("close", "Close date")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("owner", "Owner")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(22.)),
            ];
            let rows = COMPANIES
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let plan = if c.value >= 50_000. {
                        "Enterprise"
                    } else {
                        "Team"
                    };
                    let prob = match c.stage {
                        "New" => 10.,
                        "Qualified" => 30.,
                        "Proposal" => 50.,
                        "Negotiation" => 70.,
                        "Won" => 100.,
                        _ => 0.,
                    };
                    DataRow::new(SharedString::from(format!("deal-{}", c.id)))
                        .set(
                            "deal",
                            CellValue::Text(SharedString::from(format!(
                                "{} – {plan} plan",
                                c.name
                            ))),
                        )
                        .set("stage", CellValue::Text(c.stage.into()))
                        .set("amount", CellValue::Number(c.value))
                        .set("chance", CellValue::Number(prob))
                        .set(
                            "close",
                            CellValue::Text(CLOSE_DATES[i % CLOSE_DATES.len()].into()),
                        )
                        .set("owner", CellValue::Text(c.owner.into()))
                })
                .collect();
            (cols, rows)
        }
        CrmView::Contacts => {
            let cols = vec![
                DataColumn::new("name", "Name")
                    .col_type(ColumnType::Title)
                    .width(ColumnWidth::Percent(19.)),
                DataColumn::new("company", "Company")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("role", "Role")
                    .col_type(ColumnType::Tag)
                    .width(ColumnWidth::Percent(16.)),
                DataColumn::new("email", "Email")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(23.)),
                DataColumn::new("owner", "Owner")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("contact", "Last contact")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(14.)),
            ];
            let rows = COMPANIES
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let person = CONTACT_NAMES[i % CONTACT_NAMES.len()];
                    let first = person
                        .split_whitespace()
                        .next()
                        .unwrap_or("info")
                        .to_lowercase();
                    DataRow::new(SharedString::from(format!("contact-{}", c.id)))
                        .set("name", CellValue::Text(person.into()))
                        .set("company", CellValue::Text(c.name.into()))
                        .set(
                            "role",
                            CellValue::Text(CONTACT_ROLES[i % CONTACT_ROLES.len()].into()),
                        )
                        .set(
                            "email",
                            CellValue::Text(SharedString::from(format!("{first}@{}", c.domain))),
                        )
                        .set("owner", CellValue::Text(c.owner.into()))
                        .set("contact", CellValue::Text(c.contact.into()))
                })
                .collect();
            (cols, rows)
        }
        CrmView::Renewals => {
            let cols = vec![
                DataColumn::new("account", "Account")
                    .col_type(ColumnType::Title)
                    .width(ColumnWidth::Percent(18.)),
                DataColumn::new("plan", "Plan")
                    .col_type(ColumnType::Tag)
                    .width(ColumnWidth::Percent(13.)),
                DataColumn::new("seats", "Seats")
                    .col_type(ColumnType::Number)
                    .width(ColumnWidth::Percent(10.)),
                DataColumn::new("arr", "ARR")
                    .col_type(ColumnType::Number)
                    .format(format_currency)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("renews", "Renews")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(14.)),
                DataColumn::new("health", "Health")
                    .col_type(ColumnType::Tag)
                    .width(ColumnWidth::Percent(13.)),
                DataColumn::new("owner", "Owner")
                    .col_type(ColumnType::Text)
                    .width(ColumnWidth::Percent(18.)),
            ];
            let rows = COMPANIES
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let plan = if c.value >= 50_000. {
                        "Enterprise"
                    } else if c.value >= 15_000. {
                        "Business"
                    } else {
                        "Team"
                    };
                    let seats = (c.value / 900.).round().max(5.);
                    DataRow::new(SharedString::from(format!("renewal-{}", c.id)))
                        .set("account", CellValue::Text(c.name.into()))
                        .set("plan", CellValue::Text(plan.into()))
                        .set("seats", CellValue::Number(seats))
                        .set("arr", CellValue::Number(c.value))
                        .set(
                            "renews",
                            CellValue::Text(RENEW_DATES[i % RENEW_DATES.len()].into()),
                        )
                        .set(
                            "health",
                            CellValue::Text(HEALTH_STATES[i % HEALTH_STATES.len()].into()),
                        )
                        .set("owner", CellValue::Text(c.owner.into()))
                })
                .collect();
            (cols, rows)
        }
    }
}

#[derive(Default)]
struct CrmState {
    view: CrmView,
    starred: bool,
    role_idx: usize,
    toast: Option<SharedString>,
}

const ROLE_VIEWS: &[&str] = &["Head of Sales", "Account executive", "Partner manager"];

/// Sales CRM screen (`crm`).
#[derive(IntoElement)]
pub struct CrmScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl CrmScreen {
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

    pub fn workspace(mut self, name: impl Into<SharedString>) -> Self {
        self.workspace = name.into();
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

impl RenderOnce for CrmScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CrmState::default());
        let snap = state.read(cx);
        let view = snap.view;
        let starred = snap.starred;
        let role = ROLE_VIEWS[snap.role_idx % ROLE_VIEWS.len()];
        let toast = snap.toast.clone();

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Companies", "icons/building-2.svg"),
            ShellNavItem::new("Deals", "icons/briefcase.svg").count(10),
            ShellNavItem::new("Contacts", "icons/users.svg"),
            ShellNavItem::new("Renewals", "icons/repeat.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Pipelines",
            vec![
                ShellNavItem::new("Enterprise", "icons/layers.svg"),
                ShellNavItem::new("Mid-market", "icons/trending-up.svg"),
                ShellNavItem::new("Self-serve", "icons/zap.svg"),
            ],
        )];

        // Top breadcrumb + role switcher + favorite star.
        let st_role = state.clone();
        let st_star = state.clone();
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .pl(px(20.))
            .pr(px(16.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .child(
                        svg()
                            .path("icons/briefcase.svg")
                            .size(px(15.))
                            .text_color(look.muted),
                    )
                    .child(div().text_color(look.muted).child("Sales"))
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-role")))
                            .h(px(26.))
                            .px(px(6.))
                            .ml(px(-6.))
                            .rounded(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .on_click(move |_, _, cx| {
                                st_role.update(cx, |st, cx| {
                                    st.role_idx = (st.role_idx + 1) % ROLE_VIEWS.len();
                                    cx.notify();
                                });
                            })
                            .child(role)
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            ),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-star")))
                    .size(px(26.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| {
                        st_star.update(cx, |st, cx| {
                            st.starred = !st.starred;
                            st.toast = Some(
                                if st.starred {
                                    "Added to favorites"
                                } else {
                                    "Removed from favorites"
                                }
                                .into(),
                            );
                            cx.notify();
                        });
                    })
                    .child(
                        svg()
                            .path("icons/star.svg")
                            .size(px(15.))
                            .text_color(if starred { hex(0xe8b000) } else { look.muted }),
                    ),
            );

        // Open view tabs bar.
        let mut tabs_bar = div()
            .flex_none()
            .px(px(14.))
            .pb(px(12.))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path("icons/plus.svg")
                            .size(px(15.))
                            .text_color(look.muted),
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
                            .path("icons/list.svg")
                            .size(px(15.))
                            .text_color(look.muted),
                    ),
            )
            .child(div().w(px(1.)).h(px(18.)).mx(px(6.)).bg(look.line));

        for (i, tab) in CrmView::ALL.into_iter().enumerate() {
            let active = tab == view;
            let st_tab = state.clone();
            tabs_bar = tabs_bar.child(
                div()
                    .id((SharedString::from(format!("{id_str}-tab")), i))
                    .h(px(32.))
                    .pl(px(10.))
                    .pr(px(12.))
                    .rounded(px(9.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip).text_color(look.ink))
                    .when(!active, |el| {
                        el.text_color(look.muted)
                            .hover(|s| s.bg(look.hover).text_color(look.ink))
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .when(active, |el| el.font_weight(FontWeight::MEDIUM))
                    .on_click(move |_, _, cx| {
                        st_tab.update(cx, |st, cx| {
                            st.view = tab;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(5.))
                            .bg(hex(tab.badge_color()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(hex(0xffffff))
                            .child(tab.badge_letter()),
                    )
                    .child(tab.label()),
            );
        }

        // Table card.
        let mut table_card = div()
            .flex_1()
            .min_h_0()
            .mx(px(12.))
            .mb(px(12.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col();

        if self.loading {
            let mut skel_rows = div().p(px(14.)).flex().flex_col().gap(px(12.));
            for i in 0..8 {
                let w = 80. + ((i * 23) % 60) as f32;
                skel_rows = skel_rows.child(
                    div()
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(
                            Skeleton::new()
                                .width(px(16.))
                                .height(px(16.))
                                .radius(px(5.)),
                        )
                        .child(Skeleton::new().width(px(w)).height(px(10.)))
                        .child(
                            Skeleton::new()
                                .width(px(72.))
                                .height(px(20.))
                                .radius(px(5.)),
                        )
                        .child(Skeleton::new().width(px(104.)).height(px(10.)))
                        .child(Skeleton::new().width(px(80.)).height(px(10.)))
                        .child(Skeleton::new().width(px(64.)).height(px(10.))),
                );
            }
            table_card = table_card.child(skel_rows);
        } else if self.empty {
            let (title, text, action, icon) = view.empty_copy();
            let st_add = state.clone();
            table_card = table_card.justify_center().items_center().p(px(32.)).child(
                EmptyState::new(title)
                    .icon(ButtonIcon::path(icon))
                    .text(text)
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-add")))
                            .label(action)
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .on_click(move |_, _, cx| {
                                st_add.update(cx, |st, cx| {
                                    st.toast = Some("New record added".into());
                                    cx.notify();
                                });
                            }),
                    ),
            );
        } else {
            let (cols, rows) = build_view_table(view);
            let table = DataTable::new(
                SharedString::from(format!("{id_str}-dt-{}", view.label())),
                view.label(),
                cols,
                rows,
            )
            .tag_tones(crm_tag_tones())
            .w(px(876.));
            table_card = table_card.child(table);
        }

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Companies")
            .nav(nav)
            .groups(groups)
            .no_header()
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(top_bar)
                    .child(tabs_bar)
                    .child(table_card),
            );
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
            CrmScreen::new("crm-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_crm_light_dark_and_empty(cx: &mut TestAppContext) {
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
