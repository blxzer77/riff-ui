//! riff-uiux `CommitTrail`: compact branch commit history card with blue/gray
//! vertical trail spine, pending committing spinner + shimmer, inline backtick
//! file/branch reference chips with hover tooltips, colored kind badges,
//! expandable commit details (deterministic 3×3 agent pixel mark, 7-char hash
//! with copy feedback, diff stats, body), and merge branch S-curve sub-commits.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    TestSupportExt as _, Window, canvas, deferred, div, font, linear_color_stop, linear_gradient,
    point, prelude::FluentBuilder as _, px, relative, size,
};

use crate::paint::{mix, paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{BEND_HEIGHT, HEAD_HEIGHT, Look, MAX_WIDTH, ROW_HEIGHT, SUB_ROW_HEIGHT};

const COPY_FEEDBACK_MS: u64 = 1600;

/// Custom kind badge label and accent color.
#[derive(Clone, Debug)]
pub struct CommitKindSpec {
    pub label: SharedString,
    pub color: Hsla,
}

impl CommitKindSpec {
    pub fn new(label: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            label: label.into(),
            color,
        }
    }
}

/// Timestamp representation for a commit: either a plain relative string
/// (passed through verbatim, e.g. `"26m"`), an ISO 8601 timestamp, or Unix epoch ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommitTime {
    Text(SharedString),
    EpochMs(i64),
}

impl From<&str> for CommitTime {
    fn from(value: &str) -> Self {
        Self::Text(SharedString::from(value.to_owned()))
    }
}

impl From<String> for CommitTime {
    fn from(value: String) -> Self {
        Self::Text(SharedString::from(value))
    }
}

impl From<SharedString> for CommitTime {
    fn from(value: SharedString) -> Self {
        Self::Text(value)
    }
}

impl From<i64> for CommitTime {
    fn from(value: i64) -> Self {
        Self::EpochMs(value)
    }
}

/// Customizable UI strings for [`CommitTrail`].
#[derive(Clone, Debug)]
pub struct CommitTrailLabels {
    pub title: SharedString,
    pub now: SharedString,
    pub committing: SharedString,
    pub empty: SharedString,
}

impl Default for CommitTrailLabels {
    fn default() -> Self {
        Self {
            title: "Commits".into(),
            now: "now".into(),
            committing: "Committing".into(),
            empty: "No commits yet".into(),
        }
    }
}

/// One commit entry (or merge commit containing nested sub-commits) in [`CommitTrail`].
#[derive(Clone, Debug)]
pub struct CommitEntry {
    pub id: SharedString,
    pub hash: SharedString,
    pub message: SharedString,
    pub author: SharedString,
    pub co_author: Option<SharedString>,
    pub agent: bool,
    pub time: CommitTime,
    pub date: Option<SharedString>,
    pub kind: Option<SharedString>,
    pub tag: Option<SharedString>,
    pub files: Option<u32>,
    pub added: Option<u32>,
    pub removed: Option<u32>,
    pub body: Option<SharedString>,
    pub pending: bool,
    pub commits: Vec<CommitEntry>,
}

impl CommitEntry {
    pub fn new(
        id: impl Into<SharedString>,
        hash: impl Into<SharedString>,
        message: impl Into<SharedString>,
        author: impl Into<SharedString>,
        time: impl Into<CommitTime>,
    ) -> Self {
        Self {
            id: id.into(),
            hash: hash.into(),
            message: message.into(),
            author: author.into(),
            co_author: None,
            agent: false,
            time: time.into(),
            date: None,
            kind: None,
            tag: None,
            files: None,
            added: None,
            removed: None,
            body: None,
            pending: false,
            commits: Vec::new(),
        }
    }

    pub fn co_author(mut self, name: impl Into<SharedString>) -> Self {
        let s = name.into();
        self.co_author = (!s.is_empty()).then_some(s);
        self
    }

    pub fn agent(mut self, is_agent: bool) -> Self {
        self.agent = is_agent;
        self
    }

    pub fn date(mut self, date: impl Into<SharedString>) -> Self {
        let s = date.into();
        self.date = (!s.is_empty()).then_some(s);
        self
    }

    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        let s = kind.into();
        self.kind = (!s.is_empty()).then_some(s);
        self
    }

    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        let s = tag.into();
        self.tag = (!s.is_empty()).then_some(s);
        self
    }

    pub fn diff(mut self, files: u32, added: u32, removed: u32) -> Self {
        self.files = Some(files);
        self.added = Some(added);
        self.removed = Some(removed);
        self
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        let s = body.into();
        self.body = (!s.is_empty()).then_some(s);
        self
    }

    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    pub fn commits(mut self, sub: impl IntoIterator<Item = CommitEntry>) -> Self {
        self.commits = sub.into_iter().collect();
        self
    }

    pub fn is_merge(&self) -> bool {
        !self.commits.is_empty()
    }

    pub fn short_hash(&self) -> String {
        self.hash.chars().take(7).collect()
    }
}

/// Deterministic pin overrides for stories and visual verification.
#[derive(Clone, Debug, Default)]
pub struct CommitTrailPin {
    pub freeze: Option<Duration>,
    pub hovered_ref: Option<(SharedString, SharedString)>,
}

/// Parsed message fragment (plain text or inline `` `ref` `` token).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MessagePart {
    Text(String),
    Ref(String),
}

/// Splits a commit message around inline backtick tokens `` `name` ``.
pub(crate) fn parse_message_parts(msg: &str) -> Vec<MessagePart> {
    let mut parts = Vec::new();
    let mut rest = msg;
    while let Some(start) = rest.find('`') {
        if start > 0 {
            parts.push(MessagePart::Text(rest[..start].to_owned()));
        }
        let after = &rest[start + 1..];
        if let Some(end) = after.find('`') {
            if end > 0 {
                parts.push(MessagePart::Ref(after[..end].to_owned()));
            } else {
                parts.push(MessagePart::Text("``".to_owned()));
            }
            rest = &after[end + 1..];
        } else {
            parts.push(MessagePart::Text(rest[start..].to_owned()));
            return parts;
        }
    }
    if !rest.is_empty() {
        parts.push(MessagePart::Text(rest.to_owned()));
    }
    parts
}

/// Returns true when a ref token matches `/\.[a-z0-9]{1,6}$/i` (with non-empty stem).
pub(crate) fn is_file_ref(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && !ext.is_empty()
        && ext.len() <= 6
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Deterministic symmetric 3×3 agent pixel pattern matching upstream `h(name)`.
pub(crate) fn agent_pixel_pattern(name: &str) -> [bool; 9] {
    let mut h: u32 = 0;
    for ch in name.chars() {
        h = h.wrapping_mul(31).wrapping_add((ch as u32) & 0xffff);
    }
    for k in 0..64u32 {
        let bits = (h >> (k % 26)) & 63;
        let mut cells = [false; 9];
        let mut count = 0;
        for r in 0..3 {
            let a = ((bits >> (r * 2)) & 1) != 0;
            let b = ((bits >> (r * 2 + 1)) & 1) != 0;
            cells[r * 3] = a;
            cells[r * 3 + 1] = b;
            cells[r * 3 + 2] = a;
            count += usize::from(a) * 2 + usize::from(b);
        }
        if count >= 5 {
            return cells;
        }
        h = h.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    }
    [true, false, true, false, true, false, true, false, true]
}

fn parse_iso_epoch_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 10 {
        return None;
    }
    let date_part = &s[..10];
    let civil = crate::civil::CivilDate::parse_iso(date_part)?;
    let mut total_secs = civil.days_since_epoch() * 86_400;
    if s.len() >= 19 && (s.as_bytes()[10] == b'T' || s.as_bytes()[10] == b' ') {
        let hh: i64 = s.get(11..13)?.parse().ok()?;
        let mm: i64 = s.get(14..16)?.parse().ok()?;
        let ss: i64 = s.get(17..19)?.parse().ok()?;
        total_secs += hh * 3600 + mm * 60 + ss;
    }
    Some(total_secs * 1000)
}

/// Formats commit time matching upstream `s(time, now, labels.now)`: plain
/// relative strings pass through verbatim; ISO / epoch timestamps format relative to `now_ms`.
pub(crate) fn format_commit_time(
    time: &CommitTime,
    now_ms: Option<i64>,
    now_label: &str,
) -> String {
    let ts_ms = match time {
        CommitTime::EpochMs(ms) => Some(*ms),
        CommitTime::Text(s) => match parse_iso_epoch_ms(s.as_ref()) {
            Some(ms) => Some(ms),
            None => return s.to_string(),
        },
    };
    let Some(ts) = ts_ms else {
        return String::new();
    };
    let now = now_ms.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(ts)
    });
    let diff_s = ((now - ts) / 1000).max(0);
    if diff_s < 60 {
        now_label.to_owned()
    } else if diff_s < 3600 {
        format!("{}m", diff_s / 60)
    } else if diff_s < 86_400 {
        format!("{}h", diff_s / 3600)
    } else if diff_s < 86_400 * 30 {
        format!("{}d", diff_s / 86_400)
    } else if diff_s < 86_400 * 365 {
        format!("{}mo", diff_s / (86_400 * 30))
    } else {
        format!("{}y", diff_s / (86_400 * 365))
    }
}

/// Built-in sample commit trail matching stories & interactive demo.
pub fn default_commits() -> Vec<CommitEntry> {
    vec![
        CommitEntry::new(
            "c1",
            "8f3a91c2b4",
            "Guard null tax fallback in `checkout.ts`",
            "Release agent",
            "26m",
        )
        .agent(true)
        .co_author("Lena Hart")
        .date("Dec 7, 2026 · 14:12")
        .kind("fix")
        .diff(3, 48, 12)
        .body("Adds a safe fallback when EU tax_rate is null during canary migrations and covers it with unit tests."),
        CommitEntry::new(
            "c2",
            "5d1e80a93f",
            "Merge `feat/tax-fallback` into `main`",
            "Jonas Weber",
            "38m",
        )
        .date("Dec 7, 2026 · 14:00")
        .kind("merge")
        .tag("v2.19.1")
        .commits([
            CommitEntry::new(
                "c2-1",
                "1a4b72e88c",
                "Add fallback schema helper in `tax.ts`",
                "Release agent",
                "44m",
            )
            .agent(true)
            .date("Dec 7, 2026 · 13:54")
            .kind("feat")
            .diff(2, 64, 4),
            CommitEntry::new(
                "c2-2",
                "9c0f31d52a",
                "Add regression suite in `tax.test.ts`",
                "Release agent",
                "41m",
            )
            .agent(true)
            .date("Dec 7, 2026 · 13:57")
            .kind("test")
            .diff(1, 52, 0),
        ]),
        CommitEntry::new(
            "c3",
            "3b7c20f41e",
            "Tune lock timeout in `migrations.sql`",
            "Mara Novak",
            "2h",
        )
        .date("Dec 7, 2026 · 12:18")
        .kind("perf")
        .diff(1, 9, 3),
        CommitEntry::new(
            "c4",
            "0e91a5b72d",
            "Document canary rollback checklist in `RUNBOOK.md`",
            "Sofia Lind",
            "3d",
        )
        .date("Dec 4, 2026 · 09:40")
        .kind("docs")
        .diff(1, 31, 6),
    ]
}

pub fn default_refs() -> BTreeMap<SharedString, SharedString> {
    let mut map = BTreeMap::new();
    map.insert(
        "checkout.ts".into(),
        "services/checkout/src/checkout.ts".into(),
    );
    map.insert(
        "feat/tax-fallback".into(),
        "Feature branch · 2 commits ahead".into(),
    );
    map.insert("main".into(), "Default production branch".into());
    map.insert("tax.ts".into(), "services/checkout/src/tax.ts".into());
    map.insert(
        "tax.test.ts".into(),
        "services/checkout/src/tax.test.ts".into(),
    );
    map.insert(
        "migrations.sql".into(),
        "db/migrations/migrations.sql".into(),
    );
    map.insert("RUNBOOK.md".into(), "docs/ops/RUNBOOK.md".into());
    map
}

type BranchCb = Arc<dyn Fn(SharedString, &mut Window, &mut App)>;
type OpenCb = Arc<dyn Fn(Option<SharedString>, &mut Window, &mut App)>;
type CopyCb = Arc<dyn Fn(SharedString, &mut Window, &mut App)>;

struct TrailState {
    branch: Option<SharedString>,
    branch_menu_open: bool,
    open_id: Option<SharedString>,
    expanded_merges: BTreeSet<SharedString>,
    hovered_row: Option<SharedString>,
    hovered_ref: Option<(SharedString, SharedString)>,
    copied_id: Option<SharedString>,
    _copy_task: Option<Task<()>>,
    started: Instant,
}

/// Compact branch commit history card with trail spine and expandable details.
#[derive(IntoElement)]
pub struct CommitTrail {
    id: ElementId,
    branch: Option<SharedString>,
    branches: Vec<SharedString>,
    commits: Vec<CommitEntry>,
    refs: BTreeMap<SharedString, SharedString>,
    kinds: BTreeMap<SharedString, CommitKindSpec>,
    labels: CommitTrailLabels,
    has_more: bool,
    now_ms: Option<i64>,
    default_open: Option<SharedString>,
    default_expanded: BTreeSet<SharedString>,
    width: Option<Pixels>,
    on_branch_change: Option<BranchCb>,
    on_open_change: Option<OpenCb>,
    on_copy: Option<CopyCb>,
    pin: Option<CommitTrailPin>,
}

impl CommitTrail {
    pub fn new(id: impl Into<ElementId>, commits: impl IntoIterator<Item = CommitEntry>) -> Self {
        Self {
            id: id.into(),
            branch: None,
            branches: Vec::new(),
            commits: commits.into_iter().collect(),
            refs: BTreeMap::new(),
            kinds: BTreeMap::new(),
            labels: CommitTrailLabels::default(),
            has_more: false,
            now_ms: None,
            default_open: None,
            default_expanded: BTreeSet::new(),
            width: None,
            on_branch_change: None,
            on_open_change: None,
            on_copy: None,
            pin: None,
        }
    }

    pub fn branch(mut self, branch: impl Into<SharedString>) -> Self {
        let b = branch.into();
        self.branch = (!b.is_empty()).then_some(b);
        self
    }

    pub fn branches(mut self, branches: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.branches = branches.into_iter().map(Into::into).collect();
        self
    }

    pub fn refs(mut self, refs: BTreeMap<SharedString, SharedString>) -> Self {
        self.refs = refs;
        self
    }

    pub fn kinds(mut self, kinds: BTreeMap<SharedString, CommitKindSpec>) -> Self {
        self.kinds = kinds;
        self
    }

    pub fn labels(mut self, labels: CommitTrailLabels) -> Self {
        self.labels = labels;
        self
    }

    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    pub fn now_ms(mut self, now_ms: i64) -> Self {
        self.now_ms = Some(now_ms);
        self
    }

    pub fn default_open(mut self, commit_id: impl Into<SharedString>) -> Self {
        self.default_open = Some(commit_id.into());
        self
    }

    pub fn default_expanded(
        mut self,
        merge_ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_expanded = merge_ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_branch_change(
        mut self,
        cb: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_branch_change = Some(Arc::new(cb));
        self
    }

    pub fn on_open_change(
        mut self,
        cb: impl Fn(Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Arc::new(cb));
        self
    }

    pub fn on_copy(mut self, cb: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Arc::new(cb));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CommitTrailPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn add_cubic_bezier(
    pb: &mut PathBuilder,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p1: (f32, f32),
) {
    const STEPS: usize = 14;
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let t2 = t * t;
        let x = mt2 * mt * p0.0 + 3.0 * mt2 * t * c1.0 + 3.0 * mt * t2 * c2.0 + t2 * t * p1.0;
        let y = mt2 * mt * p0.1 + 3.0 * mt2 * t * c1.1 + 3.0 * mt * t2 * c2.1 + t2 * t * p1.1;
        pb.line_to(point(px(x), px(y)));
    }
}

fn icon_branch(color: Hsla, size_px: Pixels) -> AnyElement {
    div()
        .flex_none()
        .w(size_px)
        .h(size_px)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.3));
                    pb.move_to(pt(4.0, 4.2));
                    pb.line_to(pt(4.0, 9.8));
                    pb.move_to(pt(10.0, 4.2));
                    pb.line_to(pt(10.0, 6.2));
                    pb.line_to(pt(4.0, 9.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    let r = b.size.width * (1.4 / 14.0);
                    paint_circle(pt(4.0, 3.0), r, color, window);
                    paint_circle(pt(10.0, 3.0), r, color, window);
                    paint_circle(pt(4.0, 11.0), r, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_file(color: Hsla, size_px: Pixels) -> AnyElement {
    div()
        .flex_none()
        .w(size_px)
        .h(size_px)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.2));
                    pb.move_to(pt(3.5, 2.0));
                    pb.line_to(pt(8.2, 2.0));
                    pb.line_to(pt(10.8, 4.6));
                    pb.line_to(pt(10.8, 12.0));
                    pb.line_to(pt(3.5, 12.0));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron(color: Hsla, down: bool) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    if down {
                        pb.move_to(pt(3.0, 4.5));
                        pb.line_to(pt(6.0, 7.6));
                        pb.line_to(pt(9.0, 4.5));
                    } else {
                        pb.move_to(pt(4.5, 3.0));
                        pb.line_to(pt(7.6, 6.0));
                        pb.line_to(pt(4.5, 9.0));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_copy(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut front = PathBuilder::stroke(px(1.3));
                    front.move_to(pt(4.5, 4.0));
                    front.line_to(pt(9.8, 4.0));
                    front.line_to(pt(9.8, 9.8));
                    front.line_to(pt(4.5, 9.8));
                    front.close();
                    if let Ok(p) = front.build() {
                        window.paint_path(p, color);
                    }
                    let mut back = PathBuilder::stroke(px(1.3));
                    back.move_to(pt(7.5, 3.8));
                    back.line_to(pt(7.5, 2.2));
                    back.line_to(pt(2.2, 2.2));
                    back.line_to(pt(2.2, 7.5));
                    back.line_to(pt(4.2, 7.5));
                    if let Ok(p) = back.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check_mini(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(2.4, 6.2));
                    pb.line_to(pt(4.8, 8.6));
                    pb.line_to(pt(9.6, 3.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn marker_done(wash: Hsla, accent: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(18.))
        .h(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().w(px(16.)).h(px(16.)).child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        paint_circle(b.center(), b.size.width * 0.5, wash, window);
                        let pt = |x: f32, y: f32| {
                            point(
                                b.origin.x + b.size.width * (x / 16.0),
                                b.origin.y + b.size.height * (y / 16.0),
                            )
                        };
                        let mut pb = PathBuilder::stroke(px(1.6));
                        pb.move_to(pt(4.8, 8.2));
                        pb.line_to(pt(7.0, 10.4));
                        pb.line_to(pt(11.4, 5.8));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, accent);
                        }
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

fn marker_pending(card: Hsla, wash: Hsla, accent: Hsla, elapsed_ms: f32) -> AnyElement {
    let angle = ((elapsed_ms % 900.0) / 900.0) * TAU;
    div()
        .flex_none()
        .w(px(18.))
        .h(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().w(px(16.)).h(px(16.)).child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let c = b.center();
                        paint_circle(c, b.size.width * 0.5, card, window);
                        let r = b.size.width.as_f32() * 0.4;
                        let mut ring = PathBuilder::stroke(px(1.6));
                        for i in 0..=24 {
                            let a = (i as f32 / 24.0) * TAU;
                            let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                            if i == 0 {
                                ring.move_to(p);
                            } else {
                                ring.line_to(p);
                            }
                        }
                        if let Ok(p) = ring.build() {
                            window.paint_path(p, wash);
                        }
                        let mut arc = PathBuilder::stroke(px(1.7));
                        let span = TAU * 0.3;
                        for i in 0..=12 {
                            let a = angle + (i as f32 / 12.0) * span;
                            let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                            if i == 0 {
                                arc.move_to(p);
                            } else {
                                arc.line_to(p);
                            }
                        }
                        if let Ok(p) = arc.build() {
                            window.paint_path(p, accent);
                        }
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

fn agent_pixel_mark(name: &str, color: Hsla) -> AnyElement {
    let cells = agent_pixel_pattern(name);
    div()
        .flex_none()
        .w(px(11.))
        .h(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let step = b.size.width.as_f32() / 3.0;
                    let cell_s = (step - 0.8).max(1.5);
                    for (idx, &on) in cells.iter().enumerate() {
                        if !on {
                            continue;
                        }
                        let r = idx / 3;
                        let c = idx % 3;
                        let rect = Bounds::new(
                            point(
                                b.origin.x + px(c as f32 * step + 0.4),
                                b.origin.y + px(r as f32 * step + 0.4),
                            ),
                            size(px(cell_s), px(cell_s)),
                        );
                        paint_rounded(rect, px(0.8), color, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn merge_bend(open_out: bool, continue_main: bool, color: Hsla) -> AnyElement {
    div()
        .w_full()
        .h(BEND_HEIGHT)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let ox = b.origin.x.as_f32() + 8.0;
                    let oy = b.origin.y.as_f32();
                    if continue_main {
                        let mut spine = PathBuilder::stroke(px(1.5));
                        spine.move_to(point(px(ox + 9.0), px(oy)));
                        spine.line_to(point(px(ox + 9.0), px(oy + 14.0)));
                        if let Ok(p) = spine.build() {
                            window.paint_path(p, color);
                        }
                    }
                    let mut pb = PathBuilder::stroke(px(1.5));
                    if open_out {
                        // M9 0 C9 8 21 6 21 14
                        pb.move_to(point(px(ox + 9.0), px(oy)));
                        add_cubic_bezier(
                            &mut pb,
                            (ox + 9.0, oy),
                            (ox + 9.0, oy + 8.0),
                            (ox + 21.0, oy + 6.0),
                            (ox + 21.0, oy + 14.0),
                        );
                    } else {
                        // M21 0 C21 8 9 6 9 14
                        pb.move_to(point(px(ox + 21.0), px(oy)));
                        add_cubic_bezier(
                            &mut pb,
                            (ox + 21.0, oy),
                            (ox + 21.0, oy + 8.0),
                            (ox + 9.0, oy + 6.0),
                            (ox + 9.0, oy + 14.0),
                        );
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn resolve_kind_badge(
    kind: &str,
    custom: &BTreeMap<SharedString, CommitKindSpec>,
    look: &Look,
) -> Option<(SharedString, Hsla, Hsla)> {
    if let Some(spec) = custom.get(kind) {
        let bg = mix(Hsla::transparent_black(), spec.color, 0.12);
        return Some((spec.label.clone(), spec.color, bg));
    }
    look.kind_colors(kind)
        .map(|(lbl, fg, bg)| (SharedString::from(lbl), fg, bg))
}

struct MessageCtx<'a> {
    root_id: &'a ElementId,
    commit_id: &'a SharedString,
    refs: &'a BTreeMap<SharedString, SharedString>,
    hovered_ref: &'a Option<(SharedString, SharedString)>,
    state: &'a Entity<TrailState>,
    look: &'a Look,
    font_mono: &'a SharedString,
    compact: bool,
}

fn render_message_inline(msg: &str, ctx: &MessageCtx<'_>) -> AnyElement {
    let parts = parse_message_parts(msg);
    let font_sz = if ctx.compact { px(13.) } else { px(14.) };
    let line_h = if ctx.compact { px(18.) } else { px(20.) };
    let text_col = if ctx.compact {
        ctx.look.text
    } else {
        ctx.look.ink
    };

    if parts.iter().all(|p| matches!(p, MessagePart::Text(_))) {
        return div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(font_sz)
            .line_height(line_h)
            .text_color(text_col)
            .child(msg.to_owned())
            .into_any_element();
    }

    let mut row = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(3.))
        .overflow_hidden()
        .text_size(font_sz)
        .line_height(line_h)
        .text_color(text_col);

    for (pi, part) in parts.into_iter().enumerate() {
        match part {
            MessagePart::Text(t) => {
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    row = row.child(
                        div()
                            .when(trimmed.len() <= 16, |d| d.flex_none())
                            .when(trimmed.len() > 16, |d| {
                                d.min_w_0().overflow_hidden().text_ellipsis()
                            })
                            .whitespace_nowrap()
                            .child(trimmed.to_owned()),
                    );
                }
            }
            MessagePart::Ref(name) => {
                let is_file = is_file_ref(&name);
                let ref_key = (ctx.commit_id.clone(), SharedString::from(name.clone()));
                let is_tip = ctx.hovered_ref.as_ref() == Some(&ref_key);
                let desc =
                    ctx.refs.get(name.as_str()).cloned().unwrap_or_else(|| {
                        SharedString::from(if is_file { "File" } else { "Branch" })
                    });
                let st_hv = ctx.state.clone();
                let key_hv = ref_key.clone();

                let chip_icon = if is_file {
                    icon_file(ctx.look.muted, px(11.))
                } else {
                    icon_branch(ctx.look.muted, px(11.))
                };

                let mut chip_wrap = div().relative().flex_none().child(
                    div()
                        .id(ElementId::from((
                            ctx.root_id.clone(),
                            format!("ref-{}-{pi}", ctx.commit_id),
                        )))
                        .h(px(20.))
                        .px(px(5.))
                        .rounded(px(5.))
                        .bg(ctx.look.hover)
                        .border_1()
                        .border_color(ctx.look.divider)
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .font_family(ctx.font_mono.clone())
                        .text_size(px(11.5))
                        .line_height(px(18.))
                        .text_color(ctx.look.ink)
                        .on_hover(move |h, _, cx| {
                            st_hv.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(key_hv.clone())
                                } else if s.hovered_ref.as_ref() == Some(&key_hv) {
                                    None
                                } else {
                                    s.hovered_ref.clone()
                                };
                                if s.hovered_ref != next {
                                    s.hovered_ref = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(chip_icon)
                        .child(name.clone()),
                );

                if is_tip {
                    let tip_icon = if is_file {
                        icon_file(ctx.look.tip_ink.opacity(0.8), px(12.))
                    } else {
                        icon_branch(ctx.look.tip_ink.opacity(0.8), px(12.))
                    };
                    let tip = div()
                        .py(px(6.))
                        .px(px(9.))
                        .rounded(px(8.))
                        .bg(ctx.look.tip)
                        .shadow(ctx.look.popover_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .whitespace_nowrap()
                                .font_family(ctx.font_mono.clone())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ctx.look.tip_ink)
                                .child(tip_icon)
                                .child(name),
                        )
                        .child(
                            div()
                                .whitespace_nowrap()
                                .text_size(px(11.))
                                .text_color(ctx.look.tip_ink.opacity(0.72))
                                .child(desc),
                        );

                    chip_wrap = chip_wrap.child(
                        deferred(
                            div()
                                .absolute()
                                .bottom(relative(1.0))
                                .left_0()
                                .mb(px(6.))
                                .child(tip),
                        )
                        .with_priority(3),
                    );
                }

                row = row.child(chip_wrap);
            }
        }
    }

    row.into_any_element()
}

struct DetailsCtx<'a> {
    root_id: &'a ElementId,
    state: &'a Entity<TrailState>,
    look: &'a Look,
    font_mono: &'a SharedString,
    tnum_font: &'a gpui_kit::Font,
    now_ms: Option<i64>,
    now_label: &'a str,
    copied_id: Option<&'a SharedString>,
    on_copy: &'a Option<CopyCb>,
    nested: bool,
    spine_color: Option<Hsla>,
    sub_spine: bool,
}

fn render_commit_details(commit: &CommitEntry, ctx: &DetailsCtx<'_>) -> AnyElement {
    let is_copied = ctx.copied_id == Some(&commit.id);
    let short_h = commit.short_hash();
    let full_h = commit.hash.clone();
    let cid_copy = commit.id.clone();
    let st_copy = ctx.state.clone();
    let on_copy = ctx.on_copy.clone();
    let date_display = commit.date.clone().unwrap_or_else(|| {
        SharedString::from(format_commit_time(&commit.time, ctx.now_ms, ctx.now_label))
    });

    let indent = if ctx.nested { px(46.) } else { px(40.) };

    let mut line1 = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(5.))
        .gap_y(px(2.))
        .text_size(px(12.))
        .line_height(px(17.));

    if commit.agent {
        line1 = line1.child(agent_pixel_mark(commit.author.as_ref(), ctx.look.mark));
    }

    line1 = line1
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(ctx.look.text)
                .child(commit.author.clone()),
        )
        .when_some(commit.co_author.clone(), |d, co| {
            d.child(div().text_color(ctx.look.muted).child(format!("with {co}")))
        })
        .child(div().text_color(ctx.look.faint).child("·"))
        .child(div().text_color(ctx.look.muted).child(date_display));

    let copy_btn = div()
        .id(ElementId::from((
            ctx.root_id.clone(),
            format!("copy-{}", commit.id),
        )))
        .role(Role::Button)
        .aria_label(if is_copied { "Copied" } else { "Copy hash" })
        .test_support()
        .h(px(20.))
        .px(px(5.))
        .rounded(px(5.))
        .bg(ctx.look.hover)
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if is_copied {
            ctx.look.green
        } else {
            ctx.look.muted
        })
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(full_h.to_string()));
            let cid = cid_copy.clone();
            st_copy.update(cx, |s, cx| {
                s.copied_id = Some(cid.clone());
                cx.notify();
                s._copy_task = Some(cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(COPY_FEEDBACK_MS))
                        .await;
                    let _ = weak.update(cx, |this, cx| {
                        if this.copied_id.as_ref() == Some(&cid) {
                            this.copied_id = None;
                            cx.notify();
                        }
                    });
                }));
            });
            if let Some(cb) = &on_copy {
                cb(full_h.clone(), window, cx);
            }
        })
        .child(if is_copied {
            icon_check_mini(ctx.look.green)
        } else {
            icon_copy(ctx.look.muted)
        })
        .child(if is_copied { "Copied" } else { "Copy" });

    let mut line2 = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(6.))
        .gap_y(px(2.))
        .text_size(px(12.))
        .line_height(px(18.))
        .child(
            div()
                .font_family(ctx.font_mono.clone())
                .text_size(px(11.5))
                .text_color(ctx.look.muted)
                .child(short_h),
        )
        .child(copy_btn);

    if let Some(files) = commit.files {
        line2 = line2
            .child(div().text_color(ctx.look.faint).child("·"))
            .child(
                div()
                    .font(ctx.tnum_font.clone())
                    .text_color(ctx.look.muted)
                    .child(format!(
                        "{files} {}",
                        if files == 1 { "file" } else { "files" }
                    )),
            );
    }

    if commit.added.is_some() || commit.removed.is_some() {
        let added = commit.added.unwrap_or(0);
        let removed = commit.removed.unwrap_or(0);
        line2 = line2
            .child(
                div()
                    .font(ctx.tnum_font.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ctx.look.green)
                    .child(format!("+{added}")),
            )
            .child(
                div()
                    .font(ctx.tnum_font.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ctx.look.red)
                    .child(format!("\u{2212}{removed}")),
            );
    }

    div()
        .relative()
        .w_full()
        .pl(indent)
        .pr(px(10.))
        .pt(px(2.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .when_some(ctx.spine_color, |d, sc| {
            d.child(
                div()
                    .absolute()
                    .left(px(16.25))
                    .top_0()
                    .bottom_0()
                    .w(px(1.5))
                    .bg(sc),
            )
        })
        .when(ctx.sub_spine, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(28.25))
                    .top_0()
                    .bottom_0()
                    .w(px(1.5))
                    .bg(ctx.look.accent),
            )
        })
        .child(line1)
        .child(line2)
        .when_some(commit.body.clone(), |d, body| {
            d.child(
                div()
                    .mt(px(2.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(ctx.look.text)
                    .child(body),
            )
        })
        .into_any_element()
}

impl RenderOnce for CommitTrail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_branch = self
            .branch
            .clone()
            .or_else(|| self.branches.first().cloned());
        let init_open = self.default_open.clone();
        let init_expanded = self.default_expanded.clone();

        let state: Entity<TrailState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                TrailState {
                    branch: init_branch,
                    branch_menu_open: false,
                    open_id: init_open,
                    expanded_merges: init_expanded,
                    hovered_row: None,
                    hovered_ref: None,
                    copied_id: None,
                    _copy_task: None,
                    started: Instant::now(),
                }
            });

        let (
            active_branch,
            branch_menu_open,
            open_id,
            expanded_merges,
            hovered_row,
            st_hovered_ref,
            copied_id,
            started,
        ) = {
            let s = state.read(cx);
            (
                s.branch.clone(),
                s.branch_menu_open,
                s.open_id.clone(),
                s.expanded_merges.clone(),
                s.hovered_row.clone(),
                s.hovered_ref.clone(),
                s.copied_id.clone(),
                s.started,
            )
        };

        let hovered_ref = self
            .pin
            .as_ref()
            .and_then(|p| p.hovered_ref.clone())
            .or(st_hovered_ref);

        let any_pending = self.commits.iter().any(|c| c.pending);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.as_ref().and_then(|p| p.freeze);
        let elapsed_ms = if reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            if any_pending {
                window.request_animation_frame();
            }
            started.elapsed().as_secs_f32() * 1000.0
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let landed_count: usize = self
            .commits
            .iter()
            .map(|c| usize::from(!c.pending) + c.commits.iter().filter(|sub| !sub.pending).count())
            .sum();
        let count_str = format!(
            "{landed_count} {}",
            if landed_count == 1 {
                "commit"
            } else {
                "commits"
            }
        );

        // Header (.ui-cmt__head)
        let display_branch = active_branch
            .clone()
            .or_else(|| self.branch.clone())
            .or_else(|| self.branches.first().cloned());

        let left_head: AnyElement = if self.branches.len() > 1 {
            let cur_b = display_branch
                .clone()
                .unwrap_or_else(|| self.branches[0].clone());
            let st_menu = state.clone();
            let hover_bg = look.hover;

            let mut trigger_wrap = div().relative().child(
                div()
                    .id(ElementId::from((self.id.clone(), "branch-trigger")))
                    .role(Role::Button)
                    .aria_label(format!("Switch branch: {cur_b}"))
                    .test_support()
                    .h(px(26.))
                    .px(px(7.))
                    .ml(px(-7.))
                    .rounded(px(7.))
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_menu.update(cx, |s, cx| {
                            s.branch_menu_open = !s.branch_menu_open;
                            cx.notify();
                        });
                    })
                    .child(icon_branch(look.muted, px(14.)))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.strong)
                            .child(cur_b.clone()),
                    )
                    .child(icon_chevron(look.muted, true)),
            );

            if branch_menu_open {
                let mut menu = div()
                    .min_w(px(168.))
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.divider)
                    .shadow(look.popover_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(1.));

                for (bi, bname) in self.branches.iter().enumerate() {
                    let is_active = bname == &cur_b;
                    let st_pick = state.clone();
                    let bn = bname.clone();
                    let on_branch = self.on_branch_change.clone();
                    let hv = look.hover;
                    menu = menu.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("br-{bi}"))))
                            .role(Role::Button)
                            .aria_label(bname.clone())
                            .test_support()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .hover(move |s| s.bg(hv))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.branch = Some(bn.clone());
                                    s.branch_menu_open = false;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_branch {
                                    cb(bn.clone(), window, cx);
                                }
                            })
                            .child(
                                div()
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(12.))
                                    .font_weight(if is_active {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if is_active { look.strong } else { look.text })
                                    .child(bname.clone()),
                            )
                            .when(is_active, |d| d.child(icon_check_mini(look.accent))),
                    );
                }

                trigger_wrap = trigger_wrap.child(
                    deferred(
                        div()
                            .absolute()
                            .top(relative(1.0))
                            .left_0()
                            .mt(px(4.))
                            .child(menu),
                    )
                    .with_priority(3),
                );
            }

            trigger_wrap.into_any_element()
        } else if let Some(bname) = display_branch {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(icon_branch(look.muted, px(14.)))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(20.))
                        .text_color(look.strong)
                        .child(bname),
                )
                .into_any_element()
        } else {
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(20.))
                .text_color(look.strong)
                .child(self.labels.title.clone())
                .into_any_element()
        };

        let head = div()
            .w_full()
            .h(HEAD_HEIGHT)
            .px(px(12.))
            .pb(px(2.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(left_head)
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child(count_str),
            );

        // Card body
        let mut card = div()
            .w_full()
            .py(px(6.))
            .px(px(4.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col();

        if self.commits.is_empty() {
            card = card.child(
                div()
                    .w_full()
                    .py(px(24.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(self.labels.empty.clone()),
            );
        } else {
            let any_open = open_id.is_some();
            let total_rows = self.commits.len();

            for (i, commit) in self.commits.iter().enumerate() {
                let is_merge = commit.is_merge();
                let is_expanded = is_merge && expanded_merges.contains(&commit.id);
                let is_open = !is_merge && open_id.as_ref() == Some(&commit.id);
                let is_hov = hovered_row.as_ref() == Some(&commit.id);
                let is_dim = any_open && !is_open && !is_merge;

                let has_prev = i > 0;
                let has_next = i + 1 < total_rows;
                let prev_pending = has_prev && self.commits[i - 1].pending;
                let next_pending = has_next && self.commits[i + 1].pending;

                let top_spine = has_prev.then_some(if commit.pending || prev_pending {
                    look.line
                } else {
                    look.accent
                });
                let bot_spine = (has_next || is_expanded || (self.has_more && !has_next))
                    .then_some(if commit.pending || next_pending {
                        look.line
                    } else {
                        look.accent
                    });

                let marker_el = if commit.pending {
                    marker_pending(look.card, look.wash, look.accent, elapsed_ms)
                } else {
                    marker_done(look.wash, look.accent)
                };

                let msg_ctx = MessageCtx {
                    root_id: &self.id,
                    commit_id: &commit.id,
                    refs: &self.refs,
                    hovered_ref: &hovered_ref,
                    state: &state,
                    look: &look,
                    font_mono: &theme.font_mono,
                    compact: false,
                };
                let msg_el = render_message_inline(commit.message.as_ref(), &msg_ctx);

                let tag_el = commit.tag.as_ref().map(|tag| {
                    div()
                        .flex_none()
                        .h(px(18.))
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(look.hover)
                        .border_1()
                        .border_color(look.divider)
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(tag.clone())
                });

                let kind_el = commit
                    .kind
                    .as_deref()
                    .and_then(|k| resolve_kind_badge(k, &self.kinds, &look))
                    .map(|(lbl, fg, bg)| {
                        div()
                            .flex_none()
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(bg)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(lbl)
                    });

                let time_el: AnyElement = if commit.pending {
                    let shimmer_phase = ((elapsed_ms % 1400.0) / 1400.0) * TAU;
                    let t_mix = 0.5 + 0.5 * shimmer_phase.cos();
                    let col = mix(look.muted, look.accent, t_mix * 0.65);
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(col)
                        .child(self.labels.committing.clone())
                        .into_any_element()
                } else {
                    let formatted =
                        format_commit_time(&commit.time, self.now_ms, self.labels.now.as_ref());
                    div()
                        .flex_none()
                        .min_w(px(30.))
                        .text_right()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .text_color(look.faint)
                        .child(formatted)
                        .into_any_element()
                };

                let st_hv = state.clone();
                let st_cl = state.clone();
                let cid_hv = commit.id.clone();
                let cid_cl = commit.id.clone();
                let on_open = self.on_open_change.clone();
                let cur_open = open_id.clone();

                // Row content (dimmed separately from marker when another commit is open)
                let content = div()
                    .flex_1()
                    .min_w_0()
                    .when(is_dim, |d| d.opacity(0.4))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(msg_el)
                    .when_some(tag_el, |d, el| d.child(el))
                    .when(is_merge, |d| d.child(icon_chevron(look.muted, is_expanded)))
                    .when_some(kind_el, |d, el| d.child(el))
                    .child(time_el);

                let row = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("row-{}", commit.id),
                    )))
                    .role(Role::Button)
                    .aria_label(commit.message.clone())
                    .test_support()
                    .relative()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .rounded(px(8.))
                    .when(is_hov && !commit.pending, |d| d.bg(look.hover))
                    .flex()
                    .items_center()
                    .when(!commit.pending, |d| d.cursor(CursorStyle::PointingHand))
                    .on_hover(move |h, _, cx| {
                        st_hv.update(cx, |s, cx| {
                            let next = if *h {
                                Some(cid_hv.clone())
                            } else if s.hovered_row.as_ref() == Some(&cid_hv) {
                                None
                            } else {
                                s.hovered_row.clone()
                            };
                            if s.hovered_row != next {
                                s.hovered_row = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(!commit.pending, |d| {
                        d.on_click(move |_, window, cx| {
                            if is_merge {
                                st_cl.update(cx, |s, cx| {
                                    if s.expanded_merges.contains(&cid_cl) {
                                        s.expanded_merges.remove(&cid_cl);
                                    } else {
                                        s.expanded_merges.insert(cid_cl.clone());
                                    }
                                    cx.notify();
                                });
                            } else {
                                let next = if cur_open.as_ref() == Some(&cid_cl) {
                                    None
                                } else {
                                    Some(cid_cl.clone())
                                };
                                st_cl.update(cx, |s, cx| {
                                    s.open_id = next.clone();
                                    cx.notify();
                                });
                                if let Some(cb) = &on_open {
                                    cb(next, window, cx);
                                }
                            }
                        })
                    })
                    .when_some(top_spine, |d, sc| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(16.25))
                                .top_0()
                                .h(px(16.))
                                .w(px(1.5))
                                .bg(sc),
                        )
                    })
                    .when_some(bot_spine, |d, sc| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(16.25))
                                .top(px(16.))
                                .bottom_0()
                                .w(px(1.5))
                                .bg(sc),
                        )
                    })
                    .child(div().flex_none().mr(px(14.)).child(marker_el))
                    .child(content);

                card = card.child(row);

                // Non-merge commit details
                if is_open {
                    let detail_spine = if has_next || self.has_more {
                        Some(if commit.pending || next_pending {
                            look.line
                        } else {
                            look.accent
                        })
                    } else {
                        None
                    };
                    let dctx = DetailsCtx {
                        root_id: &self.id,
                        state: &state,
                        look: &look,
                        font_mono: &theme.font_mono,
                        tnum_font: &tnum_font,
                        now_ms: self.now_ms,
                        now_label: self.labels.now.as_ref(),
                        copied_id: copied_id.as_ref(),
                        on_copy: &self.on_copy,
                        nested: false,
                        spine_color: detail_spine,
                        sub_spine: false,
                    };
                    card = card.child(render_commit_details(commit, &dctx));
                }

                // Expanded merge commit: top bend + sub-commit rows + bottom bend
                if is_expanded {
                    let continue_main = has_next || self.has_more;
                    card = card.child(merge_bend(true, continue_main, look.accent));

                    for sub in &commit.commits {
                        let sub_open = open_id.as_ref() == Some(&sub.id);
                        let sub_hov = hovered_row.as_ref() == Some(&sub.id);
                        let sub_dim = any_open && !sub_open;

                        let sub_msg_ctx = MessageCtx {
                            root_id: &self.id,
                            commit_id: &sub.id,
                            refs: &self.refs,
                            hovered_ref: &hovered_ref,
                            state: &state,
                            look: &look,
                            font_mono: &theme.font_mono,
                            compact: true,
                        };
                        let sub_msg = render_message_inline(sub.message.as_ref(), &sub_msg_ctx);
                        let sub_kind = sub
                            .kind
                            .as_deref()
                            .and_then(|k| resolve_kind_badge(k, &self.kinds, &look))
                            .map(|(lbl, fg, bg)| {
                                div()
                                    .flex_none()
                                    .h(px(17.))
                                    .px(px(5.))
                                    .rounded(px(4.))
                                    .bg(bg)
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(lbl)
                            });
                        let sub_time =
                            format_commit_time(&sub.time, self.now_ms, self.labels.now.as_ref());

                        let st_shv = state.clone();
                        let st_scl = state.clone();
                        let sid_hv = sub.id.clone();
                        let sid_cl = sub.id.clone();
                        let on_open_sub = self.on_open_change.clone();
                        let cur_open_sub = open_id.clone();

                        let sub_row = div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("sub-{}", sub.id),
                            )))
                            .role(Role::Button)
                            .aria_label(sub.message.clone())
                            .test_support()
                            .relative()
                            .w_full()
                            .h(SUB_ROW_HEIGHT)
                            .pl(px(26.5))
                            .pr(px(8.))
                            .rounded(px(7.))
                            .when(sub_hov, |d| d.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_shv.update(cx, |s, cx| {
                                    let next = if *h {
                                        Some(sid_hv.clone())
                                    } else if s.hovered_row.as_ref() == Some(&sid_hv) {
                                        None
                                    } else {
                                        s.hovered_row.clone()
                                    };
                                    if s.hovered_row != next {
                                        s.hovered_row = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let next = if cur_open_sub.as_ref() == Some(&sid_cl) {
                                    None
                                } else {
                                    Some(sid_cl.clone())
                                };
                                st_scl.update(cx, |s, cx| {
                                    s.open_id = next.clone();
                                    cx.notify();
                                });
                                if let Some(cb) = &on_open_sub {
                                    cb(next, window, cx);
                                }
                            })
                            .when(continue_main, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left(px(16.25))
                                        .top_0()
                                        .bottom_0()
                                        .w(px(1.5))
                                        .bg(look.accent),
                                )
                            })
                            .child(
                                div()
                                    .absolute()
                                    .left(px(28.25))
                                    .top_0()
                                    .bottom_0()
                                    .w(px(1.5))
                                    .bg(look.accent),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(5.))
                                    .h(px(5.))
                                    .rounded_full()
                                    .bg(look.accent),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .when(sub_dim, |d| d.opacity(0.4))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(sub_msg)
                                    .when_some(sub_kind, |d, el| d.child(el))
                                    .child(
                                        div()
                                            .flex_none()
                                            .min_w(px(30.))
                                            .text_right()
                                            .font(tnum_font.clone())
                                            .text_size(px(11.5))
                                            .text_color(look.faint)
                                            .child(sub_time),
                                    ),
                            );

                        card = card.child(sub_row);

                        if sub_open {
                            let dctx = DetailsCtx {
                                root_id: &self.id,
                                state: &state,
                                look: &look,
                                font_mono: &theme.font_mono,
                                tnum_font: &tnum_font,
                                now_ms: self.now_ms,
                                now_label: self.labels.now.as_ref(),
                                copied_id: copied_id.as_ref(),
                                on_copy: &self.on_copy,
                                nested: true,
                                spine_color: continue_main.then_some(look.accent),
                                sub_spine: true,
                            };
                            card = card.child(render_commit_details(sub, &dctx));
                        }
                    }

                    card = card.child(merge_bend(false, continue_main, look.accent));
                }
            }

            // `has_more` fading spine extension (14px past last commit)
            if self.has_more {
                let last_pending = self.commits.last().is_some_and(|c| c.pending);
                let tail_col = if last_pending { look.line } else { look.accent };
                let tail_grad = linear_gradient(
                    180.,
                    linear_color_stop(tail_col, 0.),
                    linear_color_stop(Hsla::transparent_black(), 1.),
                );
                card = card.child(
                    div().relative().w_full().h(px(14.)).child(
                        div()
                            .absolute()
                            .left(px(16.25))
                            .top_0()
                            .h(px(14.))
                            .w(px(1.5))
                            .bg(tail_grad),
                    ),
                );
            }
        }

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.labels.title)
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(16.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(head)
            .child(card)
    }
}
