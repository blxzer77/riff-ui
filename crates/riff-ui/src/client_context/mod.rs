//! riff-uiux `ClientContext`: multi-client workspace with live KPI sparklines,
//! segmented tabs (Context, Reports, Financials, Settings), live search, kind
//! filter dropdown, rich context composer with `@` report mentions and file
//! attachments, interactive timeline, client switcher + creation, and settings.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui_kit::base::input::{
    Input, InputAccessibility, InputEditorStyle, InputEvent, InputState, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, BoxShadow, Context, CursorStyle, Edges, ElementId,
    Entity, FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, MouseButton,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    TestSupportExt as _, Window, canvas, deferred, div, font, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, px,
};
use smallvec::smallvec;
use swash::zeno::{Mask, Origin, Style, Transform};
use unicode_segmentation::UnicodeSegmentation;

use crate::paint::{format_grouped, hex, tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

const NEW_CLIENT_COLORS: [u32; 4] = [0xa651f0, 0xc21f78, 0x0a85b8, 0x8f6c00];

const STRIPE_S_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

/// Person author in [`ClientContext`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextPerson {
    pub name: SharedString,
    pub avatar: Option<SharedString>,
}

impl ContextPerson {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            avatar: None,
        }
    }

    pub fn avatar(mut self, src: impl Into<SharedString>) -> Self {
        self.avatar = Some(src.into());
        self
    }
}

/// Brand mark tile for a client.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientMark {
    pub letter: SharedString,
    pub bg: Hsla,
    pub fg: Hsla,
}

impl ClientMark {
    pub fn new(letter: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Self {
        Self {
            letter: letter.into(),
            bg,
            fg,
        }
    }
}

/// One live KPI card + sparkline row.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientKpi {
    pub label: SharedString,
    pub value: SharedString,
    pub previous: Option<SharedString>,
    pub delta: f64,
    pub points: Vec<f32>,
    pub color: Hsla,
}

impl ClientKpi {
    pub fn new(
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        points: impl IntoIterator<Item = f32>,
        color: Hsla,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            previous: None,
            delta: 0.0,
            points: points.into_iter().collect(),
            color,
        }
    }

    pub fn previous(mut self, prev: impl Into<SharedString>) -> Self {
        self.previous = Some(prev.into());
        self
    }

    pub fn delta(mut self, delta: f64) -> Self {
        self.delta = delta;
        self
    }
}

/// One generated report shown in the Reports tab and mentionable via `@`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientReport {
    pub name: SharedString,
    pub when: Option<SharedString>,
    pub summary: Option<SharedString>,
}

impl ClientReport {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            when: None,
            summary: None,
        }
    }

    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = Some(when.into());
        self
    }

    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }
}

/// File badge type in [`ContextFile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextFileKind {
    Pdf,
    Xlsx,
    Csv,
    Doc,
}

impl ContextFileKind {
    fn color(self) -> Hsla {
        match self {
            Self::Pdf => hex(0xf04438),
            Self::Xlsx => hex(0x1e8a4f),
            Self::Csv => hex(0x14b3f0),
            Self::Doc => hex(0x4fb0fe),
        }
    }
}

/// One attached file in a timeline entry or composer draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextFile {
    pub name: SharedString,
    pub kind: ContextFileKind,
}

impl ContextFile {
    pub fn new(name: impl Into<SharedString>, kind: ContextFileKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// Timeline entry payload matching `client-context.tsx`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextEntryKind {
    Note {
        author: ContextPerson,
        text: SharedString,
    },
    Report {
        author: ContextPerson,
        report: SharedString,
    },
    Files {
        author: ContextPerson,
        files: Vec<ContextFile>,
        text: Option<SharedString>,
    },
    Integration {
        app: SharedString,
        connected: bool,
    },
}

/// One timeline entry in a client's context feed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextEntry {
    pub id: SharedString,
    pub when: Option<SharedString>,
    pub kind: ContextEntryKind,
}

impl ContextEntry {
    pub fn note(
        id: impl Into<SharedString>,
        author: ContextPerson,
        when: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            when: Some(when.into()),
            kind: ContextEntryKind::Note {
                author,
                text: text.into(),
            },
        }
    }

    pub fn report(
        id: impl Into<SharedString>,
        author: ContextPerson,
        when: impl Into<SharedString>,
        report: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            when: Some(when.into()),
            kind: ContextEntryKind::Report {
                author,
                report: report.into(),
            },
        }
    }

    pub fn files(
        id: impl Into<SharedString>,
        author: ContextPerson,
        when: impl Into<SharedString>,
        files: impl IntoIterator<Item = ContextFile>,
        text: Option<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            when: Some(when.into()),
            kind: ContextEntryKind::Files {
                author,
                files: files.into_iter().collect(),
                text,
            },
        }
    }

    pub fn integration(
        id: impl Into<SharedString>,
        when: impl Into<SharedString>,
        app: impl Into<SharedString>,
        connected: bool,
    ) -> Self {
        Self {
            id: id.into(),
            when: Some(when.into()),
            kind: ContextEntryKind::Integration {
                app: app.into(),
                connected,
            },
        }
    }

    fn filter_kind(&self) -> ContextFilter {
        match self.kind {
            ContextEntryKind::Note { .. } => ContextFilter::Note,
            ContextEntryKind::Report { .. } => ContextFilter::Report,
            ContextEntryKind::Files { .. } => ContextFilter::Files,
            ContextEntryKind::Integration { .. } => ContextFilter::Integration,
        }
    }

    fn author_name(&self) -> Option<&str> {
        match &self.kind {
            ContextEntryKind::Note { author, .. }
            | ContextEntryKind::Report { author, .. }
            | ContextEntryKind::Files { author, .. } => Some(author.name.as_ref()),
            ContextEntryKind::Integration { .. } => None,
        }
    }
}

/// One client workspace in [`ClientContext`].
#[derive(Clone, Debug, PartialEq)]
pub struct ContextClient {
    pub id: SharedString,
    pub name: SharedString,
    pub meta: Option<SharedString>,
    pub mark: ClientMark,
    pub kpis: Vec<ClientKpi>,
    pub reports: Vec<ClientReport>,
    pub context: Vec<ContextEntry>,
}

/// Active section tab in [`ClientContext`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClientTab {
    #[default]
    Context,
    Reports,
    Financials,
    Settings,
}

impl ClientTab {
    const ALL: [Self; 4] = [
        Self::Context,
        Self::Reports,
        Self::Financials,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Context => "Context",
            Self::Reports => "Reports",
            Self::Financials => "Financials",
            Self::Settings => "Settings",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s {
            "context" => Some(Self::Context),
            "reports" => Some(Self::Reports),
            "financials" => Some(Self::Financials),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

/// Kind filter on the Context timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContextFilter {
    #[default]
    All,
    Note,
    Files,
    Report,
    Integration,
}

impl ContextFilter {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Note,
        Self::Files,
        Self::Report,
        Self::Integration,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Note => "Notes",
            Self::Files => "Files",
            Self::Report => "Reports",
            Self::Integration => "Integrations",
        }
    }
}

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ClientContextPin {
    pub client_id: Option<SharedString>,
    pub tab: Option<ClientTab>,
    pub open_report: Option<SharedString>,
    pub active_kpi: Option<SharedString>,
}

pub type AddContextHandler =
    Rc<dyn Fn(&str, &str, &[ContextFile], &mut Window, &mut App) + 'static>;
pub type CreateClientHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

fn sample_attachments() -> [ContextFile; 3] {
    [
        ContextFile::new("board-deck-Q3.pdf", ContextFileKind::Pdf),
        ContextFile::new("pipeline-export.csv", ContextFileKind::Csv),
        ContextFile::new("headcount.xlsx", ContextFileKind::Xlsx),
    ]
}

/// Default current user (`Sofia Lind`, initials-ready).
pub fn default_me() -> ContextPerson {
    ContextPerson::new("Sofia Lind")
}

/// Default 3 demo clients matching `client-context.tsx` (initials-ready without external URLs).
pub fn default_clients() -> Vec<ContextClient> {
    let lena = ContextPerson::new("Lena Hart");
    let jonas = ContextPerson::new("Jonas Weber");
    let mara = ContextPerson::new("Mara Novak");
    let theo = ContextPerson::new("Theo Brandt");

    vec![
        ContextClient {
            id: "northwind".into(),
            name: "Northwind Logistics".into(),
            meta: Some("Northwind Logistics GmbH · EUR · Fiscal year ends Dec 31".into()),
            mark: ClientMark::new("N", hex(0x0190fe), hex(0xffffff)),
            kpis: vec![
                ClientKpi::new(
                    "MRR",
                    "€48.2k",
                    [31., 33., 32., 35., 36., 35., 38., 40., 41., 44.],
                    hex(0x4fb0fe),
                )
                .previous("€44.9k")
                .delta(7.4),
                ClientKpi::new(
                    "Cash",
                    "€612k",
                    [44., 43., 43., 41., 40., 41., 38., 37., 36., 35.],
                    hex(0x14b3f0),
                )
                .previous("€648k")
                .delta(-5.6),
                ClientKpi::new(
                    "Gross margin",
                    "64.1%",
                    [30., 31., 30., 32., 31., 33., 32., 33., 34., 34.],
                    hex(0xa651f0),
                )
                .previous("62.8%")
                .delta(1.3),
                ClientKpi::new(
                    "Net burn",
                    "€36.0k",
                    [42., 41., 43., 40., 39., 38., 39., 36., 35., 33.],
                    hex(0xee3e9e),
                )
                .previous("€41.5k")
                .delta(-13.3),
            ],
            reports: vec![
                ClientReport::new("Monthly P&L")
                    .when("1d ago")
                    .summary("Revenue up 7% on the new Hamburg routes; freight costs flat, so margin improved by 1.3 points."),
                ClientReport::new("Cash runway")
                    .when("6d ago")
                    .summary("17 months at the current burn. The Q1 fleet lease pushes it to 15 if signed in January."),
                ClientReport::new("Board pack Q3")
                    .when("2w ago")
                    .summary("Highlights, KPIs and the three decisions for the board: pricing, fleet lease and the Nordics pilot."),
            ],
            context: vec![
                ContextEntry::note(
                    "n1",
                    lena.clone(),
                    "today",
                    "CFO wants every figure in the @Monthly P&L in EUR, also for the Danish entity – no converted totals.",
                ),
                ContextEntry::report("n2", jonas.clone(), "1d ago", "Monthly P&L"),
                ContextEntry::files(
                    "n3",
                    jonas,
                    "2d ago",
                    [
                        ContextFile::new("budget-2027.pdf", ContextFileKind::Pdf),
                        ContextFile::new("fleet-costs-Q3.xlsx", ContextFileKind::Xlsx),
                    ],
                    None,
                ),
                ContextEntry::note(
                    "n4",
                    lena,
                    "4d ago",
                    "Renewal talks start in November. They'll ask for a lower rate if the Nordics pilot slips – keep the @Cash runway current.",
                ),
                ContextEntry::integration("n5", "1w ago", "Stripe", true),
            ],
        },
        ContextClient {
            id: "lumen".into(),
            name: "Lumen Labs".into(),
            meta: Some("Lumen Labs, Inc. · GBP · Fiscal year ends Mar 31".into()),
            mark: ClientMark::new("L", hex(0xf28a2e), hex(0xffffff)),
            kpis: vec![
                ClientKpi::new(
                    "ARR",
                    "£1.84m",
                    [20., 22., 23., 25., 27., 28., 30., 33., 35., 38.],
                    hex(0x4fb0fe),
                )
                .previous("£1.62m")
                .delta(13.6),
                ClientKpi::new(
                    "Cash",
                    "£980k",
                    [46., 45., 43., 42., 41., 40., 38., 37., 36., 35.],
                    hex(0x14b3f0),
                )
                .previous("£1.06m")
                .delta(-7.5),
                ClientKpi::new(
                    "Gross margin",
                    "78.0%",
                    [36., 36., 37., 36., 37., 37., 38., 37., 38., 38.],
                    hex(0xa651f0),
                )
                .previous("77.2%")
                .delta(0.8),
                ClientKpi::new(
                    "Runway",
                    "17 mo",
                    [40., 39., 39., 38., 37., 37., 36., 35., 35., 34.],
                    hex(0xee3e9e),
                )
                .previous("18 mo")
                .delta(-5.6),
            ],
            reports: vec![
                ClientReport::new("Runway forecast")
                    .when("today")
                    .summary("Hiring four engineers in Q1 shortens the runway from 19 to 17 months."),
            ],
            context: vec![
                ContextEntry::report("l1", mara.clone(), "today", "Runway forecast"),
                ContextEntry::note(
                    "l2",
                    mara,
                    "2d ago",
                    "Hiring plan adds four engineers in Q1 – reflect it in the @Runway forecast before the board meeting.",
                ),
                ContextEntry::files(
                    "l3",
                    theo.clone(),
                    "4d ago",
                    [ContextFile::new("hiring-plan.doc", ContextFileKind::Doc)],
                    None,
                ),
            ],
        },
        ContextClient {
            id: "halcyon".into(),
            name: "Halcyon Health".into(),
            meta: Some("Halcyon Health Ltd · USD · Fiscal year ends Jun 30".into()),
            mark: ClientMark::new("H", hex(0x0b8576), hex(0xffffff)),
            kpis: vec![
                ClientKpi::new(
                    "Revenue",
                    "$212k",
                    [30., 29., 31., 33., 32., 34., 35., 34., 36., 37.],
                    hex(0x4fb0fe),
                )
                .previous("$198k")
                .delta(7.1),
                ClientKpi::new(
                    "Cash",
                    "$1.21m",
                    [38., 38., 39., 38., 39., 40., 39., 40., 41., 41.],
                    hex(0x14b3f0),
                )
                .previous("$1.19m")
                .delta(1.7),
                ClientKpi::new(
                    "Gross margin",
                    "58.3%",
                    [36., 35., 36., 35., 35., 34., 35., 34., 34., 33.],
                    hex(0xa651f0),
                )
                .previous("59.0%")
                .delta(-0.7),
                ClientKpi::new(
                    "Net profit",
                    "$18.4k",
                    [20., 21., 19., 22., 24., 23., 26., 27., 29., 31.],
                    hex(0xee3e9e),
                )
                .previous("$12.0k")
                .delta(53.3),
            ],
            reports: vec![
                ClientReport::new("Clinic margins")
                    .when("3d ago")
                    .summary("Two of nine clinics run below 40% margin; both opened this year."),
            ],
            context: vec![
                ContextEntry::note(
                    "h1",
                    theo,
                    "yesterday",
                    "New clinics need 12 months before they count in the @Clinic margins comparison.",
                ),
                ContextEntry::integration("h2", "2w ago", "Stripe", true),
            ],
        },
    ]
}

pub(crate) fn first_letter(s: &str) -> String {
    s.trim()
        .graphemes(true)
        .next()
        .map(str::to_uppercase)
        .unwrap_or_default()
}

pub(crate) fn entry_matches_query(entry: &ContextEntry, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let hay = match &entry.kind {
        ContextEntryKind::Note { author, text } => {
            format!("{} {}", author.name, text)
        }
        ContextEntryKind::Report { author, report } => {
            format!("{} {}", author.name, report)
        }
        ContextEntryKind::Files {
            author,
            files,
            text,
        } => {
            let fnames: Vec<&str> = files.iter().map(|f| f.name.as_ref()).collect();
            format!(
                "{} {} {}",
                author.name,
                text.as_deref().unwrap_or(""),
                fnames.join(" ")
            )
        }
        ContextEntryKind::Integration { app, .. } => app.to_string(),
    };
    hay.to_lowercase().contains(&q)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoteSegment {
    Text(String),
    Mention(String),
}

/// Splits a note into plain text runs and `@ReportName` mentions (longest report name wins).
pub(crate) fn split_mentions(text: &str, reports: &[String]) -> Vec<NoteSegment> {
    if reports.is_empty() {
        return vec![NoteSegment::Text(text.to_owned())];
    }
    let mut sorted: Vec<&str> = reports.iter().map(String::as_str).collect();
    sorted.sort_by_key(|r| std::cmp::Reverse(r.len()));

    let mut out = Vec::new();
    let mut rest = text;
    let mut plain = String::new();
    while !rest.is_empty() {
        if let Some(after_at) = rest.strip_prefix('@')
            && let Some(&matched) = sorted.iter().find(|&&r| after_at.starts_with(r))
        {
            if !plain.is_empty() {
                out.push(NoteSegment::Text(std::mem::take(&mut plain)));
            }
            out.push(NoteSegment::Mention(matched.to_owned()));
            rest = &after_at[matched.len()..];
            continue;
        }
        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            plain.push(ch);
            rest = chars.as_str();
        }
    }
    if !plain.is_empty() {
        out.push(NoteSegment::Text(plain));
    }
    out
}

pub(crate) fn format_delta(delta: f64) -> String {
    let sign = if delta >= 0.0 { "+" } else { "−" };
    format!("{sign}{:.1}%", delta.abs())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenMenu {
    Client,
    Filter,
}

struct WorkspaceState {
    clients: Vec<ContextClient>,
    active_id: String,
    tab: ClientTab,
    selected_kpi: Option<String>,
    open_report: Option<String>,
    filter: ContextFilter,
    open_menu: Option<OpenMenu>,
    creating_client: bool,
    attached: Vec<ContextFile>,
    sync_status: BTreeMap<String, String>,
    report_when: BTreeMap<String, String>,
    settings: BTreeMap<(String, &'static str), bool>,
    next_seq: usize,
    root_width: Cell<Pixels>,
    search_input: Entity<InputState>,
    composer_input: Entity<TextareaState>,
    new_client_input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

fn stripe_icon_image() -> Arc<RenderImage> {
    static CACHE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let size = 64u32;
            let s = size as f32;
            let scale = s / 24.0;
            let r = 6.0 * scale;
            let mut buf = vec![0u8; (size * size * 4) as usize];

            // Rounded rect background #635BFF (BGRA: 0xFF, 0x5B, 0x63)
            for y in 0..size {
                for x in 0..size {
                    let fx = x as f32 + 0.5;
                    let fy = y as f32 + 0.5;
                    let dx = (r - fx).max(fx - (s - r)).max(0.0);
                    let dy = (r - fy).max(fy - (s - r)).max(0.0);
                    let dist = (dx * dx + dy * dy).sqrt() - r;
                    let cov = (0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let idx = ((y * size + x) * 4) as usize;
                        buf[idx] = 0xff;
                        buf[idx + 1] = 0x5b;
                        buf[idx + 2] = 0x63;
                        buf[idx + 3] = (cov * 255.0).round() as u8;
                    }
                }
            }

            // White S glyph: transform="translate(5 5) scale(0.5833)" in 24x24 viewBox
            let mut mask = vec![0u8; (size * size) as usize];
            let tf = Transform::scale(0.5833 * scale, 0.5833 * scale)
                .then(&Transform::translation(5.0 * scale, 5.0 * scale));
            Mask::new(STRIPE_S_PATH)
                .size(size, size)
                .origin(Origin::TopLeft)
                .transform(Some(tf))
                .style(Style::Fill(swash::zeno::Fill::NonZero))
                .render_into(&mut mask, None);

            for (i, &cov) in mask.iter().enumerate() {
                let a = cov as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let p = i * 4;
                let inv = 1.0 - a;
                buf[p] = (buf[p] as f32 * inv + 255.0 * a).round() as u8;
                buf[p + 1] = (buf[p + 1] as f32 * inv + 255.0 * a).round() as u8;
                buf[p + 2] = (buf[p + 2] as f32 * inv + 255.0 * a).round() as u8;
            }

            let rgba_img = image::RgbaImage::from_raw(size, size, buf).expect("stripe image");
            let frame = image::Frame::new(rgba_img);
            Arc::new(RenderImage::new(smallvec![frame]))
        })
        .clone()
}

fn stripe_glyph(size_px: Pixels) -> AnyElement {
    img(ImageSource::Render(stripe_icon_image()))
        .flex_none()
        .w(size_px)
        .h(size_px)
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

fn svg_icon(
    size_px: f32,
    color: Hsla,
    paint: impl Fn(&mut Window, Bounds<Pixels>) + 'static,
) -> AnyElement {
    let _ = color;
    div()
        .flex_none()
        .w(px(size_px))
        .h(px(size_px))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| paint(window, b),
            )
            .size_full(),
        )
        .into_any_element()
}

fn pt24(b: Bounds<Pixels>, x: f32, y: f32) -> gpui_kit::Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 24.0),
        b.origin.y + b.size.height * (y / 24.0),
    )
}

fn refresh_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut arc = PathBuilder::stroke(px(1.5));
        let steps = 20;
        let start = -std::f32::consts::FRAC_PI_4;
        let end = start + std::f32::consts::TAU * 0.85;
        for i in 0..=steps {
            let a = start + (end - start) * (i as f32 / steps as f32);
            let p = pt24(b, 12.0 + a.cos() * 7.5, 12.0 + a.sin() * 7.5);
            if i == 0 {
                arc.move_to(p);
            } else {
                arc.line_to(p);
            }
        }
        if let Ok(p) = arc.build() {
            w.paint_path(p, color);
        }
        let mut head = PathBuilder::stroke(px(1.5));
        head.move_to(pt24(b, 20.0, 4.0));
        head.line_to(pt24(b, 20.0, 9.0));
        head.line_to(pt24(b, 15.0, 9.0));
        if let Ok(p) = head.build() {
            w.paint_path(p, color);
        }
    })
}

fn chevrons_ud_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut up = PathBuilder::stroke(px(1.5));
        up.move_to(pt24(b, 8.0, 9.0));
        up.line_to(pt24(b, 12.0, 5.0));
        up.line_to(pt24(b, 16.0, 9.0));
        if let Ok(p) = up.build() {
            w.paint_path(p, color);
        }
        let mut dn = PathBuilder::stroke(px(1.5));
        dn.move_to(pt24(b, 8.0, 15.0));
        dn.line_to(pt24(b, 12.0, 19.0));
        dn.line_to(pt24(b, 16.0, 15.0));
        if let Ok(p) = dn.build() {
            w.paint_path(p, color);
        }
    })
}

fn chevron_icon(size: f32, color: Hsla, open: bool) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut pb = PathBuilder::stroke(px(1.5));
        if open {
            pb.move_to(pt24(b, 7.0, 14.0));
            pb.line_to(pt24(b, 12.0, 9.0));
            pb.line_to(pt24(b, 17.0, 14.0));
        } else {
            pb.move_to(pt24(b, 7.0, 10.0));
            pb.line_to(pt24(b, 12.0, 15.0));
            pb.line_to(pt24(b, 17.0, 10.0));
        }
        if let Ok(p) = pb.build() {
            w.paint_path(p, color);
        }
    })
}

fn check_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut pb = PathBuilder::stroke(px(1.6));
        pb.move_to(pt24(b, 5.0, 12.5));
        pb.line_to(pt24(b, 9.5, 17.0));
        pb.line_to(pt24(b, 19.0, 7.5));
        if let Ok(p) = pb.build() {
            w.paint_path(p, color);
        }
    })
}

fn plus_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut v = PathBuilder::stroke(px(1.6));
        v.move_to(pt24(b, 12.0, 5.0));
        v.line_to(pt24(b, 12.0, 19.0));
        if let Ok(p) = v.build() {
            w.paint_path(p, color);
        }
        let mut h = PathBuilder::stroke(px(1.6));
        h.move_to(pt24(b, 5.0, 12.0));
        h.line_to(pt24(b, 19.0, 12.0));
        if let Ok(p) = h.build() {
            w.paint_path(p, color);
        }
    })
}

fn close_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut a = PathBuilder::stroke(px(1.5));
        a.move_to(pt24(b, 6.0, 6.0));
        a.line_to(pt24(b, 18.0, 18.0));
        if let Ok(p) = a.build() {
            w.paint_path(p, color);
        }
        let mut c = PathBuilder::stroke(px(1.5));
        c.move_to(pt24(b, 18.0, 6.0));
        c.line_to(pt24(b, 6.0, 18.0));
        if let Ok(p) = c.build() {
            w.paint_path(p, color);
        }
    })
}

fn search_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut c = PathBuilder::stroke(px(1.5));
        for i in 0..=20 {
            let a = (i as f32 / 20.0) * std::f32::consts::TAU;
            let p = pt24(b, 11.0 + a.cos() * 6.5, 11.0 + a.sin() * 6.5);
            if i == 0 {
                c.move_to(p);
            } else {
                c.line_to(p);
            }
        }
        c.close();
        if let Ok(p) = c.build() {
            w.paint_path(p, color);
        }
        let mut h = PathBuilder::stroke(px(1.5));
        h.move_to(pt24(b, 16.0, 16.0));
        h.line_to(pt24(b, 20.0, 20.0));
        if let Ok(p) = h.build() {
            w.paint_path(p, color);
        }
    })
}

fn filter_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        for &(x1, x2, y) in &[(4.0, 20.0, 6.0), (7.0, 17.0, 12.0), (10.0, 14.0, 18.0)] {
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(pt24(b, x1, y));
            pb.line_to(pt24(b, x2, y));
            if let Ok(p) = pb.build() {
                w.paint_path(p, color);
            }
        }
    })
}

fn paperclip_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(pt24(b, 20.0, 11.5));
        pb.line_to(pt24(b, 11.8, 19.7));
        pb.line_to(pt24(b, 7.2, 20.5));
        pb.line_to(pt24(b, 4.7, 18.0));
        pb.line_to(pt24(b, 4.7, 13.4));
        pb.line_to(pt24(b, 13.2, 4.9));
        pb.line_to(pt24(b, 16.5, 4.5));
        pb.line_to(pt24(b, 18.5, 6.5));
        pb.line_to(pt24(b, 18.1, 9.8));
        pb.line_to(pt24(b, 10.0, 17.9));
        pb.line_to(pt24(b, 8.2, 17.9));
        pb.line_to(pt24(b, 7.6, 16.1));
        pb.line_to(pt24(b, 15.0, 8.7));
        if let Ok(p) = pb.build() {
            w.paint_path(p, color);
        }
    })
}

fn chat_node_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(pt24(b, 5.0, 5.0));
        pb.line_to(pt24(b, 19.0, 5.0));
        pb.line_to(pt24(b, 19.0, 15.0));
        pb.line_to(pt24(b, 9.0, 15.0));
        pb.line_to(pt24(b, 5.0, 19.0));
        pb.close();
        if let Ok(p) = pb.build() {
            w.paint_path(p, color);
        }
    })
}

fn bars_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        for &(x, top) in &[(5.0, 11.0), (12.0, 5.0), (19.0, 13.0)] {
            let mut pb = PathBuilder::stroke(px(1.6));
            pb.move_to(pt24(b, x, 19.0));
            pb.line_to(pt24(b, x, top));
            if let Ok(p) = pb.build() {
                w.paint_path(p, color);
            }
        }
    })
}

fn layers_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut top = PathBuilder::stroke(px(1.5));
        top.move_to(pt24(b, 12.0, 4.0));
        top.line_to(pt24(b, 20.0, 8.0));
        top.line_to(pt24(b, 12.0, 12.0));
        top.line_to(pt24(b, 4.0, 8.0));
        top.close();
        if let Ok(p) = top.build() {
            w.paint_path(p, color);
        }
        for &y in &[12.0, 16.0] {
            let mut row = PathBuilder::stroke(px(1.5));
            row.move_to(pt24(b, 4.0, y));
            row.line_to(pt24(b, 12.0, y + 4.0));
            row.line_to(pt24(b, 20.0, y));
            if let Ok(p) = row.build() {
                w.paint_path(p, color);
            }
        }
    })
}

fn doc_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(pt24(b, 6.5, 3.5));
        pb.line_to(pt24(b, 14.0, 3.5));
        pb.line_to(pt24(b, 18.0, 7.5));
        pb.line_to(pt24(b, 18.0, 20.5));
        pb.line_to(pt24(b, 6.5, 20.5));
        pb.close();
        if let Ok(p) = pb.build() {
            w.paint_path(p, color);
        }
        let mut fold = PathBuilder::stroke(px(1.4));
        fold.move_to(pt24(b, 14.0, 3.5));
        fold.line_to(pt24(b, 14.0, 8.0));
        fold.line_to(pt24(b, 18.0, 8.0));
        if let Ok(p) = fold.build() {
            w.paint_path(p, color);
        }
    })
}

fn at_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut c = PathBuilder::stroke(px(1.5));
        for i in 0..=16 {
            let a = (i as f32 / 16.0) * std::f32::consts::TAU;
            let p = pt24(b, 12.0 + a.cos() * 3.5, 12.0 + a.sin() * 3.5);
            if i == 0 {
                c.move_to(p);
            } else {
                c.line_to(p);
            }
        }
        c.close();
        if let Ok(p) = c.build() {
            w.paint_path(p, color);
        }
        let mut outer = PathBuilder::stroke(px(1.5));
        for i in 0..=20 {
            let a = 0.7 + (i as f32 / 20.0) * (std::f32::consts::TAU - 1.0);
            let p = pt24(b, 12.0 + a.cos() * 8.2, 12.0 + a.sin() * 8.2);
            if i == 0 {
                outer.move_to(p);
            } else {
                outer.line_to(p);
            }
        }
        if let Ok(p) = outer.build() {
            w.paint_path(p, color);
        }
    })
}

fn trash_icon(size: f32, color: Hsla) -> AnyElement {
    svg_icon(size, color, move |w, b| {
        let mut top = PathBuilder::stroke(px(1.5));
        top.move_to(pt24(b, 5.0, 7.0));
        top.line_to(pt24(b, 19.0, 7.0));
        if let Ok(p) = top.build() {
            w.paint_path(p, color);
        }
        let mut cap = PathBuilder::stroke(px(1.5));
        cap.move_to(pt24(b, 10.0, 7.0));
        cap.line_to(pt24(b, 10.0, 5.0));
        cap.line_to(pt24(b, 14.0, 5.0));
        cap.line_to(pt24(b, 14.0, 7.0));
        if let Ok(p) = cap.build() {
            w.paint_path(p, color);
        }
        let mut body = PathBuilder::stroke(px(1.5));
        body.move_to(pt24(b, 7.0, 7.0));
        body.line_to(pt24(b, 8.0, 19.0));
        body.line_to(pt24(b, 16.0, 19.0));
        body.line_to(pt24(b, 17.0, 7.0));
        if let Ok(p) = body.build() {
            w.paint_path(p, color);
        }
    })
}

fn file_badge_icon(kind: ContextFileKind, look: &Look) -> AnyElement {
    let fill_col = look.node_card;
    let stroke_col = look.line_strong;
    let badge_col = kind.color();
    div()
        .flex_none()
        .w(px(12.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, w: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 18.0),
                        )
                    };
                    let mut fill = PathBuilder::fill();
                    fill.move_to(pt(2.0, 1.5));
                    fill.line_to(pt(9.5, 1.5));
                    fill.line_to(pt(13.5, 5.5));
                    fill.line_to(pt(13.5, 16.5));
                    fill.line_to(pt(2.0, 16.5));
                    fill.close();
                    if let Ok(p) = fill.build() {
                        w.paint_path(p, fill_col);
                    }
                    let mut outline = PathBuilder::stroke(px(1.0));
                    outline.move_to(pt(2.0, 1.5));
                    outline.line_to(pt(9.5, 1.5));
                    outline.line_to(pt(13.5, 5.5));
                    outline.line_to(pt(13.5, 16.5));
                    outline.line_to(pt(2.0, 16.5));
                    outline.close();
                    if let Ok(p) = outline.build() {
                        w.paint_path(p, stroke_col);
                    }
                    let mut fold = PathBuilder::stroke(px(1.0));
                    fold.move_to(pt(9.5, 1.5));
                    fold.line_to(pt(9.5, 5.5));
                    fold.line_to(pt(13.5, 5.5));
                    if let Ok(p) = fold.build() {
                        w.paint_path(p, stroke_col);
                    }
                    let mut tag = PathBuilder::fill();
                    tag.move_to(pt(0.5, 9.5));
                    tag.line_to(pt(10.5, 9.5));
                    tag.line_to(pt(10.5, 14.5));
                    tag.line_to(pt(0.5, 14.5));
                    tag.close();
                    if let Ok(p) = tag.build() {
                        w.paint_path(p, badge_col);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn sparkline(points: Vec<f32>, color: Hsla, wide: bool) -> AnyElement {
    let w_px = if wide { 84.0 } else { 56.0 };
    let vb_w = if wide { 96.0 } else { 64.0 };
    let vb_h = 24.0;
    let pts: Vec<f32> = points.into_iter().filter(|v| v.is_finite()).collect();
    div()
        .flex_none()
        .w(px(w_px))
        .h(px(22.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    if pts.len() < 2 {
                        return;
                    }
                    let min = pts.iter().copied().fold(f32::INFINITY, f32::min);
                    let max = pts.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    let span = if (max - min).abs() < f32::EPSILON {
                        1.0
                    } else {
                        max - min
                    };
                    let coords: Vec<(f32, f32)> = pts
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let x = (i as f32 / (pts.len() - 1) as f32) * (vb_w - 4.0) + 2.0;
                            let y = 21.0 - ((v - min) / span) * 18.0;
                            (x, y)
                        })
                        .collect();
                    let to_pt = |(x, y): (f32, f32)| {
                        point(
                            b.origin.x + b.size.width * (x / vb_w),
                            b.origin.y + b.size.height * (y / vb_h),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    for (i, &c) in coords.iter().enumerate() {
                        let p = to_pt(c);
                        if i == 0 {
                            pb.move_to(p);
                        } else {
                            pb.line_to(p);
                        }
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    if let Some(&(lx, ly)) = coords.last() {
                        let rx = 2.4 * (b.size.width.as_f32() / vb_w);
                        let ry = 2.4 * (b.size.height.as_f32() / vb_h);
                        let center = to_pt((lx, ly));
                        let mut dot = PathBuilder::fill();
                        for i in 0..=16 {
                            let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                            let p = point(center.x + px(a.cos() * rx), center.y + px(a.sin() * ry));
                            if i == 0 {
                                dot.move_to(p);
                            } else {
                                dot.line_to(p);
                            }
                        }
                        dot.close();
                        if let Ok(p) = dot.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn client_mark_el(client: &ContextClient, size: f32, look: &Look) -> AnyElement {
    let letter = if client.mark.letter.is_empty() {
        first_letter(client.name.as_ref())
    } else {
        client.mark.letter.to_string()
    };
    div()
        .flex_none()
        .w(px(size))
        .h(px(size))
        .rounded(px(size * 0.30))
        .bg(client.mark.bg)
        .border_1()
        .border_color(look.mark_inset)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.5))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(size * 0.5))
        .text_color(client.mark.fg)
        .child(letter)
        .into_any_element()
}

fn avatar_el(person: &ContextPerson, size: f32, look: &Look) -> AnyElement {
    if let Some(src) = &person.avatar {
        return div()
            .flex_none()
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .overflow_hidden()
            .bg(look.inset)
            .child(img(src.clone()).size_full().object_fit(ObjectFit::Cover))
            .into_any_element();
    }
    div()
        .flex_none()
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(look.inset)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(size * 0.45))
        .text_color(look.text)
        .child(first_letter(person.name.as_ref()))
        .into_any_element()
}

fn render_highlighted_text(text: &str, query: &str, look: &Look) -> Vec<AnyElement> {
    let q = query.trim();
    if q.is_empty() {
        return vec![div().child(text.to_owned()).into_any_element()];
    }
    let lower_text = text.to_lowercase();
    let lower_q = q.to_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(pos) = lower_text[cursor..].find(&lower_q) {
        let abs = cursor + pos;
        if abs > cursor {
            out.push(div().child(text[cursor..abs].to_owned()).into_any_element());
        }
        let end = abs + lower_q.len();
        out.push(
            div()
                .rounded(px(3.))
                .bg(look.mark_bg)
                .child(text[abs..end].to_owned())
                .into_any_element(),
        );
        cursor = end;
    }
    if cursor < text.len() {
        out.push(div().child(text[cursor..].to_owned()).into_any_element());
    }
    out
}

/// Interactive client context workspace with KPIs, tabs, timeline, composer,
/// reports, financials, and settings.
#[derive(IntoElement)]
pub struct ClientContext {
    id: ElementId,
    clients: Vec<ContextClient>,
    me: ContextPerson,
    on_add_context: Option<AddContextHandler>,
    on_create_client: Option<CreateClientHandler>,
    pin: Option<ClientContextPin>,
}

impl ClientContext {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            clients: default_clients(),
            me: default_me(),
            on_add_context: None,
            on_create_client: None,
            pin: None,
        }
    }

    pub fn clients(mut self, clients: impl IntoIterator<Item = ContextClient>) -> Self {
        self.clients = clients.into_iter().collect();
        self
    }

    pub fn me(mut self, me: ContextPerson) -> Self {
        self.me = me;
        self
    }

    pub fn on_add_context(
        mut self,
        f: impl Fn(&str, &str, &[ContextFile], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add_context = Some(Rc::new(f));
        self
    }

    pub fn on_create_client(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_create_client = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ClientContextPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ClientContext {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let init_clients = self.clients.clone();
        let me = self.me.clone();
        let on_add = self.on_add_context.clone();
        let on_create = self.on_create_client.clone();

        if init_clients.is_empty() {
            return div()
                .id(self.id)
                .w_full()
                .max_w(MAX_WIDTH)
                .pb(px(6.))
                .px(px(6.))
                .rounded(look.tray_radius)
                .bg(look.tray)
                .font_family(theme.font_family)
                .text_size(px(13.))
                .text_color(look.ink)
                .child(
                    div()
                        .mt(px(6.))
                        .rounded(look.card_radius)
                        .bg(look.surface)
                        .shadow(look.card_shadow)
                        .py(px(40.))
                        .px(px(20.))
                        .flex()
                        .justify_center()
                        .text_color(look.muted)
                        .child("No clients yet."),
                );
        }

        let look_init = look.clone();
        let me_init = me.clone();
        let on_add_init = on_add.clone();
        let on_create_init = on_create.clone();
        let pin_init = pin.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let first_id = pin_init
                    .as_ref()
                    .and_then(|p| p.client_id.as_ref())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        init_clients
                            .first()
                            .map(|c| c.id.to_string())
                            .unwrap_or_default()
                    });
                let has_reports = init_clients
                    .iter()
                    .find(|c| c.id.as_ref() == first_id)
                    .or_else(|| init_clients.first())
                    .is_some_and(|c| !c.reports.is_empty());

                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search context".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });

                let composer_placeholder = if has_reports {
                    "Add a goal, request or decision – type @ to mention a report"
                } else {
                    "Add a goal, request or decision for this client"
                };
                let composer_input = cx.new(|cx| {
                    let mut st = TextareaState::new(window, cx)
                        .auto_grow(2, 8)
                        .placeholder(composer_placeholder);
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("New context".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });

                let new_client_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Client name");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("New client name".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st
                });

                let s1 = cx.subscribe(&search_input, |_: &mut WorkspaceState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                let me_sub = me_init.clone();
                let cb_add = on_add_init.clone();
                let s2 = cx.subscribe_in(
                    &composer_input,
                    window,
                    move |this: &mut WorkspaceState, inp, ev, window, cx| match ev {
                        InputEvent::Change => cx.notify(),
                        InputEvent::PressEnter {
                            secondary: true, ..
                        } => {
                            submit_composer(this, inp, &me_sub, &cb_add, window, cx);
                        }
                        _ => {}
                    },
                );
                let cb_create = on_create_init.clone();
                let s3 = cx.subscribe_in(
                    &new_client_input,
                    window,
                    move |this: &mut WorkspaceState, inp, ev, window, cx| match ev {
                        InputEvent::Change => cx.notify(),
                        InputEvent::PressEnter { .. } => {
                            submit_new_client(this, inp, &cb_create, window, cx);
                        }
                        _ => {}
                    },
                );

                WorkspaceState {
                    clients: init_clients,
                    active_id: first_id,
                    tab: pin_init
                        .as_ref()
                        .and_then(|p| p.tab)
                        .unwrap_or(ClientTab::Context),
                    selected_kpi: pin_init
                        .as_ref()
                        .and_then(|p| p.active_kpi.as_ref())
                        .map(|s| s.to_string()),
                    open_report: pin_init
                        .as_ref()
                        .and_then(|p| p.open_report.as_ref())
                        .map(|s| s.to_string()),
                    filter: ContextFilter::All,
                    open_menu: None,
                    creating_client: false,
                    attached: Vec::new(),
                    sync_status: BTreeMap::new(),
                    report_when: BTreeMap::new(),
                    settings: BTreeMap::new(),
                    next_seq: 1,
                    root_width: Cell::new(px(0.)),
                    search_input,
                    composer_input,
                    new_client_input,
                    _subs: vec![s1, s2, s3],
                }
            },
        );

        let (
            clients,
            active_client,
            tab,
            selected_kpi,
            open_report,
            filter,
            open_menu,
            creating_client,
            attached,
            sync_label,
            report_when,
            settings_snap,
            root_w,
            search_ent,
            composer_ent,
            new_client_ent,
        ) = {
            let s = state.read(cx);
            let active = s
                .clients
                .iter()
                .find(|c| c.id.as_ref() == s.active_id)
                .or_else(|| s.clients.first())
                .cloned()
                .expect("non-empty clients");
            let sync = s
                .sync_status
                .get(active.id.as_ref())
                .cloned()
                .unwrap_or_else(|| "3m ago".to_owned());
            (
                s.clients.clone(),
                active,
                s.tab,
                s.selected_kpi.clone(),
                s.open_report.clone(),
                s.filter,
                s.open_menu,
                s.creating_client,
                s.attached.clone(),
                sync,
                s.report_when.clone(),
                s.settings.clone(),
                s.root_width.get(),
                s.search_input.clone(),
                s.composer_input.clone(),
                s.new_client_input.clone(),
            )
        };

        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        let query = search_ent.read(cx).value().to_string();
        let composer_val = composer_ent.read(cx).value().to_string();
        let new_client_val = new_client_ent.read(cx).value().to_string();

        let report_names: Vec<String> = active_client
            .reports
            .iter()
            .map(|r| r.name.to_string())
            .collect();
        let visible_entries: Vec<ContextEntry> = active_client
            .context
            .iter()
            .filter(|e| {
                (filter == ContextFilter::All || e.filter_kind() == filter)
                    && entry_matches_query(e, &query)
            })
            .cloned()
            .collect();
        let stripe_connected = active_client
            .context
            .iter()
            .find_map(|e| match &e.kind {
                ContextEntryKind::Integration { app, connected } if app.as_ref() == "Stripe" => {
                    Some(*connected)
                }
                _ => None,
            })
            .unwrap_or(false);

        // Mention suggestion query when composer ends with `@<prefix>` without newline.
        let mention_candidates: Vec<(usize, String)> = {
            if let Some(at_idx) = composer_val.rfind('@') {
                let before_ok = at_idx == 0
                    || composer_val[..at_idx]
                        .chars()
                        .last()
                        .is_some_and(char::is_whitespace);
                let tail = &composer_val[at_idx + 1..];
                if before_ok && !tail.contains('\n') && !tail.contains("  ") {
                    let tail_low = tail.to_lowercase();
                    report_names
                        .iter()
                        .filter(|r| r.to_lowercase().contains(&tail_low))
                        .take(4)
                        .map(|r| (at_idx, r.clone()))
                        .collect()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        };

        // --- Header ----------------------------------------------------------
        let mut name_font = font(theme.font_family.clone());
        name_font.weight = FontWeight::SEMIBOLD;
        let client_name_el = tracked_font_text_el(
            active_client.name.clone(),
            name_font.clone(),
            px(15.),
            px(19.),
            px(15.0 * -0.01),
            look.ink,
            window,
        );

        let is_syncing = sync_label == "syncing";
        let sync_dot_color = if is_syncing {
            look.sync_busy
        } else {
            look.sync_ok
        };
        let sync_dot_halo = if is_syncing {
            look.sync_busy_halo
        } else {
            look.sync_ok_halo
        };
        let sync_text = if is_syncing {
            "Syncing…".to_owned()
        } else {
            format!("Synced {sync_label}")
        };

        let st_sync = state.clone();
        let active_id_sync = active_client.id.to_string();
        let sync_btn = div()
            .id(ElementId::from((self.id.clone(), "sync-btn")))
            .role(Role::Button)
            .aria_label("Sync now")
            .h(px(34.))
            .px(px(12.))
            .rounded(look.chip_radius)
            .bg(look.surface)
            .shadow(look.chip_shadow.clone())
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.text)
            .whitespace_nowrap()
            .cursor(CursorStyle::PointingHand)
            .hover({
                let h = look.subtle;
                move |s| s.bg(h)
            })
            .on_click(move |_, _, cx| {
                st_sync.update(cx, |s, cx| {
                    s.sync_status
                        .insert(active_id_sync.clone(), "just now".to_owned());
                    cx.notify();
                });
            })
            .child(
                div()
                    .flex_none()
                    .w(px(7.))
                    .h(px(7.))
                    .rounded_full()
                    .bg(sync_dot_color)
                    .shadow(vec![BoxShadow {
                        color: sync_dot_halo,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(3.),
                        inset: false,
                    }]),
            )
            .child(sync_text)
            .child(refresh_icon(15., look.muted))
            .test_support();

        let st_sw = state.clone();
        let client_menu_open = open_menu == Some(OpenMenu::Client);
        let mut switcher_wrap = div()
            .relative()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "switch-client")))
                    .role(Role::Button)
                    .aria_label("Switch client")
                    .h(px(34.))
                    .px(px(12.))
                    .rounded(look.chip_radius)
                    .bg(look.surface)
                    .shadow(look.chip_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .hover({
                        let h = look.subtle;
                        move |s| s.bg(h)
                    })
                    .on_click(move |_, _, cx| {
                        st_sw.update(cx, |s, cx| {
                            s.open_menu = if s.open_menu == Some(OpenMenu::Client) {
                                None
                            } else {
                                Some(OpenMenu::Client)
                            };
                            s.creating_client = false;
                            cx.notify();
                        });
                    })
                    .child("Switch client")
                    .child(chevrons_ud_icon(15., look.muted))
                    .test_support(),
            );

        if client_menu_open {
            let st_out = state.clone();
            let mut menu_box = div()
                .occlude()
                .absolute()
                .top(px(40.))
                .right_0()
                .min_w(px(230.))
                .max_w(px(320.))
                .p(px(5.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.popover_shadow.clone())
                .flex()
                .flex_col()
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.open_menu == Some(OpenMenu::Client) {
                            s.open_menu = None;
                            s.creating_client = false;
                            cx.notify();
                        }
                    });
                });

            for c in &clients {
                let is_sel = c.id == active_client.id;
                let cid = c.id.to_string();
                let st_pick = state.clone();
                let search_clr = search_ent.clone();
                menu_box = menu_box.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("pick-{}", c.id))))
                        .role(Role::ListBoxOption)
                        .aria_label(c.name.clone())
                        .w_full()
                        .h(px(36.))
                        .pl(px(8.))
                        .pr(px(10.))
                        .rounded(look.menu_item_radius)
                        .when(is_sel, |d| d.bg(look.hover))
                        .hover({
                            let h = look.hover;
                            move |s| s.bg(h)
                        })
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .on_click(move |_, window, cx| {
                            search_clr.update(cx, |i, cx| i.set_value("", window, cx));
                            st_pick.update(cx, |s, cx| {
                                s.active_id = cid.clone();
                                s.open_menu = None;
                                s.creating_client = false;
                                s.filter = ContextFilter::All;
                                s.selected_kpi = None;
                                s.open_report = None;
                                cx.notify();
                            });
                        })
                        .child(client_mark_el(c, 20., &look))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(look.ink)
                                .child(c.name.clone()),
                        )
                        .child(
                            div()
                                .w(px(15.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(is_sel, |d| d.child(check_icon(15., look.accent))),
                        )
                        .test_support(),
                );
            }

            menu_box = menu_box.child(div().h(px(1.)).my(px(5.)).mx(px(4.)).bg(look.line));

            if creating_client {
                let can_create = !new_client_val.trim().is_empty();
                let st_add_c = state.clone();
                let inp_c = new_client_ent.clone();
                let cb_c = on_create.clone();
                menu_box = menu_box.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .p(px(3.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(px(32.))
                                .px(px(10.))
                                .rounded((theme.radius - px(2.)).max(px(2.)))
                                .bg(look.subtle)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .text_size(px(13.))
                                .child(Input::new(&new_client_ent)),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "create-client-add")))
                                .role(Role::Button)
                                .aria_label("Add")
                                .h(px(32.))
                                .px(px(14.))
                                .rounded(look.primary_radius)
                                .bg(linear_gradient(
                                    180.,
                                    linear_color_stop(look.btn_top, 0.),
                                    linear_color_stop(look.btn_bottom, 1.),
                                ))
                                .border_1()
                                .border_color(look.btn_ring)
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.btn_text)
                                .when(!can_create, |d| d.opacity(0.35))
                                .when(can_create, |d| {
                                    d.cursor(CursorStyle::PointingHand).on_click(
                                        move |_, window, cx| {
                                            st_add_c.update(cx, |s, cx| {
                                                submit_new_client(s, &inp_c, &cb_c, window, cx);
                                            });
                                        },
                                    )
                                })
                                .child("Add")
                                .test_support(),
                        ),
                );
            } else {
                let st_new = state.clone();
                menu_box = menu_box.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "new-client-btn")))
                        .role(Role::Button)
                        .aria_label("New client")
                        .w_full()
                        .h(px(36.))
                        .pl(px(8.))
                        .pr(px(10.))
                        .rounded(look.menu_item_radius)
                        .hover({
                            let h = look.hover;
                            move |s| s.bg(h)
                        })
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .on_click(move |_, _, cx| {
                            st_new.update(cx, |s, cx| {
                                s.creating_client = true;
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .w(px(20.))
                                .h(px(20.))
                                .rounded((theme.radius_sm - px(1.)).max(px(2.)))
                                .bg(look.subtle)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(plus_icon(12., look.text)),
                        )
                        .child(div().text_color(look.ink).child("New client"))
                        .test_support(),
                );
            }

            switcher_wrap = switcher_wrap.child(deferred(menu_box).with_priority(2));
        }

        let head = div()
            .w_full()
            .pt(px(16.))
            .pr(px(10.))
            .pb(px(14.))
            .pl(px(12.))
            .flex()
            .when(narrow, |d| d.flex_wrap())
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .min_w_0()
                    .child(client_mark_el(&active_client, 36., &look))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w_0()
                            .child(div().overflow_hidden().child(client_name_el))
                            .when_some(active_client.meta.clone(), |d, meta| {
                                d.child(
                                    div()
                                        .text_size(px(12.5))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(meta),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_none()
                    .when(narrow, |d| d.w_full().justify_between())
                    .child(sync_btn)
                    .child(switcher_wrap),
            );

        // --- KPI Strip -------------------------------------------------------
        let kpis_el: Option<AnyElement> = if active_client.kpis.is_empty() {
            None
        } else {
            let mut val_font = font(theme.font_family.clone());
            val_font.weight = FontWeight::SEMIBOLD;
            val_font.features = tabular_figures();

            let build_kpi = |kpi: &ClientKpi, idx: usize, window: &mut Window| -> AnyElement {
                let is_pressed = tab == ClientTab::Financials
                    && selected_kpi.as_deref() == Some(kpi.label.as_ref());
                let lbl = kpi.label.to_string();
                let st_kpi = state.clone();
                let val_el = tracked_font_text_el(
                    kpi.value.clone(),
                    val_font.clone(),
                    px(20.),
                    px(22.),
                    px(20.0 * -0.02),
                    look.ink,
                    window,
                );
                div()
                    .id(ElementId::from((self.id.clone(), format!("kpi-{idx}"))))
                    .role(Role::Button)
                    .aria_label(kpi.label.clone())
                    .flex_1()
                    .min_w_0()
                    .py(px(14.))
                    .px(px(16.))
                    .rounded(look.kpi_radius)
                    .bg(look.surface)
                    .shadow(if is_pressed {
                        look.kpi_active_shadow.clone()
                    } else {
                        look.card_shadow.clone()
                    })
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .on_click(move |_, _, cx| {
                        st_kpi.update(cx, |s, cx| {
                            s.selected_kpi = Some(lbl.clone());
                            s.tab = ClientTab::Financials;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(look.text)
                            .child(kpi.label.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap(px(8.))
                            .child(val_el)
                            .child(sparkline(kpi.points.clone(), kpi.color, false)),
                    )
                    .test_support()
                    .into_any_element()
            };

            if narrow {
                let mut col = div().w_full().mb(px(6.)).flex().flex_col().gap(px(6.));
                for chunk in active_client.kpis.chunks(2).enumerate() {
                    let (ri, pair) = chunk;
                    let mut row = div().w_full().flex().gap(px(6.));
                    for (ci, kpi) in pair.iter().enumerate() {
                        row = row.child(build_kpi(kpi, ri * 2 + ci, window));
                    }
                    col = col.child(row);
                }
                Some(col.into_any_element())
            } else {
                let mut row = div().w_full().mb(px(6.)).flex().gap(px(6.));
                for (i, kpi) in active_client.kpis.iter().enumerate() {
                    row = row.child(build_kpi(kpi, i, window));
                }
                Some(row.into_any_element())
            }
        };

        // --- Card Toolbar ----------------------------------------------------
        let mut seg = div()
            .id(ElementId::from((self.id.clone(), "tablist")))
            .role(Role::TabList)
            .aria_label("Client sections")
            .p(px(3.))
            .rounded(look.chip_radius)
            .bg(look.track)
            .flex()
            .items_center()
            .when(narrow, |d| d.w_full());

        for t in ClientTab::ALL {
            let active = tab == t;
            let st_t = state.clone();
            seg = seg.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("tab-{}", t.label()),
                    )))
                    .role(Role::Tab)
                    .aria_label(t.label())
                    .when(narrow, |d| d.flex_1())
                    .when(!narrow, |d| d.w(px(84.)))
                    .h(px(28.))
                    .rounded(look.seg_thumb_radius)
                    .when(active, |d| {
                        d.bg(look.thumb).shadow(look.thumb_shadow.clone())
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { look.ink } else { look.muted })
                    .cursor(CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| {
                        st_t.update(cx, |s, cx| {
                            s.tab = t;
                            s.open_menu = None;
                            cx.notify();
                        });
                    })
                    .child(t.label())
                    .test_support(),
            );
        }

        let tools_el: Option<AnyElement> = if tab == ClientTab::Context {
            let search_clr = search_ent.clone();
            let search_box = div()
                .when(narrow, |d| d.flex_1())
                .when(!narrow, |d| d.w(px(220.)))
                .h(px(34.))
                .pl(px(11.))
                .pr(px(8.))
                .rounded(look.chip_radius)
                .bg(look.subtle)
                .border_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(search_icon(15., look.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(Input::new(&search_ent)),
                )
                .when(!query.is_empty(), |d| {
                    d.child(
                        div()
                            .id(ElementId::from((self.id.clone(), "clear-search")))
                            .role(Role::Button)
                            .aria_label("Clear search")
                            .w(px(20.))
                            .h(px(20.))
                            .rounded((theme.radius_sm - px(1.)).max(px(2.)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .hover({
                                let h = look.hover;
                                move |s| s.bg(h)
                            })
                            .on_click(move |_, window, cx| {
                                search_clr.update(cx, |i, cx| i.set_value("", window, cx));
                            })
                            .child(close_icon(12., look.muted))
                            .test_support(),
                    )
                });

            let filter_active = filter != ContextFilter::All;
            let filter_open = open_menu == Some(OpenMenu::Filter);
            let st_flt = state.clone();
            let mut filter_wrap = div()
                .relative()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "filter-btn")))
                        .role(Role::Button)
                        .aria_label(filter.label())
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(look.chip_radius)
                        .bg(look.surface)
                        .shadow(if filter_active {
                            look.chip_active_shadow.clone()
                        } else {
                            look.chip_shadow.clone()
                        })
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if filter_active { look.accent } else { look.ink })
                        .whitespace_nowrap()
                        .cursor(CursorStyle::PointingHand)
                        .hover({
                            let h = look.subtle;
                            move |s| s.bg(h)
                        })
                        .on_click(move |_, _, cx| {
                            st_flt.update(cx, |s, cx| {
                                s.open_menu = if s.open_menu == Some(OpenMenu::Filter) {
                                    None
                                } else {
                                    Some(OpenMenu::Filter)
                                };
                                cx.notify();
                            });
                        })
                        .child(filter_icon(
                            15.,
                            if filter_active { look.accent } else { look.ink },
                        ))
                        .child(filter.label())
                        .test_support(),
                );

            if filter_open {
                let st_out = state.clone();
                let mut fmenu = div()
                    .occlude()
                    .absolute()
                    .top(px(40.))
                    .right_0()
                    .min_w(px(230.))
                    .p(px(5.))
                    .rounded(look.menu_radius)
                    .bg(look.overlay)
                    .shadow(look.popover_shadow.clone())
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(move |_, _, cx| {
                        st_out.update(cx, |s, cx| {
                            if s.open_menu == Some(OpenMenu::Filter) {
                                s.open_menu = None;
                                cx.notify();
                            }
                        });
                    });

                for kind in ContextFilter::ALL {
                    let count = if kind == ContextFilter::All {
                        active_client.context.len()
                    } else {
                        active_client
                            .context
                            .iter()
                            .filter(|e| e.filter_kind() == kind)
                            .count()
                    };
                    let sel = filter == kind;
                    let st_k = state.clone();
                    fmenu = fmenu.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("flt-{}", kind.label()),
                            )))
                            .role(Role::ListBoxOption)
                            .aria_label(kind.label())
                            .w_full()
                            .h(px(36.))
                            .pl(px(8.))
                            .pr(px(10.))
                            .rounded(look.menu_item_radius)
                            .when(sel, |d| d.bg(look.hover))
                            .hover({
                                let h = look.hover;
                                move |s| s.bg(h)
                            })
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .on_click(move |_, _, cx| {
                                st_k.update(cx, |s, cx| {
                                    s.filter = kind;
                                    s.open_menu = None;
                                    cx.notify();
                                });
                            })
                            .child(div().flex_1().text_color(look.ink).child(kind.label()))
                            .child(
                                div()
                                    .text_color(look.muted)
                                    .child(format_grouped(count as u64)),
                            )
                            .child(
                                div()
                                    .w(px(15.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(sel, |d| d.child(check_icon(15., look.accent))),
                            )
                            .test_support(),
                    );
                }

                filter_wrap = filter_wrap.child(deferred(fmenu).with_priority(2));
            }

            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(narrow, |d| d.w_full())
                    .child(search_box)
                    .child(filter_wrap)
                    .into_any_element(),
            )
        } else {
            None
        };

        let toolbar = div()
            .w_full()
            .py(px(12.))
            .px(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .when(narrow, |d| d.flex_col().items_stretch())
            .when(!narrow, |d| d.items_center().justify_between())
            .gap(px(12.))
            .child(seg)
            .when_some(tools_el, |d, t| d.child(t));

        // --- Panel Content ---------------------------------------------------
        let panel_body: AnyElement = match tab {
            ClientTab::Context => {
                let samples = sample_attachments();
                let can_attach = attached.len() < samples.len();
                let can_submit = !composer_val.trim().is_empty() || !attached.is_empty();

                let st_att = state.clone();
                let st_sub = state.clone();
                let comp_sub = composer_ent.clone();
                let me_sub = me.clone();
                let cb_sub = on_add.clone();

                let mut composer_card = div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .rounded(look.menu_radius)
                    .bg(look.surface)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .min_h(px(62.))
                            .pt(px(12.))
                            .px(px(14.))
                            .pb(px(4.))
                            .text_size(px(13.))
                            .line_height(px(20.15))
                            .child(Textarea::new(&composer_ent)),
                    );

                if !mention_candidates.is_empty() {
                    let mut sug = div()
                        .occlude()
                        .absolute()
                        .left(px(10.))
                        .top(px(58.))
                        .min_w(px(220.))
                        .p(px(5.))
                        .rounded(look.note_radius)
                        .bg(look.overlay)
                        .shadow(look.popover_shadow.clone())
                        .flex()
                        .flex_col();
                    for (idx, (at_pos, rname)) in mention_candidates.into_iter().enumerate() {
                        let comp_ins = composer_ent.clone();
                        let cur_val = composer_val.clone();
                        let rn = rname.clone();
                        sug = sug.child(
                            div()
                                .id(ElementId::from((self.id.clone(), format!("m-sug-{idx}"))))
                                .role(Role::ListBoxOption)
                                .aria_label(rname.clone())
                                .w_full()
                                .h(px(36.))
                                .pl(px(8.))
                                .pr(px(10.))
                                .rounded(look.menu_item_radius)
                                .when(idx == 0, |d| d.bg(look.hover))
                                .hover({
                                    let h = look.hover;
                                    move |s| s.bg(h)
                                })
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .on_click(move |_, window, cx| {
                                    let next = format!("{}@{} ", &cur_val[..at_pos], rn);
                                    comp_ins.update(cx, |i, cx| i.set_value(next, window, cx));
                                })
                                .child(doc_icon(15., look.muted))
                                .child(div().text_color(look.ink).child(rname))
                                .test_support(),
                        );
                    }
                    composer_card = composer_card.child(deferred(sug).with_priority(2));
                }

                if !attached.is_empty() {
                    let mut chips = div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .pt(px(6.))
                        .px(px(14.))
                        .pb(px(2.));
                    for f in &attached {
                        let fname = f.name.clone();
                        let st_rm = state.clone();
                        chips = chips.child(
                            div()
                                .h(px(28.))
                                .pl(px(8.))
                                .pr(px(4.))
                                .rounded(look.file_chip_radius)
                                .bg(look.subtle)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .text_color(look.text)
                                .child(file_badge_icon(f.kind, &look))
                                .child(f.name.clone())
                                .child(
                                    div()
                                        .id(ElementId::from((
                                            self.id.clone(),
                                            format!("rm-att-{}", f.name),
                                        )))
                                        .role(Role::Button)
                                        .aria_label(SharedString::from(format!(
                                            "Remove {}",
                                            f.name
                                        )))
                                        .w(px(20.))
                                        .h(px(20.))
                                        .rounded((theme.radius_sm - px(1.)).max(px(2.)))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor(CursorStyle::PointingHand)
                                        .on_click(move |_, _, cx| {
                                            st_rm.update(cx, |s, cx| {
                                                s.attached.retain(|x| x.name != fname);
                                                cx.notify();
                                            });
                                        })
                                        .child(close_icon(12., look.muted))
                                        .test_support(),
                                ),
                        );
                    }
                    composer_card = composer_card.child(chips);
                }

                let mut bar = div()
                    .w_full()
                    .pt(px(8.))
                    .px(px(10.))
                    .pb(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "attach-btn")))
                            .role(Role::Button)
                            .aria_label("Attach a file")
                            .w(px(30.))
                            .h(px(30.))
                            .rounded(look.file_chip_radius)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!can_attach, |d| d.opacity(0.4))
                            .when(can_attach, |d| {
                                let h = look.hover;
                                d.cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(h))
                                    .on_click(move |_, _, cx| {
                                        st_att.update(cx, |s, cx| {
                                            if let Some(next) =
                                                sample_attachments().into_iter().find(|f| {
                                                    !s.attached.iter().any(|a| a.name == f.name)
                                                })
                                            {
                                                s.attached.push(next);
                                                cx.notify();
                                            }
                                        });
                                    })
                            })
                            .child(paperclip_icon(15., look.muted))
                            .test_support(),
                    )
                    .child(div().flex_1());

                if !narrow {
                    let kbd = |label: &'static str| {
                        div()
                            .min_w(px(20.))
                            .h(px(20.))
                            .px(px(5.))
                            .rounded(look.kbd_radius)
                            .bg(look.subtle)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(label)
                    };
                    bar = bar.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .child(kbd("⌘"))
                            .child(kbd("Enter")),
                    );
                }

                bar = bar.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "add-context")))
                        .role(Role::Button)
                        .aria_label("Add context")
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(look.primary_radius)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(look.btn_top, 0.),
                            linear_color_stop(look.btn_bottom, 1.),
                        ))
                        .border_1()
                        .border_color(look.btn_ring)
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.btn_text)
                        .whitespace_nowrap()
                        .when(!can_submit, |d| d.opacity(0.35))
                        .when(can_submit, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .on_click(move |_, window, cx| {
                                    st_sub.update(cx, |s, cx| {
                                        submit_composer(s, &comp_sub, &me_sub, &cb_sub, window, cx);
                                    });
                                })
                        })
                        .child("Add context")
                        .test_support(),
                );

                composer_card = composer_card.child(bar);

                let compose_row = div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .child(div().mt(px(6.)).child(avatar_el(&me, 28., &look)))
                    .child(composer_card);

                let feed_el: AnyElement = if visible_entries.is_empty() {
                    let st_reset = state.clone();
                    let s_clr = search_ent.clone();
                    div()
                        .mt(px(28.))
                        .p(px(22.))
                        .rounded(look.menu_radius)
                        .bg(look.subtle)
                        .flex()
                        .justify_center()
                        .text_color(look.muted)
                        .child(if active_client.context.is_empty() {
                            div()
                                .child("No context yet – add the first goal or file above.")
                                .into_any_element()
                        } else {
                            let mut msg = String::from("Nothing matches");
                            if !query.is_empty() {
                                msg.push_str(&format!(" “{query}”"));
                            }
                            if filter != ContextFilter::All {
                                msg.push_str(&format!(" in {}", filter.label().to_lowercase()));
                            }
                            msg.push_str(". ");
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(msg)
                                .child(
                                    div()
                                        .id(ElementId::from((self.id.clone(), "show-all")))
                                        .role(Role::Button)
                                        .aria_label("Show everything")
                                        .text_color(look.ink)
                                        .font_weight(FontWeight::MEDIUM)
                                        .underline()
                                        .cursor(CursorStyle::PointingHand)
                                        .on_click(move |_, window, cx| {
                                            s_clr.update(cx, |i, cx| i.set_value("", window, cx));
                                            st_reset.update(cx, |s, cx| {
                                                s.filter = ContextFilter::All;
                                                cx.notify();
                                            });
                                        })
                                        .child("Show everything")
                                        .test_support(),
                                )
                                .into_any_element()
                        })
                        .into_any_element()
                } else {
                    let total = visible_entries.len();
                    let mut tl = div().relative().mt(px(28.)).flex().flex_col();
                    if total > 1 {
                        tl = tl.child(
                            div()
                                .absolute()
                                .left(px(13.5))
                                .top(px(14.))
                                .bottom(px(14.))
                                .w(px(1.))
                                .bg(look.line),
                        );
                    }

                    for (idx, entry) in visible_entries.into_iter().enumerate() {
                        let is_last = idx + 1 == total;
                        let is_mine = entry.author_name() == Some(me.name.as_ref());

                        let node: AnyElement = match &entry.kind {
                            ContextEntryKind::Integration { .. } => div()
                                .flex_none()
                                .w(px(28.))
                                .h(px(28.))
                                .rounded_full()
                                .bg(look.surface)
                                .shadow(look.node_integration_shadow.clone())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(stripe_glyph(px(26.)))
                                .into_any_element(),
                            _ => {
                                let icon = match &entry.kind {
                                    ContextEntryKind::Note { .. } => {
                                        chat_node_icon(13., look.muted)
                                    }
                                    ContextEntryKind::Report { .. } => bars_icon(13., look.muted),
                                    ContextEntryKind::Files { .. } => layers_icon(13., look.muted),
                                    ContextEntryKind::Integration { .. } => unreachable!(),
                                };
                                div()
                                    .flex_none()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded_full()
                                    .bg(look.node_card)
                                    .shadow(look.node_shadow.clone())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon)
                                    .into_any_element()
                            }
                        };

                        let mut line = div()
                            .w_full()
                            .min_h(px(20.))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(8.))
                            .gap_y(px(2.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(look.text);

                        match &entry.kind {
                            ContextEntryKind::Integration { app, connected } => {
                                line = line.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(if *connected {
                                            "Connected "
                                        } else {
                                            "Disconnected "
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .children(render_highlighted_text(
                                                    app.as_ref(),
                                                    &query,
                                                    &look,
                                                )),
                                        ),
                                );
                            }
                            ContextEntryKind::Note { author, .. } => {
                                line = line.child(avatar_el(author, 20., &look)).child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .children(render_highlighted_text(
                                                    author.name.as_ref(),
                                                    &query,
                                                    &look,
                                                )),
                                        )
                                        .child(" added context"),
                                );
                            }
                            ContextEntryKind::Report { author, report } => {
                                let has_rep = report_names.iter().any(|r| r == report.as_ref());
                                let rname = report.to_string();
                                let st_rep = state.clone();
                                let rep_el: AnyElement = if has_rep {
                                    div()
                                        .id(ElementId::from((
                                            self.id.clone(),
                                            format!("rep-ref-{}", entry.id),
                                        )))
                                        .role(Role::Button)
                                        .aria_label(report.clone())
                                        .flex()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .underline()
                                        .cursor(CursorStyle::PointingHand)
                                        .on_click(move |_, _, cx| {
                                            st_rep.update(cx, |s, cx| {
                                                s.tab = ClientTab::Reports;
                                                s.open_report = Some(rname.clone());
                                                cx.notify();
                                            });
                                        })
                                        .children(render_highlighted_text(
                                            report.as_ref(),
                                            &query,
                                            &look,
                                        ))
                                        .test_support()
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .underline()
                                        .children(render_highlighted_text(
                                            report.as_ref(),
                                            &query,
                                            &look,
                                        ))
                                        .into_any_element()
                                };
                                line = line.child(avatar_el(author, 20., &look)).child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .children(render_highlighted_text(
                                                    author.name.as_ref(),
                                                    &query,
                                                    &look,
                                                )),
                                        )
                                        .child(" generated ")
                                        .child(rep_el),
                                );
                            }
                            ContextEntryKind::Files { author, files, .. } => {
                                let mut span = div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .children(render_highlighted_text(
                                                author.name.as_ref(),
                                                &query,
                                                &look,
                                            )),
                                    )
                                    .child(" added ");
                                let nfiles = files.len();
                                for (fi, f) in files.iter().enumerate() {
                                    if fi > 0 {
                                        span = span.child(if fi == nfiles - 1 {
                                            " and "
                                        } else {
                                            ", "
                                        });
                                    }
                                    span = span.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.))
                                            .ml(px(2.))
                                            .child(file_badge_icon(f.kind, &look))
                                            .child(
                                                div()
                                                    .flex()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .underline()
                                                    .children(render_highlighted_text(
                                                        f.name.as_ref(),
                                                        &query,
                                                        &look,
                                                    )),
                                            ),
                                    );
                                }
                                line = line.child(avatar_el(author, 20., &look)).child(span);
                            }
                        }

                        if let Some(when) = &entry.when {
                            line = line.child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_color(look.muted)
                                    .whitespace_nowrap()
                                    .child("·")
                                    .child(when.clone()),
                            );
                        }

                        if is_mine {
                            let eid = entry.id.clone();
                            let st_del = state.clone();
                            line = line.child(div().flex_1()).child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("del-{}", entry.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label("Remove entry")
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded((theme.radius_sm - px(1.)).max(px(2.)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover({
                                        let h = look.hover;
                                        move |s| s.bg(h)
                                    })
                                    .on_click(move |_, _, cx| {
                                        st_del.update(cx, |s, cx| {
                                            if let Some(c) = s
                                                .clients
                                                .iter_mut()
                                                .find(|c| c.id.as_ref() == s.active_id)
                                            {
                                                c.context.retain(|x| x.id != eid);
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .child(trash_icon(13., look.muted))
                                    .test_support(),
                            );
                        }

                        let note_text: Option<&str> = match &entry.kind {
                            ContextEntryKind::Note { text, .. } => Some(text.as_ref()),
                            ContextEntryKind::Files { text: Some(t), .. } => Some(t.as_ref()),
                            _ => None,
                        };

                        let note_box: Option<AnyElement> = note_text.map(|txt| {
                            let segs = split_mentions(txt, &report_names);
                            let mut flow = div()
                                .mt(px(10.))
                                .py(px(12.))
                                .px(px(14.))
                                .rounded(look.note_radius)
                                .bg(look.subtle)
                                .border_1()
                                .border_color(look.line)
                                .text_size(px(13.))
                                .line_height(px(20.8))
                                .text_color(look.text)
                                .flex()
                                .flex_wrap()
                                .items_center();

                            for (si, seg) in segs.into_iter().enumerate() {
                                match seg {
                                    NoteSegment::Text(s) => {
                                        // Split into whitespace-preserving chunks so lines wrap cleanly around mentions.
                                        let mut cur = s.as_str();
                                        while !cur.is_empty() {
                                            let take = if let Some(sp) = cur.find(' ') {
                                                sp + 1
                                            } else {
                                                cur.len()
                                            };
                                            let chunk = &cur[..take];
                                            cur = &cur[take..];
                                            flow = flow.children(render_highlighted_text(
                                                chunk, &query, &look,
                                            ));
                                        }
                                    }
                                    NoteSegment::Mention(mname) => {
                                        let st_m = state.clone();
                                        let mn = mname.clone();
                                        flow = flow.child(
                                            div()
                                                .id(ElementId::from((
                                                    self.id.clone(),
                                                    format!("mention-{}-{si}", entry.id),
                                                )))
                                                .role(Role::Button)
                                                .aria_label(SharedString::from(mname.clone()))
                                                .mx(px(1.))
                                                .pl(px(5.))
                                                .pr(px(6.))
                                                .h(px(20.))
                                                .rounded(look.mention_radius)
                                                .bg(look.accent_soft)
                                                .hover({
                                                    let h = look.accent_soft_hover;
                                                    move |s| s.bg(h)
                                                })
                                                .flex()
                                                .items_center()
                                                .gap(px(4.))
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .line_height(px(20.))
                                                .text_color(look.accent)
                                                .whitespace_nowrap()
                                                .cursor(CursorStyle::PointingHand)
                                                .on_click(move |_, _, cx| {
                                                    st_m.update(cx, |s, cx| {
                                                        s.tab = ClientTab::Reports;
                                                        s.open_report = Some(mn.clone());
                                                        cx.notify();
                                                    });
                                                })
                                                .child(doc_icon(12., look.accent))
                                                .child(mname)
                                                .test_support(),
                                        );
                                    }
                                }
                            }
                            flow.into_any_element()
                        });

                        tl = tl.child(
                            div()
                                .relative()
                                .w_full()
                                .when(!is_last, |d| d.pb(px(26.)))
                                .flex()
                                .items_start()
                                .gap(px(14.))
                                .child(node)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .pt(px(4.))
                                        .flex()
                                        .flex_col()
                                        .child(line)
                                        .when_some(note_box, |d, nb| d.child(nb)),
                                ),
                        );
                    }
                    tl.into_any_element()
                };

                div()
                    .flex()
                    .flex_col()
                    .child(compose_row)
                    .child(feed_el)
                    .into_any_element()
            }
            ClientTab::Reports => {
                if active_client.reports.is_empty() {
                    div()
                        .p(px(22.))
                        .rounded(look.menu_radius)
                        .bg(look.subtle)
                        .flex()
                        .justify_center()
                        .text_color(look.muted)
                        .child("No reports yet. Connect the books under Settings to generate the first one.")
                        .into_any_element()
                } else {
                    let mut list = div()
                        .w_full()
                        .rounded(look.menu_radius)
                        .border_1()
                        .border_color(look.line)
                        .overflow_hidden()
                        .flex()
                        .flex_col();

                    for (idx, rep) in active_client.reports.iter().enumerate() {
                        let is_open = open_report.as_deref() == Some(rep.name.as_ref());
                        let rkey = format!("{}:{}", active_client.id, rep.name);
                        let when_str = report_when
                            .get(&rkey)
                            .cloned()
                            .or_else(|| rep.when.as_ref().map(|w| w.to_string()));
                        let rname = rep.name.to_string();
                        let st_tog = state.clone();

                        let mut item = div()
                            .w_full()
                            .when(idx > 0, |d| d.border_t_1().border_color(look.line))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), format!("rep-{idx}"))))
                                    .role(Role::Button)
                                    .aria_label(rep.name.clone())
                                    .w_full()
                                    .min_h(px(66.))
                                    .py(px(12.))
                                    .px(px(16.))
                                    .hover({
                                        let h = look.hover;
                                        move |s| s.bg(h)
                                    })
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .on_click(move |_, _, cx| {
                                        st_tog.update(cx, |s, cx| {
                                            s.open_report = if s.open_report.as_deref()
                                                == Some(rname.as_str())
                                            {
                                                None
                                            } else {
                                                Some(rname.clone())
                                            };
                                            cx.notify();
                                        });
                                    })
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(32.))
                                            .h(px(32.))
                                            .rounded(px(9.))
                                            .bg(look.subtle)
                                            .border_1()
                                            .border_color(look.line)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(bars_icon(15., look.muted)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .child(rep.name.clone()),
                                            )
                                            .when_some(when_str, |d, w| {
                                                d.child(
                                                    div()
                                                        .text_size(px(12.5))
                                                        .text_color(look.muted)
                                                        .child(format!("Generated {w}")),
                                                )
                                            }),
                                    )
                                    .child(chevron_icon(15., look.muted, is_open))
                                    .test_support(),
                            );

                        if is_open {
                            let st_men = state.clone();
                            let comp_men = composer_ent.clone();
                            let rname_m = rep.name.to_string();
                            let st_reg = state.clone();
                            let rname_r = rep.name.to_string();
                            let rkey_r = rkey.clone();
                            let me_r = me.clone();

                            item = item.child(
                                div()
                                    .pl(if narrow { px(16.) } else { px(62.) })
                                    .pr(px(16.))
                                    .flex()
                                    .flex_col()
                                    .when_some(rep.summary.clone(), |d, sum| {
                                        d.child(
                                            div()
                                                .text_color(look.text)
                                                .line_height(px(20.8))
                                                .child(sum),
                                        )
                                    })
                                    .child(
                                        div()
                                            .pt(px(14.))
                                            .pb(px(18.))
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .id(ElementId::from((
                                                        self.id.clone(),
                                                        format!("rep-mention-{idx}"),
                                                    )))
                                                    .role(Role::Button)
                                                    .aria_label("Mention in context")
                                                    .h(px(34.))
                                                    .px(px(12.))
                                                    .rounded(look.chip_radius)
                                                    .bg(look.surface)
                                                    .shadow(look.chip_shadow.clone())
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.))
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .cursor(CursorStyle::PointingHand)
                                                    .hover({
                                                        let h = look.subtle;
                                                        move |s| s.bg(h)
                                                    })
                                                    .on_click(move |_, window, cx| {
                                                        comp_men.update(cx, |i, cx| {
                                                            let cur = i.value().to_string();
                                                            let sep = if cur.is_empty()
                                                                || cur.ends_with(' ')
                                                            {
                                                                ""
                                                            } else {
                                                                " "
                                                            };
                                                            i.set_value(
                                                                format!("{cur}{sep}@{rname_m} "),
                                                                window,
                                                                cx,
                                                            );
                                                        });
                                                        st_men.update(cx, |s, cx| {
                                                            s.tab = ClientTab::Context;
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(at_icon(15., look.muted))
                                                    .child("Mention in context")
                                                    .test_support(),
                                            )
                                            .child(
                                                div()
                                                    .id(ElementId::from((
                                                        self.id.clone(),
                                                        format!("rep-regen-{idx}"),
                                                    )))
                                                    .role(Role::Button)
                                                    .aria_label("Regenerate")
                                                    .h(px(34.))
                                                    .px(px(12.))
                                                    .rounded(look.chip_radius)
                                                    .bg(look.surface)
                                                    .shadow(look.chip_shadow.clone())
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.))
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .cursor(CursorStyle::PointingHand)
                                                    .hover({
                                                        let h = look.subtle;
                                                        move |s| s.bg(h)
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        st_reg.update(cx, |s, cx| {
                                                            s.report_when.insert(
                                                                rkey_r.clone(),
                                                                "just now".to_owned(),
                                                            );
                                                            s.next_seq += 1;
                                                            let entry = ContextEntry::report(
                                                                format!("rep-{}", s.next_seq),
                                                                me_r.clone(),
                                                                "just now",
                                                                rname_r.clone(),
                                                            );
                                                            if let Some(c) =
                                                                s.clients.iter_mut().find(|c| {
                                                                    c.id.as_ref() == s.active_id
                                                                })
                                                            {
                                                                c.context.insert(0, entry);
                                                            }
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(refresh_icon(15., look.muted))
                                                    .child("Regenerate")
                                                    .test_support(),
                                            ),
                                    ),
                            );
                        }

                        list = list.child(item);
                    }
                    list.into_any_element()
                }
            }
            ClientTab::Financials => {
                if active_client.kpis.is_empty() {
                    div()
                        .p(px(22.))
                        .rounded(look.menu_radius)
                        .bg(look.subtle)
                        .flex()
                        .justify_center()
                        .text_color(look.muted)
                        .child("No figures yet. Connect the books under Settings to see them here.")
                        .into_any_element()
                } else {
                    let mut list = div()
                        .w_full()
                        .rounded(look.menu_radius)
                        .border_1()
                        .border_color(look.line)
                        .overflow_hidden()
                        .flex()
                        .flex_col();

                    for (idx, kpi) in active_client.kpis.iter().enumerate() {
                        let is_act = selected_kpi.as_deref() == Some(kpi.label.as_ref());
                        let lbl = kpi.label.to_string();
                        let st_f = state.clone();
                        list = list.child(
                            div()
                                .id(ElementId::from((self.id.clone(), format!("fin-{idx}"))))
                                .role(Role::Button)
                                .aria_label(kpi.label.clone())
                                .w_full()
                                .min_h(px(66.))
                                .py(px(12.))
                                .px(px(16.))
                                .when(idx > 0, |d| d.border_t_1().border_color(look.line))
                                .when(is_act, |d| d.bg(look.accent_fin_active))
                                .hover({
                                    let h = look.hover;
                                    move |s| s.bg(h)
                                })
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .on_click(move |_, _, cx| {
                                    st_f.update(cx, |s, cx| {
                                        s.selected_kpi =
                                            if s.selected_kpi.as_deref() == Some(lbl.as_str()) {
                                                None
                                            } else {
                                                Some(lbl.clone())
                                            };
                                        cx.notify();
                                    });
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(8.))
                                        .h(px(8.))
                                        .rounded_full()
                                        .bg(kpi.color),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(kpi.label.clone()),
                                        )
                                        .when_some(kpi.previous.clone(), |d, prev| {
                                            d.child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(look.muted)
                                                    .child(format!("Previous month {prev}")),
                                            )
                                        }),
                                )
                                .when(!narrow, |d| {
                                    d.child(sparkline(kpi.points.clone(), kpi.color, true))
                                })
                                .child(
                                    div()
                                        .min_w(px(84.))
                                        .flex()
                                        .flex_col()
                                        .items_end()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .text_size(px(14.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(look.ink)
                                                .child(kpi.value.clone()),
                                        )
                                        .when(
                                            kpi.value.as_ref() != "–" && kpi.delta.is_finite(),
                                            |d| {
                                                d.child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(if kpi.delta >= 0.0 {
                                                            look.good
                                                        } else {
                                                            look.bad
                                                        })
                                                        .child(format_delta(kpi.delta)),
                                                )
                                            },
                                        ),
                                )
                                .test_support(),
                        );
                    }
                    list.into_any_element()
                }
            }
            ClientTab::Settings => {
                let st_stripe = state.clone();
                let mut list = div()
                    .w_full()
                    .rounded(look.menu_radius)
                    .border_1()
                    .border_color(look.line)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .min_h(px(66.))
                            .py(px(12.))
                            .px(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(stripe_glyph(px(32.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child("Stripe"),
                                    )
                                    .child(div().text_size(px(12.5)).text_color(look.muted).child(
                                        if stripe_connected {
                                            "Revenue and payouts sync every hour"
                                        } else {
                                            "Not connected"
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "stripe-toggle")))
                                    .role(Role::Button)
                                    .aria_label(if stripe_connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    })
                                    .h(px(34.))
                                    .px(px(12.))
                                    .rounded(look.chip_radius)
                                    .bg(look.surface)
                                    .shadow(look.chip_shadow.clone())
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .cursor(CursorStyle::PointingHand)
                                    .hover({
                                        let h = look.subtle;
                                        move |s| s.bg(h)
                                    })
                                    .on_click(move |_, _, cx| {
                                        st_stripe.update(cx, |s, cx| {
                                            s.next_seq += 1;
                                            let entry = ContextEntry::integration(
                                                format!("int-{}", s.next_seq),
                                                "just now",
                                                "Stripe",
                                                !stripe_connected,
                                            );
                                            if let Some(c) = s
                                                .clients
                                                .iter_mut()
                                                .find(|c| c.id.as_ref() == s.active_id)
                                            {
                                                c.context.insert(0, entry);
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .child(if stripe_connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    })
                                    .test_support(),
                            ),
                    );

                let toggles: [(&'static str, &'static str, &'static str, bool); 3] = [
                    (
                        "ai",
                        "Use context in AI answers",
                        "Notes and files are read before every answer",
                        true,
                    ),
                    (
                        "digest",
                        "Daily digest",
                        "A short email when new context or files arrive",
                        false,
                    ),
                    (
                        "share",
                        "Share reports with the client",
                        "Generated reports show up in their portal",
                        false,
                    ),
                ];

                for (key, title, desc, def) in toggles {
                    let on = settings_snap
                        .get(&(active_client.id.to_string(), key))
                        .copied()
                        .unwrap_or(def);
                    let st_tg = state.clone();
                    let cid_tg = active_client.id.to_string();
                    list = list.child(
                        div()
                            .w_full()
                            .min_h(px(66.))
                            .py(px(12.))
                            .px(px(16.))
                            .border_t_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(look.muted)
                                            .child(desc),
                                    ),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), format!("set-{key}"))))
                                    .role(Role::Switch)
                                    .aria_label(title)
                                    .flex_none()
                                    .relative()
                                    .w(px(36.))
                                    .h(px(22.))
                                    .rounded_full()
                                    .bg(if on { look.accent } else { look.toggle_off })
                                    .cursor(CursorStyle::PointingHand)
                                    .on_click(move |_, _, cx| {
                                        st_tg.update(cx, |s, cx| {
                                            s.settings.insert((cid_tg.clone(), key), !on);
                                            cx.notify();
                                        });
                                    })
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(2.))
                                            .left(if on { px(16.) } else { px(2.) })
                                            .w(px(18.))
                                            .h(px(18.))
                                            .rounded_full()
                                            .bg(look.toggle_knob),
                                    )
                                    .test_support(),
                            ),
                    );
                }

                list.into_any_element()
            }
        };

        let panel = div()
            .id(ElementId::from((self.id.clone(), "tabpanel")))
            .role(Role::TabPanel)
            .w_full()
            .when(narrow, |d| d.pt(px(18.)).px(px(16.)).pb(px(20.)))
            .when(!narrow, |d| d.pt(px(22.)).px(px(24.)).pb(px(26.)))
            .child(panel_body);

        let card = div()
            .w_full()
            .rounded(look.card_radius)
            .bg(look.surface)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(toolbar)
            .child(panel);

        let st_w = state.clone();
        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .pb(px(6.))
            .px(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .text_color(look.ink)
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(head)
            .when_some(kpis_el, |d, k| d.child(k))
            .child(card)
    }
}

fn submit_composer(
    this: &mut WorkspaceState,
    inp: &Entity<TextareaState>,
    me: &ContextPerson,
    on_add: &Option<AddContextHandler>,
    window: &mut Window,
    cx: &mut Context<WorkspaceState>,
) {
    let text = inp.read(cx).value().trim().to_owned();
    let files = std::mem::take(&mut this.attached);
    if text.is_empty() && files.is_empty() {
        return;
    }
    this.next_seq += 1;
    let id = format!("new-{}", this.next_seq);
    let entry = if !files.is_empty() {
        ContextEntry::files(
            id,
            me.clone(),
            "just now",
            files.clone(),
            if text.is_empty() {
                None
            } else {
                Some(text.clone().into())
            },
        )
    } else {
        ContextEntry::note(id, me.clone(), "just now", text.clone())
    };
    let cid = this.active_id.clone();
    if let Some(c) = this.clients.iter_mut().find(|c| c.id.as_ref() == cid) {
        c.context.insert(0, entry);
    }
    this.filter = ContextFilter::All;
    inp.update(cx, |i, cx| i.set_value("", window, cx));
    this.search_input
        .update(cx, |i, cx| i.set_value("", window, cx));
    if let Some(cb) = on_add {
        cb(&cid, &text, &files, window, cx);
    }
    cx.notify();
}

fn submit_new_client(
    this: &mut WorkspaceState,
    inp: &Entity<InputState>,
    on_create: &Option<CreateClientHandler>,
    window: &mut Window,
    cx: &mut Context<WorkspaceState>,
) {
    let name = inp.read(cx).value().trim().to_owned();
    if name.is_empty() {
        return;
    }
    this.next_seq += 1;
    let id = format!("client-{}", this.next_seq);
    let bg = hex(NEW_CLIENT_COLORS[this.clients.len() % NEW_CLIENT_COLORS.len()]);
    let kpis = this
        .clients
        .iter()
        .find(|c| c.id.as_ref() == this.active_id)
        .or_else(|| this.clients.first())
        .map(|g| {
            g.kpis
                .iter()
                .map(|k| {
                    ClientKpi::new(k.label.clone(), "–", vec![1.0; k.points.len()], k.color)
                        .previous("–")
                        .delta(0.0)
                })
                .collect()
        })
        .unwrap_or_default();
    this.clients.push(ContextClient {
        id: id.clone().into(),
        name: name.clone().into(),
        meta: Some("New client · connect their books under Settings".into()),
        mark: ClientMark::new(first_letter(&name), bg, hex(0xffffff)),
        kpis,
        reports: Vec::new(),
        context: Vec::new(),
    });
    this.active_id = id;
    this.open_menu = None;
    this.creating_client = false;
    this.filter = ContextFilter::All;
    this.selected_kpi = None;
    this.open_report = None;
    this.tab = ClientTab::Context;
    inp.update(cx, |i, cx| i.set_value("", window, cx));
    this.search_input
        .update(cx, |i, cx| i.set_value("", window, cx));
    if let Some(cb) = on_create {
        cb(&name, window, cx);
    }
    cx.notify();
}
