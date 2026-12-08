//! Shared right-hand WorkArea panel, multi-tab strip, `New tab` launcher,
//! artifact viewers (document, spreadsheet with formula engine, code, image
//! wireframe, folder browser), and [`ArtifactChips`].

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::theme::RiffTheme;

use super::style::{HEAD_HEIGHT, ShellLook, drop_shadow, ring_shadow};

/// Tool row shown in a WorkArea `New tab`.
#[derive(Clone, Debug)]
pub struct WorkspaceTool {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: SharedString,
    pub shortcut: Option<SharedString>,
}

/// Suggested source row shown in a WorkArea `New tab`.
#[derive(Clone, Debug)]
pub struct WorkspaceSource {
    pub id: SharedString,
    pub title: SharedString,
    pub source: SharedString,
    pub mark: Option<SharedString>,
    pub artifact: Option<SharedString>,
}

/// Document artifact rendered inside a WorkArea tab.
#[derive(Clone, Debug, Default)]
pub struct DocArtifact {
    pub title: SharedString,
    pub paragraphs: Vec<SharedString>,
    pub bullets: Vec<SharedString>,
}

/// Formatting options for one spreadsheet cell (`"row:col"`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CellFormat {
    #[default]
    General,
    Number,
    Percent,
    Currency,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CellStyle {
    pub bold: bool,
    pub format: CellFormat,
}

/// Spreadsheet artifact (`table` + optional `styles`).
#[derive(Clone, Debug, Default)]
pub struct TableArtifact {
    pub rows: Vec<Vec<SharedString>>,
    pub styles: BTreeMap<(usize, usize), CellStyle>,
}

/// Wireframe block inside an image artifact (`120 × 80` coordinate space).
#[derive(Clone, Copy, Debug)]
pub struct ImageBlock {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub tone: BlockTone,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BlockTone {
    #[default]
    Soft,
    Mid,
    Ink,
}

/// One entry in a folder artifact.
#[derive(Clone, Debug)]
pub struct FolderEntry {
    pub name: SharedString,
    pub size: Option<SharedString>,
    pub modified: Option<SharedString>,
    pub is_folder: bool,
}

/// Content shown when an artifact is opened in a WorkArea tab.
#[derive(Clone, Debug)]
pub enum ArtifactKind {
    Doc(DocArtifact),
    Table(TableArtifact),
    Code {
        language: Option<SharedString>,
        code: SharedString,
    },
    Image(Vec<ImageBlock>),
    Files(Vec<FolderEntry>),
}

/// An artifact registered by file name inside a [`WorkAreaOptions`].
#[derive(Clone, Debug)]
pub struct ShellArtifact {
    pub updated: Option<SharedString>,
    pub kind: ArtifactKind,
}

pub type TabContentRenderer = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenArtifactCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type TabIdCallback = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type ActionCallback = Rc<dyn Fn(&mut Window, &mut App)>;
type OpenSourceCallback = Rc<dyn Fn(WorkspaceSource, &mut Window, &mut App)>;

/// A tab displayed in the WorkArea tab strip.
pub struct WorkAreaTab {
    pub id: SharedString,
    pub title: SharedString,
    pub icon: Option<SharedString>,
    pub count: Option<usize>,
    pub artifact: Option<SharedString>,
    pub from: Option<SharedString>,
    pub content: Option<TabContentRenderer>,
}

impl Clone for WorkAreaTab {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            title: self.title.clone(),
            icon: self.icon.clone(),
            count: self.count,
            artifact: self.artifact.clone(),
            from: self.from.clone(),
            content: self.content.clone(),
        }
    }
}

impl WorkAreaTab {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            count: None,
            artifact: None,
            from: None,
            content: None,
        }
    }

    pub fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn artifact(mut self, name: impl Into<SharedString>) -> Self {
        self.artifact = Some(name.into());
        self
    }

    pub fn from_source(mut self, from: impl Into<SharedString>) -> Self {
        self.from = Some(from.into());
        self
    }

    pub fn content<F>(mut self, f: F) -> Self
    where
        F: Fn(&mut Window, &mut App) -> AnyElement + 'static,
    {
        self.content = Some(Rc::new(f));
        self
    }
}

/// Configuration for the `New tab` launcher inside the WorkArea.
#[derive(Clone, Debug)]
pub struct NewTabConfig {
    pub tools: Vec<WorkspaceTool>,
    pub sources: Vec<WorkspaceSource>,
}

impl Default for NewTabConfig {
    fn default() -> Self {
        Self {
            tools: default_tools(),
            sources: default_sources(),
        }
    }
}

/// Options configuring the right-hand WorkArea of [`super::AppShell`].
#[derive(Clone, Default)]
pub struct WorkAreaOptions {
    pub tabs: Vec<WorkAreaTab>,
    pub artifacts: BTreeMap<SharedString, ShellArtifact>,
    pub new_tab: Option<NewTabConfig>,
    pub allow_new_tab: bool,
    pub active_tab: Option<SharedString>,
}

impl WorkAreaOptions {
    pub fn demo() -> Self {
        Self {
            tabs: Vec::new(),
            artifacts: demo_artifacts(),
            new_tab: Some(NewTabConfig {
                tools: default_tools(),
                sources: demo_sources(),
            }),
            allow_new_tab: true,
            active_tab: None,
        }
    }

    pub fn with_tabs(tabs: Vec<WorkAreaTab>) -> Self {
        Self {
            tabs,
            artifacts: BTreeMap::new(),
            new_tab: Some(NewTabConfig::default()),
            allow_new_tab: true,
            active_tab: None,
        }
    }

    pub fn artifacts(mut self, artifacts: BTreeMap<SharedString, ShellArtifact>) -> Self {
        self.artifacts = artifacts;
        self
    }

    pub fn sources(mut self, sources: Vec<WorkspaceSource>) -> Self {
        self.new_tab = Some(NewTabConfig {
            tools: default_tools(),
            sources,
        });
        self.allow_new_tab = true;
        self
    }

    pub fn no_new_tab(mut self) -> Self {
        self.new_tab = None;
        self.allow_new_tab = false;
        self
    }

    pub fn active_tab(mut self, id: impl Into<SharedString>) -> Self {
        self.active_tab = Some(id.into());
        self
    }
}

/// Default `Tools` entries matching upstream `AppShell`.
pub fn default_tools() -> Vec<WorkspaceTool> {
    vec![
        WorkspaceTool {
            id: "terminal".into(),
            label: "Terminal".into(),
            icon: "icons/terminal.svg".into(),
            shortcut: Some("⌃`".into()),
        },
        WorkspaceTool {
            id: "browser".into(),
            label: "Browser".into(),
            icon: "icons/globe.svg".into(),
            shortcut: Some("⌘⇧B".into()),
        },
        WorkspaceTool {
            id: "notes".into(),
            label: "Notes".into(),
            icon: "icons/sticky-note.svg".into(),
            shortcut: Some("⌘⇧N".into()),
        },
    ]
}

/// Default `Suggested` entries when no custom sources are provided.
pub fn default_sources() -> Vec<WorkspaceSource> {
    vec![
        WorkspaceSource {
            id: "geo".into(),
            title: "GEO: Generative Engine Optimization".into(),
            source: "arxiv.org".into(),
            mark: Some("A".into()),
            artifact: None,
        },
        WorkspaceSource {
            id: "tokens".into(),
            title: "Design tokens – naming guide".into(),
            source: "notion.so".into(),
            mark: Some("N".into()),
            artifact: None,
        },
        WorkspaceSource {
            id: "q3".into(),
            title: "Q3 launch checklist".into(),
            source: "linear.app".into(),
            mark: Some("L".into()),
            artifact: None,
        },
    ]
}

/// Demo `Suggested` entries matching `AppShellInsetDemo` / `AppShellFlatDemo`.
pub fn demo_sources() -> Vec<WorkspaceSource> {
    vec![
        WorkspaceSource {
            id: "geo".into(),
            title: "GEO: Generative Engine Optimization".into(),
            source: "arxiv.org".into(),
            mark: Some("A".into()),
            artifact: None,
        },
        WorkspaceSource {
            id: "tokens".into(),
            title: "Design tokens – naming guide".into(),
            source: "notion.so".into(),
            mark: Some("N".into()),
            artifact: Some("design-tokens-naming.md".into()),
        },
        WorkspaceSource {
            id: "q3".into(),
            title: "Q3 launch checklist".into(),
            source: "linear.app".into(),
            mark: Some("L".into()),
            artifact: Some("q3-launch-checklist.md".into()),
        },
        WorkspaceSource {
            id: "budget".into(),
            title: "Q3 launch budget".into(),
            source: "sheets.google.com".into(),
            mark: Some("S".into()),
            artifact: Some("q3-launch-budget.csv".into()),
        },
    ]
}

/// Demo artifacts matching `AppShellInsetDemo` / `AppShellFlatDemo`.
pub fn demo_artifacts() -> BTreeMap<SharedString, ShellArtifact> {
    let mut map = BTreeMap::new();
    map.insert(
        "q3-launch-checklist.md".into(),
        ShellArtifact {
            updated: Some("Updated 2h ago".into()),
            kind: ArtifactKind::Doc(DocArtifact {
                title: "Q3 launch checklist".into(),
                paragraphs: vec![
                    "Everything that has to be true before the launch on Sep 30. Tick it off as it lands."
                        .into(),
                ],
                bullets: vec![
                    "[x] Pricing page copy final".into(),
                    "[x] Changelog drafted".into(),
                    "[ ] Onboarding emails scheduled".into(),
                    "[ ] Support macros updated".into(),
                    "[ ] Launch post reviewed".into(),
                ],
            }),
        },
    );
    let mut styles = BTreeMap::new();
    styles.insert(
        (5, 0),
        CellStyle {
            bold: true,
            format: CellFormat::General,
        },
    );
    for row in 1..=4 {
        styles.insert(
            (row, 3),
            CellStyle {
                bold: false,
                format: CellFormat::Currency,
            },
        );
    }
    styles.insert(
        (5, 3),
        CellStyle {
            bold: true,
            format: CellFormat::Currency,
        },
    );
    map.insert(
        "q3-launch-budget.csv".into(),
        ShellArtifact {
            updated: Some("Updated yesterday".into()),
            kind: ArtifactKind::Table(TableArtifact {
                rows: vec![
                    vec![
                        "Channel".into(),
                        "Weekly".into(),
                        "Weeks".into(),
                        "Total".into(),
                    ],
                    vec!["Search".into(), "1,200".into(), "6".into(), "=B2*C2".into()],
                    vec!["Social".into(), "800".into(), "6".into(), "=B3*C3".into()],
                    vec![
                        "Newsletter".into(),
                        "300".into(),
                        "4".into(),
                        "=B4*C4".into(),
                    ],
                    vec!["Events".into(), "2,500".into(), "1".into(), "=B5*C5".into()],
                    vec![
                        "Total".into(),
                        "=SUM(B2:B5)".into(),
                        "".into(),
                        "=SUM(D2:D5)".into(),
                    ],
                ],
                styles,
            }),
        },
    );
    map.insert(
        "design-tokens-naming.md".into(),
        ShellArtifact {
            updated: Some("Updated Mon".into()),
            kind: ArtifactKind::Doc(DocArtifact {
                title: "Design tokens – naming guide".into(),
                paragraphs: vec![
                    "Tokens are named for what they do, not for how they look: color-text-muted, not gray-500. A name reads from the general to the specific."
                        .into(),
                ],
                bullets: vec![
                    "Category first: color, space, radius, shadow".into(),
                    "Then the role: text, surface, line".into(),
                    "State last: hover, pressed, disabled".into(),
                ],
            }),
        },
    );
    map
}

/// Evaluates spreadsheet cell text (supporting `=SUM`, `=AVERAGE`, `=MIN`,
/// `=MAX`, `=COUNT`, `=ROUND`, and basic arithmetic over `A1` cell refs).
pub fn evaluate_sheet_cell(table: &TableArtifact, row: usize, col: usize) -> String {
    let raw = table
        .rows
        .get(row)
        .and_then(|r| r.get(col))
        .map(SharedString::as_ref)
        .unwrap_or("");
    let style = table.styles.get(&(row, col)).copied().unwrap_or_default();
    if let Some(expr) = raw.strip_prefix('=') {
        if let Some(val) = eval_formula(table, expr.trim(), 0) {
            return format_number(val, style.format);
        }
    } else if style.format != CellFormat::General
        && let Some(val) = parse_num(raw)
    {
        return format_number(val, style.format);
    }
    raw.to_owned()
}

fn parse_num(s: &str) -> Option<f64> {
    let cleaned = s.trim().replace([',', '$', ' '], "");
    if let Some(pct) = cleaned.strip_suffix('%') {
        return pct.parse::<f64>().ok().map(|v| v / 100.);
    }
    cleaned.parse::<f64>().ok()
}

fn parse_cell_ref(tok: &str) -> Option<(usize, usize)> {
    let bytes = tok.as_bytes();
    let mut i = 0;
    let mut col: usize = 0;
    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        col = col * 26 + (bytes[i].to_ascii_uppercase() - b'A') as usize + 1;
        i += 1;
    }
    if col == 0 || i == bytes.len() {
        return None;
    }
    let row = tok[i..].parse::<usize>().ok()?;
    if row == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

fn cell_numeric_value(table: &TableArtifact, row: usize, col: usize, depth: usize) -> f64 {
    if depth > 8 {
        return 0.;
    }
    let raw = table
        .rows
        .get(row)
        .and_then(|r| r.get(col))
        .map(SharedString::as_ref)
        .unwrap_or("");
    if let Some(expr) = raw.strip_prefix('=') {
        eval_formula(table, expr.trim(), depth + 1).unwrap_or(0.)
    } else {
        parse_num(raw).unwrap_or(0.)
    }
}

fn eval_range(table: &TableArtifact, range: &str, depth: usize) -> Vec<f64> {
    if let Some((a, b)) = range.split_once(':')
        && let (Some((r1, c1)), Some((r2, c2))) =
            (parse_cell_ref(a.trim()), parse_cell_ref(b.trim()))
    {
        let mut out = Vec::new();
        for r in r1.min(r2)..=r1.max(r2) {
            for c in c1.min(c2)..=c1.max(c2) {
                out.push(cell_numeric_value(table, r, c, depth + 1));
            }
        }
        return out;
    }
    range
        .split(',')
        .filter_map(|p| eval_formula(table, p.trim(), depth + 1))
        .collect()
}

fn eval_formula(table: &TableArtifact, expr: &str, depth: usize) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    let upper = expr.to_ascii_uppercase();
    for (fname, kind) in [
        ("SUM(", 0),
        ("AVERAGE(", 1),
        ("MIN(", 2),
        ("MAX(", 3),
        ("COUNT(", 4),
    ] {
        if upper.starts_with(fname) && expr.ends_with(')') {
            let inner = &expr[fname.len()..expr.len() - 1];
            let vals = eval_range(table, inner, depth + 1);
            return match kind {
                0 => Some(vals.iter().sum()),
                1 => {
                    if vals.is_empty() {
                        Some(0.)
                    } else {
                        Some(vals.iter().sum::<f64>() / vals.len() as f64)
                    }
                }
                2 => vals.into_iter().reduce(f64::min),
                3 => vals.into_iter().reduce(f64::max),
                4 => Some(vals.len() as f64),
                _ => None,
            };
        }
    }
    for op in ['+', '-'] {
        if let Some(pos) = expr.rfind(op)
            && pos > 0
        {
            let lhs = eval_formula(table, expr[..pos].trim(), depth + 1)?;
            let rhs = eval_formula(table, expr[pos + 1..].trim(), depth + 1)?;
            return Some(if op == '+' { lhs + rhs } else { lhs - rhs });
        }
    }
    for op in ['*', '/'] {
        if let Some(pos) = expr.rfind(op)
            && pos > 0
        {
            let lhs = eval_formula(table, expr[..pos].trim(), depth + 1)?;
            let rhs = eval_formula(table, expr[pos + 1..].trim(), depth + 1)?;
            return Some(if op == '*' {
                lhs * rhs
            } else if rhs.abs() > 1e-12 {
                lhs / rhs
            } else {
                0.
            });
        }
    }
    if let Some((r, c)) = parse_cell_ref(expr) {
        return Some(cell_numeric_value(table, r, c, depth + 1));
    }
    parse_num(expr)
}

fn format_commas(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let res: String = out.chars().rev().collect();
    if neg { format!("-{res}") } else { res }
}

fn format_number(val: f64, fmt: CellFormat) -> String {
    match fmt {
        CellFormat::Currency => format!("${}", format_commas(val.round() as i64)),
        CellFormat::Percent => format!("{}%", (val * 100.).round() as i64),
        CellFormat::Number | CellFormat::General => {
            if (val - val.round()).abs() < 1e-6 {
                format_commas(val.round() as i64)
            } else {
                format!("{val:.2}")
            }
        }
    }
}

/// File type glyph path for a file name.
pub fn artifact_icon_path(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".csv") || lower.ends_with(".xlsx") || lower.ends_with(".tsv") {
        "icons/table.svg"
    } else if lower.ends_with(".rs")
        || lower.ends_with(".ts")
        || lower.ends_with(".tsx")
        || lower.ends_with(".js")
        || lower.ends_with(".json")
        || lower.ends_with(".py")
    {
        "icons/code.svg"
    } else if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".svg")
        || lower.ends_with(".webp")
    {
        "icons/image.svg"
    } else if !lower.contains('.') {
        "icons/folder.svg"
    } else {
        "icons/file-text.svg"
    }
}

/// Soft gray file chips rendered inline on a page (`ArtifactChips`), opening
/// an artifact in the WorkArea on click.
#[derive(IntoElement)]
pub struct ArtifactChips {
    id: ElementId,
    names: Vec<SharedString>,
    on_open: Option<OpenArtifactCallback>,
}

impl ArtifactChips {
    pub fn new(id: impl Into<ElementId>, names: Vec<SharedString>) -> Self {
        Self {
            id: id.into(),
            names,
            on_open: None,
        }
    }

    pub fn on_open(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ArtifactChips {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let on_open = self.on_open;
        div().id(self.id).flex().flex_wrap().gap(px(6.)).children(
            self.names.into_iter().enumerate().map(|(idx, name)| {
                let icon = artifact_icon_path(&name);
                let cb = on_open.clone();
                let n = name.clone();
                div()
                    .id(("chip", idx))
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(7.))
                    .bg(look.chip)
                    .hover(|s| s.bg(look.chip_hover))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(look.ink)
                    .child(svg().path(icon).size(px(13.)).text_color(look.muted))
                    .child(name)
                    .when_some(cb, |el, cb| {
                        el.on_click(move |_, window, cx| cb(&n, window, cx))
                    })
            }),
        )
    }
}

/// Live tab entry tracked in `AppShellState`.
#[derive(Clone)]
pub(crate) struct OpenTab {
    pub id: SharedString,
    pub title: SharedString,
    pub icon: Option<SharedString>,
    pub count: Option<usize>,
    pub artifact: Option<SharedString>,
    pub from: Option<SharedString>,
    pub is_new_tab: bool,
    pub content: Option<TabContentRenderer>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_work_area_head(
    id_prefix: &str,
    tabs: &[OpenTab],
    active_id: &str,
    allow_new_tab: bool,
    look: &ShellLook,
    on_select: TabIdCallback,
    on_close: TabIdCallback,
    on_new: ActionCallback,
    on_collapse: ActionCallback,
) -> AnyElement {
    let tab_els = tabs.iter().enumerate().map(|(idx, tab)| {
        let is_on = tab.id.as_ref() == active_id;
        let tid_sel = tab.id.clone();
        let tid_cls = tab.id.clone();
        let on_select = on_select.clone();
        let on_close = on_close.clone();
        let icon_path = tab.icon.clone().or_else(|| {
            tab.artifact
                .as_ref()
                .map(|a| SharedString::from(artifact_icon_path(a)))
        });
        let hover_bg = look.hover;
        let ink = look.ink;
        let muted = look.muted;
        let card = look.card;
        let chip = look.chip;
        let shadow = look.card_shadow.clone();
        div()
            .id((SharedString::from(format!("{id_prefix}-tab")), idx))
            .relative()
            .flex()
            .items_center()
            .min_w(px(92.))
            .max_w(px(156.))
            .h(px(28.))
            .rounded(px(7.))
            .when(is_on, |s| s.bg(card).shadow(shadow))
            .when(!is_on, |s| s.hover(|h| h.bg(hover_bg)))
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, window, cx| on_select(tid_sel.clone(), window, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(10.))
                    .pr(px(26.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(if is_on { ink } else { muted })
                    .when_some(icon_path, |el, path| {
                        el.child(svg().path(path).size(px(13.)).text_color(muted))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(tab.title.clone()),
                    )
                    .when_some(tab.count, |el, count| {
                        el.child(
                            div()
                                .px(px(5.))
                                .rounded(px(4.))
                                .bg(chip)
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child(count.to_string()),
                        )
                    }),
            )
            .child(
                div()
                    .id((SharedString::from(format!("{id_prefix}-tab-x")), idx))
                    .absolute()
                    .top(px(6.))
                    .right(px(5.))
                    .size(px(16.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(muted)
                    .opacity(if is_on { 1. } else { 0.45 })
                    .hover(|s| s.bg(hover_bg).text_color(ink).opacity(1.))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_close(tid_cls.clone(), window, cx);
                    })
                    .child(svg().path("icons/x.svg").size(px(11.)).text_color(muted)),
            )
    });

    let hover_bg = look.hover;
    let ink = look.ink;
    let muted = look.muted;
    div()
        .h(px(HEAD_HEIGHT))
        .flex_none()
        .pl(px(6.))
        .pr(px(6.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(2.))
                .overflow_hidden()
                .children(tab_els)
                .when(allow_new_tab, |el| {
                    el.child(
                        div()
                            .id(SharedString::from(format!("{id_prefix}-ws-new")))
                            .size(px(28.))
                            .flex_none()
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(muted)
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(hover_bg).text_color(ink))
                            .on_click(move |_, window, cx| on_new(window, cx))
                            .child(svg().path("icons/plus.svg").size(px(14.)).text_color(muted)),
                    )
                }),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id_prefix}-ws-fold")))
                .size(px(28.))
                .flex_none()
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(muted)
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(hover_bg).text_color(ink))
                .on_click(move |_, window, cx| on_collapse(window, cx))
                .child(
                    svg()
                        .path("icons/panel-right.svg")
                        .size(px(15.))
                        .text_color(muted),
                ),
        )
        .into_any_element()
}

pub(crate) fn render_new_tab_body(
    id_prefix: &str,
    cfg: &NewTabConfig,
    look: &ShellLook,
    on_open_tool: TabIdCallback,
    on_open_source: OpenSourceCallback,
) -> AnyElement {
    let address_shadow = vec![
        ring_shadow(look.line_strong, 0.5),
        drop_shadow(
            1.,
            2.,
            0.,
            if look.is_dark {
                gpui_kit::hsla(0., 0., 0., 0.35)
            } else {
                gpui_kit::hsla(0., 0., 0., 0.06)
            },
        ),
    ];
    let list_shadow = address_shadow.clone();
    let card = look.card;
    let hover = look.hover;
    let chip = look.chip;
    let ink = look.ink;
    let text = look.text;
    let muted = look.muted;
    let faint = look.faint;
    let line_soft = look.line_soft;

    let tools_section = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .px(px(4.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child("Tools"),
        )
        .child(if cfg.tools.is_empty() {
            div()
                .px(px(4.))
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(faint)
                .child("No tools connected yet")
                .into_any_element()
        } else {
            div()
                .p(px(4.))
                .rounded(px(12.))
                .bg(card)
                .shadow(list_shadow.clone())
                .flex()
                .flex_col()
                .children(cfg.tools.iter().enumerate().map(|(idx, tool)| {
                    let cb = on_open_tool.clone();
                    let tid = tool.id.clone();
                    div()
                        .id((SharedString::from(format!("{id_prefix}-tool")), idx))
                        .relative()
                        .flex()
                        .flex_col()
                        .when(idx > 0, |el| {
                            el.child(div().ml(px(44.)).mr(px(8.)).h(px(1.)).bg(line_soft))
                        })
                        .child(
                            div()
                                .id((SharedString::from(format!("{id_prefix}-tool-btn")), idx))
                                .h(px(40.))
                                .px(px(8.))
                                .rounded(px(8.))
                                .hover(|s| s.bg(hover))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .on_click(move |_, window, cx| cb(tid.clone(), window, cx))
                                .child(
                                    div()
                                        .size(px(26.))
                                        .flex_none()
                                        .rounded(px(7.))
                                        .bg(chip)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(tool.icon.clone())
                                                .size(px(15.))
                                                .text_color(text),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ink)
                                        .child(tool.label.clone()),
                                )
                                .when_some(tool.shortcut.clone(), |el, sc| {
                                    el.child(
                                        div()
                                            .flex_none()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(6.))
                                            .bg(chip)
                                            .text_size(px(11.))
                                            .line_height(px(18.))
                                            .text_color(muted)
                                            .child(sc),
                                    )
                                }),
                        )
                }))
                .into_any_element()
        });

    let sources_section = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .px(px(4.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child("Suggested"),
        )
        .child(if cfg.sources.is_empty() {
            div()
                .px(px(4.))
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(faint)
                .child("Nothing suggested right now")
                .into_any_element()
        } else {
            div()
                .p(px(4.))
                .rounded(px(12.))
                .bg(card)
                .shadow(list_shadow)
                .flex()
                .flex_col()
                .children(cfg.sources.iter().enumerate().map(|(idx, src)| {
                    let cb = on_open_source.clone();
                    let src_cl = src.clone();
                    let mark = src.mark.clone().unwrap_or_else(|| {
                        src.title
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_else(|| "?".to_owned())
                            .into()
                    });
                    div()
                        .id((SharedString::from(format!("{id_prefix}-src")), idx))
                        .flex()
                        .flex_col()
                        .when(idx > 0, |el| {
                            el.child(div().ml(px(44.)).mr(px(8.)).h(px(1.)).bg(line_soft))
                        })
                        .child(
                            div()
                                .id((SharedString::from(format!("{id_prefix}-src-btn")), idx))
                                .h(px(48.))
                                .px(px(8.))
                                .rounded(px(8.))
                                .hover(|s| s.bg(hover))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .on_click(move |_, window, cx| cb(src_cl.clone(), window, cx))
                                .child(
                                    div()
                                        .size(px(26.))
                                        .flex_none()
                                        .rounded(px(7.))
                                        .bg(chip)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(muted)
                                        .child(mark),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(13.))
                                                .line_height(px(18.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(ink)
                                                .child(src.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(12.))
                                                .line_height(px(16.))
                                                .text_color(muted)
                                                .child(src.source.clone()),
                                        ),
                                ),
                        )
                }))
                .into_any_element()
        });

    div()
        .px(px(2.))
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(
            div()
                .h(px(34.))
                .px(px(12.))
                .rounded(px(10.))
                .bg(card)
                .shadow(address_shadow)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    svg()
                        .path("icons/search.svg")
                        .size(px(14.))
                        .text_color(faint),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .text_color(look.placeholder)
                        .child("Search or enter URL"),
                ),
        )
        .child(tools_section)
        .child(sources_section)
        .into_any_element()
}

pub(crate) fn render_artifact_body(
    name: &str,
    from: Option<&str>,
    artifact: &ShellArtifact,
    look: &ShellLook,
    cx: &App,
) -> AnyElement {
    let mono = RiffTheme::global(cx).font_mono.clone();
    let header = div()
        .pb(px(12.))
        .mb(px(12.))
        .border_b_1()
        .border_color(look.line)
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    svg()
                        .path(artifact_icon_path(name))
                        .size(px(14.))
                        .text_color(look.muted),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(name.to_owned()),
                ),
        )
        .when(from.is_some() || artifact.updated.is_some(), |el| {
            let meta = match (from, artifact.updated.as_deref()) {
                (Some(f), Some(u)) => format!("{f} · {u}"),
                (Some(f), None) => f.to_owned(),
                (None, Some(u)) => u.to_owned(),
                (None, None) => String::new(),
            };
            el.child(div().text_size(px(12.)).text_color(look.muted).child(meta))
        });

    let body: AnyElement =
        match &artifact.kind {
            ArtifactKind::Doc(doc) => {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .child(doc.title.clone()),
                    )
                    .children(doc.paragraphs.iter().map(|p| {
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(look.text)
                            .child(p.clone())
                    }))
                    .when(!doc.bullets.is_empty(), |el| {
                        el.child(div().flex().flex_col().gap(px(6.)).children(
                            doc.bullets.iter().map(|b| {
                                if let Some(rest) = b.strip_prefix("[x] ") {
                                    render_check_row(true, rest, look)
                                } else if let Some(rest) = b.strip_prefix("[ ] ") {
                                    render_check_row(false, rest, look)
                                } else {
                                    div()
                                        .flex()
                                        .items_start()
                                        .gap(px(8.))
                                        .text_size(px(13.))
                                        .line_height(px(20.))
                                        .text_color(look.ink)
                                        .child(div().text_color(look.faint).child("•"))
                                        .child(div().flex_1().child(b.clone()))
                                        .into_any_element()
                                }
                            }),
                        ))
                    })
                    .into_any_element()
            }
            ArtifactKind::Table(table) => {
                let line = look.line;
                let tray = look.tray;
                let ink = look.ink;
                let muted = look.muted;
                div()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(line)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .children(table.rows.iter().enumerate().map(|(r_idx, row)| {
                        let is_head = r_idx == 0;
                        div()
                            .flex()
                            .items_center()
                            .when(is_head, |s| s.bg(tray))
                            .when(r_idx > 0, |s| s.border_t_1().border_color(line))
                            .children(row.iter().enumerate().map(|(c_idx, _)| {
                                let val = evaluate_sheet_cell(table, r_idx, c_idx);
                                let st = table
                                    .styles
                                    .get(&(r_idx, c_idx))
                                    .copied()
                                    .unwrap_or_default();
                                let right_align = c_idx > 0 && !is_head;
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(8.))
                                    .py(px(6.))
                                    .when(c_idx > 0, |s| s.border_l_1().border_color(line))
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .when(is_head || st.bold, |s| s.font_weight(FontWeight::MEDIUM))
                                    .text_color(if is_head { muted } else { ink })
                                    .when(right_align, |s| s.flex().justify_end())
                                    .child(val)
                            }))
                    }))
                    .into_any_element()
            }
            ArtifactKind::Code { code, .. } => div()
                .p(px(12.))
                .rounded(px(8.))
                .bg(look.tray)
                .border_1()
                .border_color(look.line)
                .font_family(mono)
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(look.ink)
                .child(code.clone())
                .into_any_element(),
            ArtifactKind::Image(blocks) => {
                let wire_ink: Hsla = if look.is_dark {
                    gpui_kit::hsla(0., 0., 1., 0.5)
                } else {
                    gpui_kit::hsla(0., 0., 0., 0.42)
                };
                let wire_mid: Hsla = if look.is_dark {
                    gpui_kit::hsla(0., 0., 1., 0.2)
                } else {
                    gpui_kit::hsla(0., 0., 0., 0.16)
                };
                let wire_soft: Hsla = if look.is_dark {
                    gpui_kit::hsla(0., 0., 1., 0.08)
                } else {
                    gpui_kit::hsla(0., 0., 0., 0.07)
                };
                let scale = 2.4;
                div()
                    .relative()
                    .w(px(120. * scale))
                    .h(px(80. * scale))
                    .rounded(px(10.))
                    .bg(look.panel)
                    .border_1()
                    .border_color(look.line)
                    .children(blocks.iter().map(|b| {
                        let bg = match b.tone {
                            BlockTone::Ink => wire_ink,
                            BlockTone::Mid => wire_mid,
                            BlockTone::Soft => wire_soft,
                        };
                        div()
                            .absolute()
                            .left(px(b.x * scale))
                            .top(px(b.y * scale))
                            .w(px(b.w * scale))
                            .h(px(b.h * scale))
                            .rounded(px(b.r * scale))
                            .bg(bg)
                    }))
                    .into_any_element()
            }
            ArtifactKind::Files(entries) => div()
                .flex()
                .flex_col()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .children(entries.iter().enumerate().map(|(idx, entry)| {
                    let icon = if entry.is_folder {
                        "icons/folder.svg"
                    } else {
                        artifact_icon_path(&entry.name)
                    };
                    div()
                        .h(px(36.))
                        .px(px(10.))
                        .when(idx > 0, |s| s.border_t_1().border_color(look.line_soft))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(svg().path(icon).size(px(14.)).text_color(look.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .text_color(look.ink)
                                .child(entry.name.clone()),
                        )
                        .when_some(entry.size.clone(), |el, sz| {
                            el.child(div().text_size(px(12.)).text_color(look.muted).child(sz))
                        })
                }))
                .into_any_element(),
        };

    div()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .into_any_element()
}

fn render_check_row(checked: bool, label: &str, look: &ShellLook) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .child(
            div()
                .size(px(15.))
                .flex_none()
                .rounded(px(4.))
                .border_1()
                .border_color(if checked {
                    look.accent
                } else {
                    look.line_strong
                })
                .when(checked, |s| s.bg(look.accent))
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |el| {
                    el.child(
                        svg()
                            .path("icons/check.svg")
                            .size(px(10.))
                            .text_color(look.on_ink),
                    )
                }),
        )
        .child(
            div()
                .flex_1()
                .text_color(if checked { look.muted } else { look.ink })
                .child(label.to_owned()),
        )
        .into_any_element()
}
