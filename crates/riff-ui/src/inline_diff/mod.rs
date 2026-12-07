//! riff-uiux `InlineDiff`: AI edits to prose shown inline with struck and added
//! words that can be accepted or rejected one by one via click, popover, toolbar
//! arrows, keyboard shortcuts, and undo.

mod style;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    HighlightStyle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, StrikethroughStyle, Styled as _, StyledText,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::paint::tabular_figures;
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

const PROSE_SIZE: Pixels = px(15.);
const PROSE_LINE_H: Pixels = px(24.75);
const CHIP_H: Pixels = px(20.);
const DEFAULT_POP_W: Pixels = px(188.);
const DEFAULT_POP_H: Pixels = px(34.);
const LCS_CELL_LIMIT: u64 = 4_000_000;

pub type TextHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// One segment in an [`InlineDiff`] sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffSegment {
    Equal {
        text: SharedString,
    },
    Change {
        remove: SharedString,
        insert: SharedString,
    },
}

impl DiffSegment {
    pub fn equal(text: impl Into<SharedString>) -> Self {
        Self::Equal { text: text.into() }
    }

    pub fn change(remove: impl Into<SharedString>, insert: impl Into<SharedString>) -> Self {
        Self::Change {
            remove: remove.into(),
            insert: insert.into(),
        }
    }
}

/// Resolution of a single [`DiffSegment::Change`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffDecision {
    Accepted,
    Rejected,
}

/// Deterministic state overrides for stories and snapshot tests.
#[derive(Clone, Debug, Default)]
pub struct InlineDiffPin {
    pub active: Option<usize>,
    pub accept_all: bool,
    pub reject_all: bool,
    pub decisions: Vec<(usize, DiffDecision)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op<'a> {
    Equal(&'a str),
    Delete(&'a str),
    Insert(&'a str),
}

fn is_word_grapheme(g: &str) -> bool {
    g.chars().next().is_some_and(|c| {
        c.is_alphabetic() || c.is_numeric() || c == '_' || c == '\'' || c == '\u{2019}'
    })
}

fn is_ws_grapheme(g: &str) -> bool {
    !g.is_empty() && g.chars().all(char::is_whitespace)
}

fn tokenize(text: &str) -> Vec<&str> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Ws,
        Word,
        Other,
    }

    let mut tokens = Vec::new();
    let mut run_start = 0usize;
    let mut run_kind: Option<Kind> = None;

    for (idx, g) in text.grapheme_indices(true) {
        let kind = if is_ws_grapheme(g) {
            Kind::Ws
        } else if is_word_grapheme(g) {
            Kind::Word
        } else {
            Kind::Other
        };
        match (run_kind, kind) {
            (Some(Kind::Ws), Kind::Ws) | (Some(Kind::Word), Kind::Word) => {}
            (Some(_), _) => {
                tokens.push(&text[run_start..idx]);
                run_start = idx;
                run_kind = Some(kind);
            }
            (None, _) => {
                run_start = idx;
                run_kind = Some(kind);
            }
        }
    }
    if run_kind.is_some() {
        tokens.push(&text[run_start..]);
    }
    tokens
}

fn myers_diff<'a>(ma: &[&'a str], mb: &[&'a str]) -> Vec<Op<'a>> {
    let n = ma.len();
    let m = mb.len();
    let max_d = (n + m).min(4096);
    let offset = max_d as isize;
    let mut v = vec![0isize; 2 * max_d + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = None;

    for d in 0..=max_d {
        trace.push(v.clone());
        let di = d as isize;
        let mut k = -di;
        while k <= di {
            let ki = (k + offset) as usize;
            let mut x = if k == -di || (k != di && v[ki - 1] < v[ki + 1]) {
                v[ki + 1]
            } else {
                v[ki - 1] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && ma[x as usize] == mb[y as usize] {
                x += 1;
                y += 1;
            }
            v[ki] = x;
            if x as usize >= n && y as usize >= m {
                found = Some(d);
                break;
            }
            k += 2;
        }
        if found.is_some() {
            break;
        }
    }

    let Some(end_d) = found else {
        let mut ops = Vec::with_capacity(n + m);
        ops.extend(ma.iter().copied().map(Op::Delete));
        ops.extend(mb.iter().copied().map(Op::Insert));
        return ops;
    };

    let mut ops = Vec::new();
    let mut x = n as isize;
    let mut y = m as isize;
    for d in (0..=end_d).rev() {
        if d == 0 {
            while x > 0 && y > 0 {
                ops.push(Op::Equal(ma[(x - 1) as usize]));
                x -= 1;
                y -= 1;
            }
            break;
        }
        let prev_v = &trace[d];
        let di = d as isize;
        let k = x - y;
        let ki = (k + offset) as usize;
        let prev_k = if k == -di || (k != di && prev_v[ki - 1] < prev_v[ki + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = prev_v[(prev_k + offset) as usize];
        let prev_y = prev_x - prev_k;

        while x > prev_x && y > prev_y {
            ops.push(Op::Equal(ma[(x - 1) as usize]));
            x -= 1;
            y -= 1;
        }
        if x == prev_x {
            ops.push(Op::Insert(mb[(y - 1) as usize]));
        } else {
            ops.push(Op::Delete(ma[(x - 1) as usize]));
        }
        x = prev_x;
        y = prev_y;
    }
    ops.reverse();
    ops
}

fn lcs_diff<'a>(ma: &[&'a str], mb: &[&'a str]) -> Vec<Op<'a>> {
    let n = ma.len();
    let m = mb.len();
    let cols = m + 1;
    let mut dp = vec![0u32; (n + 1) * cols];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * cols + j] = if ma[i] == mb[j] {
                dp[(i + 1) * cols + j + 1] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + j + 1])
            };
        }
    }

    let mut ops = Vec::with_capacity(n + m);
    let mut i = 0;
    let mut j = 0;
    while i < n && j < m {
        if ma[i] == mb[j] {
            ops.push(Op::Equal(ma[i]));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * cols + j] >= dp[i * cols + j + 1] {
            ops.push(Op::Delete(ma[i]));
            i += 1;
        } else {
            ops.push(Op::Insert(mb[j]));
            j += 1;
        }
    }
    while i < n {
        ops.push(Op::Delete(ma[i]));
        i += 1;
    }
    while j < m {
        ops.push(Op::Insert(mb[j]));
        j += 1;
    }
    ops
}

fn shift_isolated_leading_ws<'a>(ops: &mut [Op<'a>]) {
    let len = ops.len();
    let mut i = 0;
    while i < len {
        let is_del = matches!(ops[i], Op::Delete(_));
        let is_ins = matches!(ops[i], Op::Insert(_));
        if !is_del && !is_ins {
            i += 1;
            continue;
        }
        let start = i;
        let mut has_del = false;
        let mut has_ins = false;
        while i < len && !matches!(ops[i], Op::Equal(_)) {
            match ops[i] {
                Op::Delete(_) => has_del = true,
                Op::Insert(_) => has_ins = true,
                Op::Equal(_) => {}
            }
            i += 1;
        }
        let end = i;
        if has_del == has_ins || end >= len {
            continue;
        }
        let first_tok = match ops[start] {
            Op::Delete(t) | Op::Insert(t) => t,
            Op::Equal(_) => continue,
        };
        if !is_ws_grapheme(first_tok) {
            continue;
        }
        if let Op::Equal(next_tok) = ops[end]
            && next_tok == first_tok
        {
            let shifted = ops[start];
            ops[start..end].rotate_left(1);
            ops[end - 1] = shifted;
            ops[start..=end].rotate_right(1);
        }
    }
}

enum RawSeg {
    Equal(String),
    Change { remove: String, insert: String },
}

fn shared_ws_prefix(a: &str, b: &str) -> usize {
    let mut len = 0;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca == cb && ca.is_whitespace() {
            len += ca.len_utf8();
        } else {
            break;
        }
    }
    len
}

fn shared_ws_suffix(a: &str, b: &str) -> usize {
    let mut len = 0;
    for (ca, cb) in a.chars().rev().zip(b.chars().rev()) {
        if ca == cb && ca.is_whitespace() {
            len += ca.len_utf8();
        } else {
            break;
        }
    }
    len
}

/// Computes word-level inline diff segments matching `inline-diff.tsx`'s `diffWords`.
pub fn diff_words(original: &str, suggested: &str) -> Vec<DiffSegment> {
    if original == suggested {
        return if original.is_empty() {
            Vec::new()
        } else {
            vec![DiffSegment::equal(original.to_owned())]
        };
    }

    let a = tokenize(original);
    let b = tokenize(suggested);

    let mut start = 0;
    while start < a.len() && start < b.len() && a[start] == b[start] {
        start += 1;
    }
    let mut end_a = a.len();
    let mut end_b = b.len();
    while end_a > start && end_b > start && a[end_a - 1] == b[end_b - 1] {
        end_a -= 1;
        end_b -= 1;
    }

    let ma = &a[start..end_a];
    let mb = &b[start..end_b];

    let mut ops = Vec::with_capacity(a.len() + b.len());
    ops.extend(a[..start].iter().copied().map(Op::Equal));
    if ma.is_empty() {
        ops.extend(mb.iter().copied().map(Op::Insert));
    } else if mb.is_empty() {
        ops.extend(ma.iter().copied().map(Op::Delete));
    } else if (ma.len() as u64).saturating_mul(mb.len() as u64) <= LCS_CELL_LIMIT {
        ops.extend(lcs_diff(ma, mb));
    } else {
        ops.extend(myers_diff(ma, mb));
    }
    ops.extend(a[end_a..].iter().copied().map(Op::Equal));

    shift_isolated_leading_ws(&mut ops);

    // Coalesce consecutive equal / change ops.
    let mut coalesced: Vec<RawSeg> = Vec::new();
    for op in ops {
        match op {
            Op::Equal(t) => match coalesced.last_mut() {
                Some(RawSeg::Equal(prev)) => prev.push_str(t),
                _ => coalesced.push(RawSeg::Equal(t.to_owned())),
            },
            Op::Delete(t) => match coalesced.last_mut() {
                Some(RawSeg::Change { remove, .. }) => remove.push_str(t),
                _ => coalesced.push(RawSeg::Change {
                    remove: t.to_owned(),
                    insert: String::new(),
                }),
            },
            Op::Insert(t) => match coalesced.last_mut() {
                Some(RawSeg::Change { insert, .. }) => insert.push_str(t),
                _ => coalesced.push(RawSeg::Change {
                    remove: String::new(),
                    insert: t.to_owned(),
                }),
            },
        }
    }

    // Merge change + whitespace-only equal + change into a single change.
    let mut merged: Vec<RawSeg> = Vec::with_capacity(coalesced.len());
    let mut idx = 0;
    while idx < coalesced.len() {
        let is_bridge = matches!(merged.last(), Some(RawSeg::Change { .. }))
            && idx + 1 < coalesced.len()
            && matches!(&coalesced[idx], RawSeg::Equal(ws) if is_ws_grapheme(ws))
            && matches!(coalesced[idx + 1], RawSeg::Change { .. });
        if is_bridge {
            let ws = match &coalesced[idx] {
                RawSeg::Equal(s) => s.as_str(),
                _ => "",
            };
            let (next_rem, next_ins) = match &coalesced[idx + 1] {
                RawSeg::Change { remove, insert } => (remove.as_str(), insert.as_str()),
                _ => ("", ""),
            };
            if let Some(RawSeg::Change { remove, insert }) = merged.last_mut() {
                remove.push_str(ws);
                remove.push_str(next_rem);
                insert.push_str(ws);
                insert.push_str(next_ins);
            }
            idx += 2;
        } else {
            let seg = match &coalesced[idx] {
                RawSeg::Equal(s) => RawSeg::Equal(s.clone()),
                RawSeg::Change { remove, insert } => RawSeg::Change {
                    remove: remove.clone(),
                    insert: insert.clone(),
                },
            };
            merged.push(seg);
            idx += 1;
        }
    }

    // Strip shared leading/trailing whitespace on replacement changes.
    let mut final_raw: Vec<RawSeg> = Vec::with_capacity(merged.len());
    let push_equal = |out: &mut Vec<RawSeg>, text: &str| {
        if text.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(RawSeg::Equal(prev)) => prev.push_str(text),
            _ => out.push(RawSeg::Equal(text.to_owned())),
        }
    };

    for seg in merged {
        match seg {
            RawSeg::Equal(s) => push_equal(&mut final_raw, &s),
            RawSeg::Change { remove, insert } => {
                if !remove.is_empty() && !insert.is_empty() {
                    let lead = shared_ws_prefix(&remove, &insert);
                    let rem_mid = &remove[lead..];
                    let ins_mid = &insert[lead..];
                    let trail = shared_ws_suffix(rem_mid, ins_mid);
                    let rem_core = &rem_mid[..rem_mid.len() - trail];
                    let ins_core = &ins_mid[..ins_mid.len() - trail];
                    push_equal(&mut final_raw, &remove[..lead]);
                    if !rem_core.is_empty() || !ins_core.is_empty() {
                        final_raw.push(RawSeg::Change {
                            remove: rem_core.to_owned(),
                            insert: ins_core.to_owned(),
                        });
                    }
                    push_equal(&mut final_raw, &rem_mid[rem_mid.len() - trail..]);
                } else if !remove.is_empty() || !insert.is_empty() {
                    final_raw.push(RawSeg::Change { remove, insert });
                }
            }
        }
    }

    final_raw
        .into_iter()
        .map(|s| match s {
            RawSeg::Equal(text) => DiffSegment::Equal { text: text.into() },
            RawSeg::Change { remove, insert } => DiffSegment::Change {
                remove: remove.into(),
                insert: insert.into(),
            },
        })
        .collect()
}

/// Builds the current document text: accepted changes use `insert`; pending or
/// rejected changes keep `remove`.
pub fn build_result_text(
    segments: &[DiffSegment],
    decisions: &BTreeMap<usize, DiffDecision>,
) -> String {
    let mut out = String::new();
    for (idx, seg) in segments.iter().enumerate() {
        match seg {
            DiffSegment::Equal { text } => out.push_str(text.as_ref()),
            DiffSegment::Change { remove, insert } => match decisions.get(&idx) {
                Some(DiffDecision::Accepted) => out.push_str(insert.as_ref()),
                Some(DiffDecision::Rejected) | None => out.push_str(remove.as_ref()),
            },
        }
    }
    out
}

fn pending_indices(
    segments: &[DiffSegment],
    decisions: &BTreeMap<usize, DiffDecision>,
) -> Vec<usize> {
    segments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            (matches!(s, DiffSegment::Change { .. }) && !decisions.contains_key(&i)).then_some(i)
        })
        .collect()
}

fn change_indices(segments: &[DiffSegment]) -> Vec<usize> {
    segments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| matches!(s, DiffSegment::Change { .. }).then_some(i))
        .collect()
}

fn split_flow_pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    // Preserve any leading whitespace as its own piece.
    while i < len {
        let ch = text[i..].chars().next().unwrap_or(' ');
        if ch.is_whitespace() && ch != '\n' {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    if i > 0 {
        out.push(&text[..i]);
    }

    while i < len {
        let start = i;
        while i < len {
            let ch = text[i..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() {
                break;
            }
            i += ch.len_utf8();
        }
        while i < len {
            let ch = text[i..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() && ch != '\n' {
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        if i > start {
            out.push(&text[start..i]);
        } else if i < len {
            let ch = text[i..].chars().next().unwrap_or('\n');
            i += ch.len_utf8();
        }
    }
    out
}

fn split_chip_outer_ws(text: &str) -> (&str, &str, &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return ("", text, "");
    }
    let lead_end = text
        .find(|c: char| !c.is_whitespace())
        .unwrap_or(text.len());
    let trail_start = text
        .rfind(|c: char| !c.is_whitespace())
        .map(|idx| idx + text[idx..].chars().next().map_or(0, char::len_utf8))
        .unwrap_or(lead_end);
    (
        &text[..lead_end],
        &text[lead_end..trail_start],
        &text[trail_start..],
    )
}

struct InlineDiffState {
    focus_handle: FocusHandle,
    last_segments: Vec<DiffSegment>,
    decisions: BTreeMap<usize, DiffDecision>,
    history: Vec<Vec<usize>>,
    active: Option<usize>,
    hovered: Option<usize>,
    card_bounds: Option<Bounds<Pixels>>,
    anchor_bounds: BTreeMap<usize, Bounds<Pixels>>,
    pop_size: Size<Pixels>,
    pin_applied: bool,
}

impl InlineDiffState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            last_segments: Vec::new(),
            decisions: BTreeMap::new(),
            history: Vec::new(),
            active: None,
            hovered: None,
            card_bounds: None,
            anchor_bounds: BTreeMap::new(),
            pop_size: size(DEFAULT_POP_W, DEFAULT_POP_H),
            pin_applied: false,
        }
    }

    fn sync_segments(&mut self, segments: &[DiffSegment], pin: Option<&InlineDiffPin>) {
        if self.last_segments != segments {
            self.last_segments = segments.to_vec();
            self.decisions.clear();
            self.history.clear();
            self.active = None;
            self.hovered = None;
            self.anchor_bounds.clear();
            self.pin_applied = false;
        }
        if !self.pin_applied
            && let Some(p) = pin
        {
            self.pin_applied = true;
            let changes = change_indices(segments);
            if p.accept_all {
                for &seg_idx in &changes {
                    self.decisions.insert(seg_idx, DiffDecision::Accepted);
                }
                if !changes.is_empty() {
                    self.history.push(changes);
                }
                self.active = None;
            } else if p.reject_all {
                for &seg_idx in &changes {
                    self.decisions.insert(seg_idx, DiffDecision::Rejected);
                }
                if !changes.is_empty() {
                    self.history.push(changes);
                }
                self.active = None;
            } else {
                for &(ord, dec) in &p.decisions {
                    if let Some(&seg_idx) = changes.get(ord) {
                        self.decisions.insert(seg_idx, dec);
                        self.history.push(vec![seg_idx]);
                    }
                }
                if let Some(ord) = p.active
                    && let Some(&seg_idx) = changes.get(ord)
                    && !self.decisions.contains_key(&seg_idx)
                {
                    self.active = Some(seg_idx);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn decide(
        &mut self,
        seg_idx: usize,
        choice: DiffDecision,
        advance_active: bool,
        on_change: Option<&TextHandler>,
        on_done: Option<&TextHandler>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(
            self.last_segments.get(seg_idx),
            Some(DiffSegment::Change { .. })
        ) || self.decisions.contains_key(&seg_idx)
        {
            return;
        }
        let was_done = pending_indices(&self.last_segments, &self.decisions).is_empty();
        let before_pending = pending_indices(&self.last_segments, &self.decisions);
        let old_pos = before_pending.iter().position(|&i| i == seg_idx);

        self.decisions.insert(seg_idx, choice);
        self.history.push(vec![seg_idx]);
        self.hovered = None;

        let after_pending = pending_indices(&self.last_segments, &self.decisions);
        if advance_active && !after_pending.is_empty() {
            let next_pos = old_pos
                .map(|p| if p < after_pending.len() { p } else { 0 })
                .unwrap_or(0);
            self.active = Some(after_pending[next_pos]);
        } else {
            self.active = None;
        }

        let text = build_result_text(&self.last_segments, &self.decisions);
        if let Some(cb) = on_change {
            cb(&text, window, cx);
        }
        if !was_done
            && after_pending.is_empty()
            && let Some(cb) = on_done
        {
            cb(&text, window, cx);
        }
        cx.notify();
    }

    fn decide_all(
        &mut self,
        choice: DiffDecision,
        on_change: Option<&TextHandler>,
        on_done: Option<&TextHandler>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let batch = pending_indices(&self.last_segments, &self.decisions);
        if batch.is_empty() {
            return;
        }
        for &seg_idx in &batch {
            self.decisions.insert(seg_idx, choice);
        }
        self.history.push(batch);
        self.active = None;
        self.hovered = None;

        let text = build_result_text(&self.last_segments, &self.decisions);
        if let Some(cb) = on_change {
            cb(&text, window, cx);
        }
        if let Some(cb) = on_done {
            cb(&text, window, cx);
        }
        cx.notify();
    }

    fn undo(
        &mut self,
        on_change: Option<&TextHandler>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(batch) = self.history.pop() else {
            return;
        };
        for seg_idx in batch {
            self.decisions.remove(&seg_idx);
        }
        self.active = None;
        self.hovered = None;
        let text = build_result_text(&self.last_segments, &self.decisions);
        if let Some(cb) = on_change {
            cb(&text, window, cx);
        }
        cx.notify();
    }

    fn step_active(&mut self, forward: bool, cx: &mut Context<Self>) {
        let pending = pending_indices(&self.last_segments, &self.decisions);
        if pending.is_empty() {
            self.active = None;
            return;
        }
        let next = match self
            .active
            .and_then(|cur| pending.iter().position(|&i| i == cur))
        {
            Some(pos) => {
                if forward {
                    pending[(pos + 1) % pending.len()]
                } else {
                    pending[(pos + pending.len() - 1) % pending.len()]
                }
            }
            None => {
                if forward {
                    pending[0]
                } else {
                    pending[pending.len() - 1]
                }
            }
        };
        self.active = Some(next);
        cx.notify();
    }
}

/// Inline prose diff tray matching riff-uiux `InlineDiff`.
#[derive(IntoElement)]
pub struct InlineDiff {
    id: ElementId,
    original: SharedString,
    suggested: SharedString,
    changes: Option<Vec<DiffSegment>>,
    label: Option<SharedString>,
    width: Option<Pixels>,
    on_change: Option<TextHandler>,
    on_done: Option<TextHandler>,
    pin: Option<InlineDiffPin>,
}

impl InlineDiff {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            original: SharedString::default(),
            suggested: SharedString::default(),
            changes: None,
            label: None,
            width: None,
            on_change: None,
            on_done: None,
            pin: None,
        }
    }

    pub fn original(mut self, original: impl Into<SharedString>) -> Self {
        self.original = original.into();
        self
    }

    pub fn suggested(mut self, suggested: impl Into<SharedString>) -> Self {
        self.suggested = suggested.into();
        self
    }

    pub fn changes(mut self, changes: impl IntoIterator<Item = DiffSegment>) -> Self {
        self.changes = Some(changes.into_iter().collect());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let s = label.into();
        self.label = (!s.is_empty()).then_some(s);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_done(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_done = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: InlineDiffPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

struct ChangePieceRender<'a> {
    root_id: &'a ElementId,
    seg_idx: usize,
    ordinal: usize,
    is_del: bool,
    piece_idx: usize,
    piece_count: usize,
    piece: &'a str,
    bg: Hsla,
    fg: Hsla,
    strike: Hsla,
    focus_ring: Option<Hsla>,
    state: Entity<InlineDiffState>,
    focus_handle: FocusHandle,
    attach_test_label: bool,
    record_anchor: bool,
}

fn render_change_piece(cfg: ChangePieceRender<'_>) -> AnyElement {
    let is_first = cfg.piece_idx == 0;
    let is_last = cfg.piece_idx + 1 == cfg.piece_count;
    let piece_id = ElementId::from((
        cfg.root_id.clone(),
        format!(
            "chg-{}-{}-{}",
            cfg.seg_idx,
            if cfg.is_del { "d" } else { "i" },
            cfg.piece_idx
        ),
    ));

    let text_el: AnyElement = if cfg.is_del {
        let text = cfg.piece.to_owned();
        let len = text.len();
        StyledText::new(text)
            .with_highlights(vec![(
                0..len,
                HighlightStyle {
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(cfg.strike),
                    }),
                    ..Default::default()
                },
            )])
            .into_any_element()
    } else {
        cfg.piece.to_owned().into_any_element()
    };

    let st_hover = cfg.state.clone();
    let st_click = cfg.state.clone();
    let fh_click = cfg.focus_handle;
    let seg_idx = cfg.seg_idx;

    let mut chip = div()
        .relative()
        .h(CHIP_H)
        .py(px(1.))
        .when(is_first, |d| d.pl(px(2.)).rounded_l(px(4.)))
        .when(is_last, |d| d.pr(px(2.)).rounded_r(px(4.)))
        .bg(cfg.bg)
        .when_some(cfg.focus_ring, |d, ring| d.border_1().border_color(ring))
        .flex()
        .items_center()
        .text_size(PROSE_SIZE)
        .line_height(px(18.))
        .text_color(cfg.fg)
        .whitespace_nowrap()
        .child(text_el);

    if cfg.record_anchor {
        let st_anchor = cfg.state;
        let anchor_probe = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                if bounds.size.width > px(0.) {
                    let changed = st_anchor
                        .read(cx)
                        .anchor_bounds
                        .get(&seg_idx)
                        .map(|prev| {
                            (f32::from(prev.origin.x) - f32::from(bounds.origin.x)).abs() > 0.5
                                || (f32::from(prev.origin.y) - f32::from(bounds.origin.y)).abs()
                                    > 0.5
                                || (f32::from(prev.size.width) - f32::from(bounds.size.width)).abs()
                                    > 0.5
                        })
                        .unwrap_or(true);
                    if changed {
                        let st = st_anchor.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.anchor_bounds.insert(seg_idx, bounds);
                                if s.active == Some(seg_idx) {
                                    cx.notify();
                                }
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();
        chip = chip.child(div().absolute().inset_0().child(anchor_probe));
    }

    let wrapper = div()
        .id(piece_id)
        .h(PROSE_LINE_H)
        .flex()
        .items_center()
        .cursor(CursorStyle::PointingHand)
        .on_hover(move |hovered, _, cx| {
            st_hover.update(cx, |s, cx| {
                if *hovered {
                    if s.hovered != Some(seg_idx) {
                        s.hovered = Some(seg_idx);
                        cx.notify();
                    }
                } else if s.hovered == Some(seg_idx) {
                    s.hovered = None;
                    cx.notify();
                }
            });
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            fh_click.focus(window, cx);
            st_click.update(cx, |s, cx| {
                s.active = if s.active == Some(seg_idx) {
                    None
                } else {
                    Some(seg_idx)
                };
                cx.notify();
            });
        })
        .child(chip);

    if cfg.attach_test_label {
        wrapper
            .role(Role::Button)
            .aria_label(format!("Suggestion {}", cfg.ordinal + 1))
            .test_support()
            .into_any_element()
    } else {
        wrapper.into_any_element()
    }
}

fn plain_text_pieces(text: &str, color: Hsla) -> Vec<AnyElement> {
    split_flow_pieces(text)
        .into_iter()
        .map(|piece| {
            div()
                .h(PROSE_LINE_H)
                .flex()
                .items_center()
                .text_size(PROSE_SIZE)
                .line_height(PROSE_LINE_H)
                .text_color(color)
                .whitespace_nowrap()
                .child(piece.to_owned())
                .into_any_element()
        })
        .collect()
}

impl RenderOnce for InlineDiff {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let segments = self
            .changes
            .clone()
            .unwrap_or_else(|| diff_words(self.original.as_ref(), self.suggested.as_ref()));

        let state: Entity<InlineDiffState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                InlineDiffState::new(cx)
            });

        let pin_ref = self.pin.as_ref();
        state.update(cx, |s, _| {
            s.sync_segments(&segments, pin_ref);
        });

        let (
            focus_handle,
            decisions,
            can_undo,
            active,
            hovered,
            card_bounds,
            anchor_bounds,
            pop_size,
        ) = {
            let s = state.read(cx);
            (
                s.focus_handle.clone(),
                s.decisions.clone(),
                !s.history.is_empty(),
                s.active,
                s.hovered,
                s.card_bounds,
                s.anchor_bounds.clone(),
                s.pop_size,
            )
        };

        let root_focused = focus_handle.is_focused(window);
        let measured_w = self
            .width
            .or_else(|| card_bounds.map(|b| b.size.width))
            .unwrap_or(px(520.));
        let narrow = measured_w <= NARROW_BP;

        let pending = pending_indices(&segments, &decisions);
        let all_done = pending.is_empty();
        let pending_count = pending.len();

        let mut tnum_semi = font(theme.font_family.clone());
        tnum_semi.features = tabular_figures();
        tnum_semi.weight = FontWeight::SEMIBOLD;

        // Optional label above card on gray tray
        let label_el = self.label.clone().map(|text| {
            div()
                .w_full()
                .pt(px(6.))
                .px(px(8.))
                .pb(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon_sparkles(look.muted))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(text),
                )
        });

        // Card toolbar (ui-df__head)
        let toolbar: AnyElement = if all_done {
            let undo_btn = can_undo.then(|| {
                let st_u = state.clone();
                let fh_u = focus_handle.clone();
                let on_c = self.on_change.clone();
                let soft = look.soft;
                div()
                    .id(ElementId::from((self.id.clone(), "undo")))
                    .role(Role::Button)
                    .aria_label("Undo")
                    .test_support()
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .bg(look.bg)
                    .border_1()
                    .border_color(look.line)
                    .hover(move |s| s.bg(soft))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_u.focus(window, cx);
                        st_u.update(cx, |s, cx| s.undo(on_c.as_ref(), window, cx));
                    })
                    .child(icon_undo(look.ink))
                    .child("Undo")
            });

            div()
                .w_full()
                .min_h(px(50.))
                .pt(px(10.))
                .pr(px(10.))
                .pb(px(10.))
                .pl(px(16.))
                .rounded_t(px(16.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(icon_check_circle(look.ok))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("All changes reviewed"),
                        ),
                )
                .when_some(undo_btn, |d, btn| d.child(btn))
                .into_any_element()
        } else {
            let count_pill = div()
                .min_w(px(20.))
                .h(px(20.))
                .px(px(6.))
                .rounded_full()
                .bg(look.add)
                .flex()
                .items_center()
                .justify_center()
                .font(tnum_semi)
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(look.add_ink)
                .child(pending_count.to_string());

            let count_word = (!narrow).then(|| {
                let word = if pending_count == 1 {
                    "suggestion"
                } else {
                    "suggestions"
                };
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(word)
            });

            let nav_arrows = (!narrow).then(|| {
                let st_prev = state.clone();
                let fh_prev = focus_handle.clone();
                let st_next = state.clone();
                let fh_next = focus_handle.clone();
                let soft_p = look.soft;
                let soft_n = look.soft;
                let ink_p = look.ink;
                let ink_n = look.ink;

                div()
                    .id(ElementId::from((self.id.clone(), "nav-arrows")))
                    .role(Role::Group)
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "prev")))
                            .role(Role::Button)
                            .aria_label("Previous suggestion")
                            .test_support()
                            .w(px(28.))
                            .h(px(30.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_color(look.muted)
                            .hover(move |s| s.bg(soft_p).text_color(ink_p))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_prev.focus(window, cx);
                                st_prev.update(cx, |s, cx| s.step_active(false, cx));
                            })
                            .child(icon_chevron_left(look.muted)),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "next")))
                            .role(Role::Button)
                            .aria_label("Next suggestion")
                            .test_support()
                            .w(px(28.))
                            .h(px(30.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_color(look.muted)
                            .hover(move |s| s.bg(soft_n).text_color(ink_n))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_next.focus(window, cx);
                                st_next.update(cx, |s, cx| s.step_active(true, cx));
                            })
                            .child(icon_chevron_right(look.muted)),
                    )
            });

            let st_rej = state.clone();
            let fh_rej = focus_handle.clone();
            let on_c_rej = self.on_change.clone();
            let on_d_rej = self.on_done.clone();
            let soft_rej = look.soft;

            let reject_all_btn = div()
                .id(ElementId::from((self.id.clone(), "reject-all")))
                .role(Role::Button)
                .aria_label("Reject all")
                .test_support()
                .h(px(30.))
                .px(px(11.))
                .rounded(px(8.))
                .bg(look.bg)
                .border_1()
                .border_color(look.line)
                .hover(move |s| s.bg(soft_rej))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .whitespace_nowrap()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_rej.focus(window, cx);
                    st_rej.update(cx, |s, cx| {
                        s.decide_all(
                            DiffDecision::Rejected,
                            on_c_rej.as_ref(),
                            on_d_rej.as_ref(),
                            window,
                            cx,
                        );
                    });
                })
                .child("Reject all");

            let st_acc = state.clone();
            let fh_acc = focus_handle.clone();
            let on_c_acc = self.on_change.clone();
            let on_d_acc = self.on_done.clone();

            let accept_all_btn = div()
                .id(ElementId::from((self.id.clone(), "accept-all")))
                .role(Role::Button)
                .aria_label("Accept all")
                .test_support()
                .h(px(30.))
                .px(px(11.))
                .rounded(px(8.))
                .bg(look.primary)
                .hover(|s| s.opacity(0.9))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.primary_ink)
                .whitespace_nowrap()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_acc.focus(window, cx);
                    st_acc.update(cx, |s, cx| {
                        s.decide_all(
                            DiffDecision::Accepted,
                            on_c_acc.as_ref(),
                            on_d_acc.as_ref(),
                            window,
                            cx,
                        );
                    });
                })
                .child("Accept all");

            div()
                .w_full()
                .min_h(px(50.))
                .pt(px(10.))
                .pr(px(10.))
                .pb(px(10.))
                .pl(px(16.))
                .rounded_t(px(16.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(count_pill)
                        .when_some(count_word, |d, w| d.child(w)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when_some(nav_arrows, |d, nav| d.child(nav))
                        .child(reject_all_btn)
                        .child(accept_all_btn),
                )
                .into_any_element()
        };

        // Body prose flow
        let mut flow_children: Vec<AnyElement> = Vec::new();
        let mut change_ordinal = 0usize;

        for (seg_idx, seg) in segments.iter().enumerate() {
            match seg {
                DiffSegment::Equal { text } => {
                    flow_children.extend(plain_text_pieces(text.as_ref(), look.text));
                }
                DiffSegment::Change { remove, insert } => {
                    let ord = change_ordinal;
                    change_ordinal += 1;

                    match decisions.get(&seg_idx) {
                        Some(DiffDecision::Accepted) => {
                            flow_children.extend(plain_text_pieces(insert.as_ref(), look.text));
                        }
                        Some(DiffDecision::Rejected) => {
                            flow_children.extend(plain_text_pieces(remove.as_ref(), look.text));
                        }
                        None => {
                            let is_active = active == Some(seg_idx);
                            let is_hot = is_active || hovered == Some(seg_idx);
                            let del_bg = if is_hot { look.del_strong } else { look.del };
                            let add_bg = if is_hot { look.add_strong } else { look.add };
                            let focus_ring = (is_active && root_focused).then_some(look.focus);

                            let (rem_lead, rem_core, rem_trail) =
                                split_chip_outer_ws(remove.as_ref());
                            let (ins_lead, ins_core, ins_trail) =
                                split_chip_outer_ws(insert.as_ref());

                            let has_rem = !rem_core.is_empty();
                            let has_ins = !ins_core.is_empty();
                            let mut attached_label = false;
                            let mut recorded_anchor = false;

                            if !rem_lead.is_empty() {
                                flow_children.extend(plain_text_pieces(rem_lead, look.text));
                            }
                            if has_rem {
                                let pieces = split_flow_pieces(rem_core);
                                let pcount = pieces.len();
                                for (p_idx, piece) in pieces.iter().enumerate() {
                                    let attach = !attached_label;
                                    let anchor = !recorded_anchor;
                                    attached_label = true;
                                    recorded_anchor = true;
                                    flow_children.push(render_change_piece(ChangePieceRender {
                                        root_id: &self.id,
                                        seg_idx,
                                        ordinal: ord,
                                        is_del: true,
                                        piece_idx: p_idx,
                                        piece_count: pcount,
                                        piece,
                                        bg: del_bg,
                                        fg: look.del_ink,
                                        strike: look.strike,
                                        focus_ring,
                                        state: state.clone(),
                                        focus_handle: focus_handle.clone(),
                                        attach_test_label: attach,
                                        record_anchor: anchor,
                                    }));
                                }
                            }
                            if has_rem && has_ins {
                                flow_children
                                    .push(div().w(px(3.)).h(PROSE_LINE_H).into_any_element());
                            }
                            if !ins_lead.is_empty() && !has_rem {
                                flow_children.extend(plain_text_pieces(ins_lead, look.text));
                            }
                            if has_ins {
                                let pieces = split_flow_pieces(ins_core);
                                let pcount = pieces.len();
                                for (p_idx, piece) in pieces.iter().enumerate() {
                                    let attach = !attached_label;
                                    let anchor = !recorded_anchor;
                                    attached_label = true;
                                    recorded_anchor = true;
                                    flow_children.push(render_change_piece(ChangePieceRender {
                                        root_id: &self.id,
                                        seg_idx,
                                        ordinal: ord,
                                        is_del: false,
                                        piece_idx: p_idx,
                                        piece_count: pcount,
                                        piece,
                                        bg: add_bg,
                                        fg: look.add_ink,
                                        strike: look.strike,
                                        focus_ring,
                                        state: state.clone(),
                                        focus_handle: focus_handle.clone(),
                                        attach_test_label: attach,
                                        record_anchor: anchor,
                                    }));
                                }
                            }
                            if !rem_trail.is_empty() && !has_ins {
                                flow_children.extend(plain_text_pieces(rem_trail, look.text));
                            } else if !ins_trail.is_empty() {
                                flow_children.extend(plain_text_pieces(ins_trail, look.text));
                            }
                        }
                    }
                }
            }
        }

        let body = div()
            .w_full()
            .when(narrow, |d| d.pt(px(14.)).px(px(14.)).pb(px(16.)))
            .when(!narrow, |d| d.pt(px(16.)).px(px(18.)).pb(px(18.)))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .children(flow_children),
            );

        // Floating Accept / Reject popover for active pending change
        let popover_el = active
            .filter(|idx| !decisions.contains_key(idx))
            .map(|active_idx| {
                let (pop_left, pop_top) = match (card_bounds, anchor_bounds.get(&active_idx)) {
                    (Some(cb), Some(ab)) => {
                        let card_w = cb.size.width;
                        let anchor_cx = ab.origin.x + ab.size.width * 0.5 - cb.origin.x;
                        let max_left = (card_w - pop_size.width - px(8.)).max(px(8.));
                        let left = (anchor_cx - pop_size.width * 0.5).clamp(px(8.), max_left);
                        let rel_top = ab.origin.y - cb.origin.y;
                        let rel_bottom = ab.bottom() - cb.origin.y;
                        let above = rel_top - pop_size.height - px(6.);
                        let top = if above < px(4.) {
                            rel_bottom + px(6.)
                        } else {
                            above
                        };
                        (left, top)
                    }
                    _ => (px(16.), px(12.)),
                };

                let st_acc = state.clone();
                let fh_acc = focus_handle.clone();
                let on_c_acc = self.on_change.clone();
                let on_d_acc = self.on_done.clone();

                let st_rej = state.clone();
                let fh_rej = focus_handle.clone();
                let on_c_rej = self.on_change.clone();
                let on_d_rej = self.on_done.clone();

                let pop_soft_a = look.pop_soft;
                let pop_soft_r = look.pop_soft;

                let st_pop_size = state.clone();
                let pop_probe = canvas(
                    move |b: Bounds<Pixels>, _, cx| {
                        if b.size.width > px(0.) && b.size.height > px(0.) {
                            let prev = st_pop_size.read(cx).pop_size;
                            if (f32::from(prev.width) - f32::from(b.size.width)).abs() > 0.5
                                || (f32::from(prev.height) - f32::from(b.size.height)).abs() > 0.5
                            {
                                let st = st_pop_size.clone();
                                let next = b.size;
                                cx.defer(move |cx| {
                                    st.update(cx, |s, cx| {
                                        s.pop_size = next;
                                        cx.notify();
                                    });
                                });
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full();

                div()
                    .id(ElementId::from((self.id.clone(), "popover")))
                    .role(Role::Group)
                    .absolute()
                    .left(pop_left)
                    .top(pop_top)
                    .p(px(3.))
                    .rounded(px(10.))
                    .bg(look.pop)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(div().absolute().inset_0().child(pop_probe))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "pop-accept")))
                            .role(Role::Button)
                            .aria_label("Accept")
                            .test_support()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .hover(move |s| s.bg(pop_soft_a))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.pop_ink)
                            .whitespace_nowrap()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_acc.focus(window, cx);
                                st_acc.update(cx, |s, cx| {
                                    s.decide(
                                        active_idx,
                                        DiffDecision::Accepted,
                                        false,
                                        on_c_acc.as_ref(),
                                        on_d_acc.as_ref(),
                                        window,
                                        cx,
                                    );
                                });
                            })
                            .child(icon_check_sm(look.pop_ink))
                            .child("Accept")
                            .child(pop_kbd_el("Y", &look)),
                    )
                    .child(div().w(px(1.)).h(px(16.)).mx(px(1.)).bg(look.pop_soft))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "pop-reject")))
                            .role(Role::Button)
                            .aria_label("Reject")
                            .test_support()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .hover(move |s| s.bg(pop_soft_r))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.pop_ink)
                            .whitespace_nowrap()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_rej.focus(window, cx);
                                st_rej.update(cx, |s, cx| {
                                    s.decide(
                                        active_idx,
                                        DiffDecision::Rejected,
                                        false,
                                        on_c_rej.as_ref(),
                                        on_d_rej.as_ref(),
                                        window,
                                        cx,
                                    );
                                });
                            })
                            .child(icon_x_sm(look.pop_ink))
                            .child("Reject")
                            .child(pop_kbd_el("N", &look)),
                    )
            });

        // Card bounds measurement overlay
        let st_card = state.clone();
        let card_probe = canvas(
            move |b: Bounds<Pixels>, _, cx| {
                if b.size.width > px(0.) {
                    let changed = st_card
                        .read(cx)
                        .card_bounds
                        .map(|prev| {
                            (f32::from(prev.origin.x) - f32::from(b.origin.x)).abs() > 0.5
                                || (f32::from(prev.origin.y) - f32::from(b.origin.y)).abs() > 0.5
                                || (f32::from(prev.size.width) - f32::from(b.size.width)).abs()
                                    > 0.5
                                || (f32::from(prev.size.height) - f32::from(b.size.height)).abs()
                                    > 0.5
                        })
                        .unwrap_or(true);
                    if changed {
                        let st = st_card.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.card_bounds = Some(b);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_bg_click = state.clone();
        let fh_bg = focus_handle.clone();
        let card = div()
            .id(ElementId::from((self.id.clone(), "card")))
            .relative()
            .w_full()
            .rounded(px(16.))
            .bg(look.bg)
            .shadow(look.card_shadow)
            .on_click(move |_, window, cx| {
                fh_bg.focus(window, cx);
                st_bg_click.update(cx, |s, cx| {
                    if s.active.is_some() {
                        s.active = None;
                        cx.notify();
                    }
                });
            })
            .child(div().absolute().inset_0().child(card_probe))
            .child(toolbar)
            .child(body)
            .when_some(popover_el, |d, pop| d.child(pop));

        // Keyboard shortcuts on root
        let st_key = state;
        let on_c_key = self.on_change;
        let on_d_key = self.on_done;

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Inline diff")
            .track_focus(&focus_handle)
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(PROSE_SIZE)
            .line_height(PROSE_LINE_H)
            .text_color(look.ink)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                let mods = &ev.keystroke.modifiers;
                let has_cmd = mods.control || mods.platform;
                let plain = !has_cmd && !mods.alt;

                match key {
                    "tab" if plain => {
                        st_key.update(cx, |s, cx| s.step_active(!mods.shift, cx));
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                    "y" | "enter" if plain => {
                        let cur = st_key.read(cx).active;
                        if let Some(idx) = cur {
                            st_key.update(cx, |s, cx| {
                                s.decide(
                                    idx,
                                    DiffDecision::Accepted,
                                    true,
                                    on_c_key.as_ref(),
                                    on_d_key.as_ref(),
                                    window,
                                    cx,
                                );
                            });
                            cx.stop_propagation();
                        }
                    }
                    "n" | "backspace" if plain => {
                        let cur = st_key.read(cx).active;
                        if let Some(idx) = cur {
                            st_key.update(cx, |s, cx| {
                                s.decide(
                                    idx,
                                    DiffDecision::Rejected,
                                    true,
                                    on_c_key.as_ref(),
                                    on_d_key.as_ref(),
                                    window,
                                    cx,
                                );
                            });
                            cx.stop_propagation();
                        }
                    }
                    "escape" => {
                        let had = st_key.read(cx).active.is_some();
                        if had {
                            st_key.update(cx, |s, cx| {
                                s.active = None;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                    }
                    "z" if has_cmd
                        && !mods.shift
                        && !mods.alt
                        && !st_key.read(cx).history.is_empty() =>
                    {
                        st_key.update(cx, |s, cx| s.undo(on_c_key.as_ref(), window, cx));
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.when_some(label_el, |d, lbl| d.child(lbl)).child(card)
    }
}

fn pop_kbd_el(key: &'static str, look: &Look) -> AnyElement {
    div()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .rounded(px(4.))
        .bg(look.pop_soft)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.5))
        .line_height(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(look.pop_kbd)
        .child(key)
        .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_sparkles(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let mut big = PathBuilder::fill();
            big.move_to(p(5.2, 1.4));
            big.cubic_bezier_to(p(9.2, 6.2), p(5.6, 4.9), p(6.5, 5.8));
            big.cubic_bezier_to(p(5.2, 11.0), p(6.5, 6.6), p(5.6, 7.5));
            big.cubic_bezier_to(p(1.2, 6.2), p(4.8, 7.5), p(3.9, 6.6));
            big.cubic_bezier_to(p(5.2, 1.4), p(3.9, 5.8), p(4.8, 4.9));
            big.close();
            if let Ok(path) = big.build() {
                window.paint_path(path, color);
            }
            let mut small = PathBuilder::fill();
            small.move_to(p(10.0, 1.2));
            small.cubic_bezier_to(p(12.2, 3.4), p(10.3, 2.7), p(10.7, 3.1));
            small.cubic_bezier_to(p(10.0, 5.6), p(10.7, 3.7), p(10.3, 4.1));
            small.cubic_bezier_to(p(7.8, 3.4), p(9.7, 4.1), p(9.3, 3.7));
            small.cubic_bezier_to(p(10.0, 1.2), p(9.3, 3.1), p(9.7, 2.7));
            small.close();
            if let Ok(path) = small.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_chevron_left(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 14.0));
            pb.move_to(p(8.8, 3.5));
            pb.line_to(p(5.2, 7.0));
            pb.line_to(p(8.8, 10.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_chevron_right(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 14.0));
            pb.move_to(p(5.2, 3.5));
            pb.line_to(p(8.8, 7.0));
            pb.line_to(p(5.2, 10.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_check_circle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let c = b.center();
            let r = b.size.width * (6.2 / 16.0);
            let sw = b.size.width * (1.5 / 16.0);
            let radii = point(r, r);
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(point(c.x + r, c.y));
            ring.arc_to(radii, px(0.), false, true, point(c.x, c.y + r));
            ring.arc_to(radii, px(0.), false, true, point(c.x - r, c.y));
            ring.arc_to(radii, px(0.), false, true, point(c.x, c.y - r));
            ring.arc_to(radii, px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let mut tick = PathBuilder::stroke(sw);
            tick.move_to(p(5.4, 8.2));
            tick.line_to(p(7.2, 10.0));
            tick.line_to(p(10.8, 6.2));
            if let Ok(path) = tick.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_undo(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let sw = b.size.width * (1.4 / 13.0);
            let r = b.size.width * (2.6 / 13.0);
            let mut arc = PathBuilder::stroke(sw);
            arc.move_to(p(3.2, 5.2));
            arc.line_to(p(7.6, 5.2));
            arc.arc_to(point(r, r), px(0.), false, true, p(7.6, 10.4));
            arc.line_to(p(4.8, 10.4));
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(5.2, 3.0));
            head.line_to(p(2.9, 5.2));
            head.line_to(p(5.2, 7.4));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_check_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 13.0));
            pb.move_to(p(2.6, 6.8));
            pb.line_to(p(5.3, 9.5));
            pb.line_to(p(10.5, 4.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_x_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let sw = b.size.width * (1.6 / 13.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(3.5, 3.5));
            a.line_to(p(9.5, 9.5));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(9.5, 3.5));
            c.line_to(p(3.5, 9.5));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}
