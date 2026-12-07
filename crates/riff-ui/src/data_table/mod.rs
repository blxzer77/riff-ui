//! riff-uiux `DataTable`: spreadsheet-style table framed in a gray tray with
//! semantic `gpui-base::Table` structure, cell/range selection, inline editing
//! (`gpui-base::input::InputState`) and floating tag picker, TSV copy/cut/paste,
//! 100-step undo/redo, sorting, and row selection with bulk actions.

mod style;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::base::input::{Input, InputEditorStyle, InputEvent, InputState};
use gpui_kit::base::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, ElementId, Entity,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Toggled, Window, anchored, canvas,
    deferred, div, point, prelude::FluentBuilder as _, px, svg,
};

use crate::button::ButtonIcon;
use crate::paint;
use crate::theme::RiffTheme;
use style::{
    ADD_GAP, ADD_HEIGHT, ADD_PAD_X, CELL_PAD_X, CHECK_COL_WIDTH, CHECK_MARK_SIZE, CHECK_RADIUS,
    CHECK_SIZE, COL_ICON_SIZE, FOOT_MIN_HEIGHT, FOOT_PAD_BOTTOM, FOOT_PAD_LEFT, FOOT_PAD_RIGHT,
    FOOT_PAD_TOP, HEAD_GAP, HEAD_MIN_HEIGHT, HEAD_PAD_BOTTOM, HEAD_PAD_LEFT, HEAD_PAD_RIGHT,
    HEAD_PAD_TOP, LOGO_RADIUS, LOGO_SIZE, Look, MIN_TABLE_WIDTH, NAME_GAP, ROW_HEIGHT,
    SORT_ICON_SIZE, SUMMARY_FONT_SIZE, TABLE_FONT_SIZE, TABLE_LINE_HEIGHT, TAG_FONT_SIZE,
    TAG_LINE_HEIGHT, TAG_PAD_X, TAG_PAD_Y, TH_BTN_GAP, TH_BTN_HEIGHT, TH_BTN_PAD_X, TH_PAD_X,
    TITLE_FONT_SIZE, TITLE_ICON_SIZE, TITLE_LINE_HEIGHT, TOOL_ICON_SIZE, TOOL_SIZE, TRAY_PAD,
};

pub use style::TagTone;

pub type RowsChangeHandler = Rc<dyn Fn(&[DataRow], &mut Window, &mut App) + 'static>;
pub type SelectionChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type NumberFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Display and editing behavior of a [`DataColumn`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnType {
    Title,
    Tag,
    Link,
    Number,
    #[default]
    Text,
}

/// Column width hint matching CSS `<col style={{ width }}>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    Pixels(f32),
    Percent(f32),
}

/// Built-in 15×15 column header icons matching `data-table.tsx`, or a custom SVG asset.
#[derive(Clone)]
pub enum ColumnIcon {
    Text,
    Tag,
    Link,
    Calendar,
    Asset(ButtonIcon),
}

impl From<ButtonIcon> for ColumnIcon {
    fn from(icon: ButtonIcon) -> Self {
        Self::Asset(icon)
    }
}

/// Title icon shown before the heading in the gray tray.
#[derive(Clone)]
pub enum TableTitleIcon {
    /// Blue rounded-square document badge from riff-uiux's default demo.
    Badge,
    /// Any SVG asset path.
    Asset(ButtonIcon),
}

impl From<ButtonIcon> for TableTitleIcon {
    fn from(icon: ButtonIcon) -> Self {
        Self::Asset(icon)
    }
}

/// Value stored in one cell of a [`DataRow`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CellValue {
    #[default]
    Empty,
    Text(SharedString),
    Number(f64),
}

impl CellValue {
    pub fn as_raw_string(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Text(s) => s.to_string(),
            Self::Number(n) if n.is_finite() => {
                if n.fract() == 0. && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }
            }
            Self::Number(_) => String::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Text(s) => s.is_empty(),
            Self::Number(n) => !n.is_finite(),
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
}

impl From<&str> for CellValue {
    fn from(s: &str) -> Self {
        if s.is_empty() {
            Self::Empty
        } else {
            Self::Text(s.to_owned().into())
        }
    }
}

impl From<String> for CellValue {
    fn from(s: String) -> Self {
        if s.is_empty() {
            Self::Empty
        } else {
            Self::Text(s.into())
        }
    }
}

impl From<SharedString> for CellValue {
    fn from(s: SharedString) -> Self {
        if s.is_empty() {
            Self::Empty
        } else {
            Self::Text(s)
        }
    }
}

impl From<f64> for CellValue {
    fn from(n: f64) -> Self {
        if n.is_finite() {
            Self::Number(n)
        } else {
            Self::Empty
        }
    }
}

impl From<i64> for CellValue {
    fn from(n: i64) -> Self {
        Self::Number(n as f64)
    }
}

/// Column definition for [`DataTable`].
#[derive(Clone)]
pub struct DataColumn {
    pub key: SharedString,
    pub label: SharedString,
    pub icon: Option<ColumnIcon>,
    pub width: Option<ColumnWidth>,
    pub col_type: ColumnType,
    pub editable: bool,
    pub options: Option<Vec<SharedString>>,
    pub format: Option<NumberFormatter>,
}

impl DataColumn {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            icon: None,
            width: None,
            col_type: ColumnType::Text,
            editable: true,
            options: None,
            format: None,
        }
    }

    pub fn col_type(mut self, col_type: ColumnType) -> Self {
        self.col_type = col_type;
        self
    }

    pub fn icon(mut self, icon: impl Into<ColumnIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn width(mut self, width: ColumnWidth) -> Self {
        self.width = Some(width);
        self
    }

    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    pub fn options(mut self, options: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.options = Some(options.into_iter().map(Into::into).collect());
        self
    }

    pub fn format(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(formatter));
        self
    }
}

/// One row of data in a [`DataTable`].
#[derive(Clone)]
pub struct DataRow {
    pub id: SharedString,
    pub logo: Option<ButtonIcon>,
    pub values: HashMap<SharedString, CellValue>,
}

impl DataRow {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            logo: None,
            values: HashMap::new(),
        }
    }

    pub fn logo(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.logo = Some(icon.into());
        self
    }

    pub fn set(mut self, key: impl Into<SharedString>, value: impl Into<CellValue>) -> Self {
        self.values.insert(key.into(), value.into());
        self
    }

    pub fn get(&self, key: &str) -> CellValue {
        self.values.get(key).cloned().unwrap_or(CellValue::Empty)
    }
}

/// Active sort direction on one column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortSpec {
    pub key: SharedString,
    pub dir: SortDir,
}

/// Zero-based cell coordinate inside the sorted view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellCoord {
    pub row: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellRange {
    r1: usize,
    r2: usize,
    c1: usize,
    c2: usize,
}

/// Visual state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct DataTablePin {
    pub checked_ids: Vec<SharedString>,
    pub active_cell: Option<CellCoord>,
    pub anchor_cell: Option<CellCoord>,
    pub sort: Option<SortSpec>,
    pub hover_row: Option<usize>,
    pub hover_col: Option<usize>,
    pub focused: bool,
}

const MAX_UNDO: usize = 100;

struct EditingSession {
    cell: CellCoord,
    is_tag: bool,
    tag_options: Vec<SharedString>,
    tag_value: SharedString,
    anchor_bounds: Option<Bounds<Pixels>>,
}

struct TableState {
    initialized: bool,
    rows: Vec<DataRow>,
    past: Vec<Vec<DataRow>>,
    future: Vec<Vec<DataRow>>,
    checked: HashSet<SharedString>,
    sort: Option<SortSpec>,
    active: Option<CellCoord>,
    anchor: Option<CellCoord>,
    dragging: bool,
    editing: Option<EditingSession>,
    next_new_id: usize,
    hovered_row: Option<usize>,
    hovered_col: Option<usize>,
    hovered_tool: Option<usize>,
    hovered_add: bool,
    hovered_delete: bool,
    hovered_clear: bool,
    measured_width: Option<f32>,
    grid_focus: FocusHandle,
    editor_input: Entity<InputState>,
    _editor_sub: Subscription,
    /// Active columns and callbacks synced each frame for editor submit/blur handling.
    last_columns: Vec<DataColumn>,
    last_editable: bool,
    on_rows_change: Option<RowsChangeHandler>,
    on_selection_change: Option<SelectionChangeHandler>,
}

impl TableState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor_input = cx.new(|cx| InputState::new(window, cx));
        let sub = cx.subscribe_in(
            &editor_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.commit_edit(true, Some((1, 0)), None, window, cx);
                }
                InputEvent::Blur if this.editing.as_ref().map(|e| !e.is_tag).unwrap_or(false) => {
                    this.commit_edit(true, None, None, window, cx);
                }
                _ => {}
            },
        );
        Self {
            initialized: false,
            rows: Vec::new(),
            past: Vec::new(),
            future: Vec::new(),
            checked: HashSet::new(),
            sort: None,
            active: None,
            anchor: None,
            dragging: false,
            editing: None,
            next_new_id: 0,
            hovered_row: None,
            hovered_col: None,
            hovered_tool: None,
            hovered_add: false,
            hovered_delete: false,
            hovered_clear: false,
            measured_width: None,
            grid_focus: cx.focus_handle(),
            editor_input,
            _editor_sub: sub,
            last_columns: Vec::new(),
            last_editable: true,
            on_rows_change: None,
            on_selection_change: None,
        }
    }

    fn init_if_needed(&mut self, rows: &[DataRow], pin: &DataTablePin) {
        if !self.initialized {
            self.initialized = true;
            self.rows = rows.to_vec();
            if !pin.checked_ids.is_empty() {
                self.checked = pin.checked_ids.iter().cloned().collect();
            }
            if pin.active_cell.is_some() {
                self.active = pin.active_cell;
            }
            if pin.anchor_cell.is_some() {
                self.anchor = pin.anchor_cell;
            }
            if pin.sort.is_some() {
                self.sort = pin.sort.clone();
            }
        }
    }

    fn sorted_rows(&self) -> Vec<DataRow> {
        let Some(sort) = &self.sort else {
            return self.rows.clone();
        };
        let col = self.last_columns.iter().find(|c| c.key == sort.key);
        let dir = match sort.dir {
            SortDir::Asc => 1,
            SortDir::Desc => -1,
        };
        let mut out = self.rows.clone();
        out.sort_by(|a, b| {
            let va = a.get(&sort.key);
            let vb = b.get(&sort.key);
            if va.is_empty() && vb.is_empty() {
                return Ordering::Equal;
            }
            if va.is_empty() {
                return Ordering::Greater;
            }
            if vb.is_empty() {
                return Ordering::Less;
            }
            let ord = if col
                .map(|c| c.col_type == ColumnType::Number)
                .unwrap_or(false)
            {
                let na = va.as_number().unwrap_or(0.);
                let nb = vb.as_number().unwrap_or(0.);
                na.partial_cmp(&nb).unwrap_or(Ordering::Equal)
            } else {
                natural_cmp(&va.as_raw_string(), &vb.as_raw_string())
            };
            if dir < 0 { ord.reverse() } else { ord }
        });
        out
    }

    fn can_edit_col(&self, col: usize) -> bool {
        self.last_editable
            && self
                .last_columns
                .get(col)
                .map(|c| c.editable)
                .unwrap_or(false)
    }

    fn selection_range(&self) -> Option<CellRange> {
        let active = self.active?;
        let anchor = self.anchor.unwrap_or(active);
        Some(CellRange {
            r1: active.row.min(anchor.row),
            r2: active.row.max(anchor.row),
            c1: active.col.min(anchor.col),
            c2: active.col.max(anchor.col),
        })
    }

    fn push_rows(&mut self, next: Vec<DataRow>, window: &mut Window, cx: &mut Context<Self>) {
        self.past.push(self.rows.clone());
        if self.past.len() > MAX_UNDO {
            self.past.remove(0);
        }
        self.future.clear();
        self.rows = next;
        if let Some(cb) = self.on_rows_change.clone() {
            cb(&self.rows, window, cx);
        }
        cx.notify();
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.past.pop() {
            self.future.push(self.rows.clone());
            self.rows = prev;
            if let Some(cb) = self.on_rows_change.clone() {
                cb(&self.rows, window, cx);
            }
            cx.notify();
        }
    }

    fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.future.pop() {
            self.past.push(self.rows.clone());
            self.rows = next;
            if let Some(cb) = self.on_rows_change.clone() {
                cb(&self.rows, window, cx);
            }
            cx.notify();
        }
    }

    fn write_matrix(
        &mut self,
        origin: CellCoord,
        matrix: &[Vec<String>],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sorted = self.sorted_rows();
        let mut updates: HashMap<SharedString, Vec<(SharedString, CellValue)>> = HashMap::new();
        for (dr, row_vals) in matrix.iter().enumerate() {
            let Some(target_row) = sorted.get(origin.row + dr) else {
                continue;
            };
            for (dc, raw) in row_vals.iter().enumerate() {
                let col_ix = origin.col + dc;
                if !self.can_edit_col(col_ix) {
                    continue;
                }
                let Some(col) = self.last_columns.get(col_ix) else {
                    continue;
                };
                let parsed = parse_cell_input(raw, col.col_type);
                updates
                    .entry(target_row.id.clone())
                    .or_default()
                    .push((col.key.clone(), parsed));
            }
        }
        if updates.is_empty() {
            return;
        }
        let mut next = self.rows.clone();
        for row in &mut next {
            if let Some(patches) = updates.get(&row.id) {
                for (k, v) in patches {
                    row.values.insert(k.clone(), v.clone());
                }
            }
        }
        self.push_rows(next, window, cx);
    }

    fn move_to(&mut self, target: CellCoord, extend: bool) {
        let sorted_len = self.rows.len();
        let col_len = self.last_columns.len();
        if sorted_len == 0 || col_len == 0 {
            return;
        }
        let r = target.row.min(sorted_len - 1);
        let c = target.col.min(col_len - 1);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.active.unwrap_or(CellCoord { row: r, col: c }));
            }
        } else {
            self.anchor = None;
        }
        self.active = Some(CellCoord { row: r, col: c });
    }

    fn tag_options_for(&self, col: &DataColumn) -> Vec<SharedString> {
        if let Some(opts) = &col.options {
            return opts.clone();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for r in &self.rows {
            let v = r.get(&col.key).as_raw_string();
            if !v.is_empty() && seen.insert(v.clone()) {
                out.push(v.into());
            }
        }
        out
    }

    fn start_edit(
        &mut self,
        cell: CellCoord,
        initial: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_col(cell.col) {
            return;
        }
        let sorted = self.sorted_rows();
        let Some(row) = sorted.get(cell.row) else {
            return;
        };
        let Some(col) = self.last_columns.get(cell.col).cloned() else {
            return;
        };
        let cur_text = initial.unwrap_or_else(|| row.get(&col.key).as_raw_string());
        let is_tag = col.col_type == ColumnType::Tag;
        let tag_options = if is_tag {
            self.tag_options_for(&col)
        } else {
            Vec::new()
        };
        if !is_tag {
            let val: SharedString = cur_text.clone().into();
            self.editor_input.update(cx, |s, cx| {
                s.set_value(val, window, cx);
                s.focus(window, cx);
            });
        }
        self.editing = Some(EditingSession {
            cell,
            is_tag,
            tag_options,
            tag_value: cur_text.into(),
            anchor_bounds: None,
        });
        cx.notify();
    }

    fn commit_edit(
        &mut self,
        save: bool,
        move_delta: Option<(usize, usize)>,
        override_value: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.editing.take() else {
            return;
        };
        if save {
            let val = override_value.unwrap_or_else(|| {
                if session.is_tag {
                    session.tag_value.to_string()
                } else {
                    self.editor_input.read(cx).value().to_string()
                }
            });
            let sorted = self.sorted_rows();
            let prev = sorted
                .get(session.cell.row)
                .and_then(|r| {
                    self.last_columns
                        .get(session.cell.col)
                        .map(|c| r.get(&c.key))
                })
                .map(|v| v.as_raw_string())
                .unwrap_or_default();
            if val != prev {
                self.write_matrix(session.cell, &[vec![val]], window, cx);
            }
        }
        if let Some((dr, dc)) = move_delta {
            self.move_to(
                CellCoord {
                    row: session.cell.row + dr,
                    col: session.cell.col + dc,
                },
                false,
            );
        }
        self.grid_focus.focus(window, cx);
        cx.notify();
    }

    fn set_checked(
        &mut self,
        next: HashSet<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.checked = next;
        let ids: Vec<SharedString> = self
            .rows
            .iter()
            .filter(|r| self.checked.contains(&r.id))
            .map(|r| r.id.clone())
            .collect();
        if let Some(cb) = self.on_selection_change.clone() {
            cb(&ids, window, cx);
        }
        cx.notify();
    }

    fn add_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.last_editable || self.last_columns.is_empty() {
            return;
        }
        self.next_new_id += 1;
        let title_col_ix = self
            .last_columns
            .iter()
            .position(|c| c.col_type == ColumnType::Title)
            .unwrap_or(0);
        let new_row = DataRow::new(format!("new-{}", self.next_new_id));
        let mut next = self.rows.clone();
        let row_ix = next.len();
        next.push(new_row);
        self.sort = None;
        self.push_rows(next, window, cx);
        let coord = CellCoord {
            row: row_ix,
            col: title_col_ix,
        };
        self.active = Some(coord);
        self.anchor = None;
        self.start_edit(coord, Some(String::new()), window, cx);
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.last_editable || self.checked.is_empty() {
            return;
        }
        let next: Vec<DataRow> = self
            .rows
            .iter()
            .filter(|r| !self.checked.contains(&r.id))
            .cloned()
            .collect();
        self.push_rows(next, window, cx);
        self.set_checked(HashSet::new(), window, cx);
        self.active = None;
        self.anchor = None;
    }

    fn copy_tsv(&self) -> Option<String> {
        let range = self.selection_range()?;
        let sorted = self.sorted_rows();
        let mut lines = Vec::new();
        for r in range.r1..=range.r2 {
            let Some(row) = sorted.get(r) else {
                continue;
            };
            let mut cells = Vec::new();
            for c in range.c1..=range.c2 {
                let Some(col) = self.last_columns.get(c) else {
                    continue;
                };
                let s = row.get(&col.key).as_raw_string().replace(['\t', '\n'], " ");
                cells.push(s);
            }
            lines.push(cells.join("\t"));
        }
        Some(lines.join("\n"))
    }

    fn paste_tsv(&mut self, raw: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.active else {
            return;
        };
        let cleaned = raw.replace('\r', "");
        let cleaned = cleaned.strip_suffix('\n').unwrap_or(&cleaned);
        if cleaned.is_empty() {
            return;
        }
        let matrix: Vec<Vec<String>> = cleaned
            .split('\n')
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect();
        let range = self.selection_range();
        if matrix.len() == 1
            && matrix[0].len() == 1
            && let Some(r) = range
        {
            let fill = vec![vec![matrix[0][0].clone(); r.c2 - r.c1 + 1]; r.r2 - r.r1 + 1];
            self.write_matrix(
                CellCoord {
                    row: r.r1,
                    col: r.c1,
                },
                &fill,
                window,
                cx,
            );
        } else {
            let origin = range
                .map(|r| CellCoord {
                    row: r.r1,
                    col: r.c1,
                })
                .unwrap_or(active);
            self.write_matrix(origin, &matrix, window, cx);
        }
    }
}

/// Spreadsheet-style data table matching riff-uiux's `DataTable`.
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    title: SharedString,
    icon: Option<TableTitleIcon>,
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
    tag_tones: HashMap<SharedString, TagTone>,
    editable: bool,
    on_rows_change: Option<RowsChangeHandler>,
    on_selection_change: Option<SelectionChangeHandler>,
    width: Option<Pixels>,
    pin: DataTablePin,
}

impl DataTable {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        columns: impl Into<Vec<DataColumn>>,
        rows: impl Into<Vec<DataRow>>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            columns: columns.into(),
            rows: rows.into(),
            tag_tones: HashMap::new(),
            editable: true,
            on_rows_change: None,
            on_selection_change: None,
            width: None,
            pin: DataTablePin::default(),
        }
    }

    pub fn icon(mut self, icon: impl Into<TableTitleIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn tag_tones(
        mut self,
        tones: impl IntoIterator<Item = (impl Into<SharedString>, TagTone)>,
    ) -> Self {
        self.tag_tones = tones.into_iter().map(|(k, v)| (k.into(), v)).collect();
        self
    }

    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    pub fn on_rows_change(
        mut self,
        handler: impl Fn(&[DataRow], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_rows_change = Some(Rc::new(handler));
        self
    }

    pub fn on_selection_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(handler));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn pin(mut self, pin: DataTablePin) -> Self {
        self.pin = pin;
        self
    }
}

pub(crate) fn format_table_number(n: f64) -> String {
    if !n.is_finite() {
        return String::new();
    }
    let clean = if n == 0. { 0. } else { n };
    let neg = clean.is_sign_negative();
    let abs = clean.abs();
    let formatted = if abs >= 1000. {
        let rounded = abs.round() as u64;
        paint::format_grouped(rounded)
    } else {
        let scaled = (abs * 100.).round() / 100.;
        let raw = format!("{scaled:.2}");
        let (int_p, frac_p) = raw.split_once('.').unwrap_or((&raw, ""));
        let int_u: u64 = int_p.parse().unwrap_or(0);
        let grouped = paint::format_grouped(int_u);
        let trimmed = frac_p.trim_end_matches('0');
        if trimmed.is_empty() {
            grouped
        } else {
            format!("{grouped}.{trimmed}")
        }
    };
    if neg {
        format!("\u{2212}{formatted}")
    } else {
        formatted
    }
}

pub(crate) fn parse_cell_input(raw: &str, col_type: ColumnType) -> CellValue {
    let trimmed = raw.trim();
    if col_type != ColumnType::Number {
        return CellValue::from(trimmed);
    }
    if trimmed.is_empty() {
        return CellValue::Empty;
    }
    let replaced = trimmed.replace('\u{2212}', "-");
    let stripped: String = replaced
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        .collect();
    if let Ok(n) = stripped.parse::<f64>()
        && n.is_finite()
    {
        CellValue::Number(n)
    } else {
        CellValue::Text(trimmed.to_owned().into())
    }
}

pub(crate) fn strip_url_scheme(url: &str) -> &str {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
}

pub(crate) fn col_letter(idx: usize) -> char {
    (b'A' + (idx % 26) as u8) as char
}

pub(crate) fn compute_column_widths(columns: &[DataColumn], table_w: f32) -> Vec<f32> {
    let mut widths = vec![None; columns.len()];
    let mut used = CHECK_COL_WIDTH;
    let mut auto_count = 0usize;
    for (i, col) in columns.iter().enumerate() {
        match col.width {
            Some(ColumnWidth::Pixels(w)) => {
                widths[i] = Some(w);
                used += w;
            }
            Some(ColumnWidth::Percent(p)) => {
                let w = (table_w * p / 100.).round();
                widths[i] = Some(w);
                used += w;
            }
            None => auto_count += 1,
        }
    }
    let rem = (table_w - used).max(0.);
    let auto_w = if auto_count > 0 {
        rem / auto_count as f32
    } else {
        0.
    };
    widths.into_iter().map(|w| w.unwrap_or(auto_w)).collect()
}

/// Natural numeric-aware case-insensitive comparison matching JS `localeCompare(..., { numeric: true })`.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek() {
                    if c.is_ascii_digit() {
                        na.push(c);
                        ia.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek() {
                    if c.is_ascii_digit() {
                        nb.push(c);
                        ib.next();
                    } else {
                        break;
                    }
                }
                let va: u128 = na.parse().unwrap_or(0);
                let vb: u128 = nb.parse().unwrap_or(0);
                match va.cmp(&vb) {
                    Ordering::Equal => continue,
                    other => return other,
                }
            }
            (Some(&ca), Some(&cb)) => {
                ia.next();
                ib.next();
                let la = ca.to_lowercase().to_string();
                let lb = cb.to_lowercase().to_string();
                match la.cmp(&lb) {
                    Ordering::Equal => continue,
                    other => return other,
                }
            }
        }
    }
}

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();

        let state: Entity<TableState> =
            window.use_keyed_state(self.id.clone(), cx, |window, cx| {
                TableState::new(window, cx)
            });

        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.faint,
            caret: look.ink,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };

        state.update(cx, |s, cx| {
            s.init_if_needed(&self.rows, &self.pin);
            s.last_columns = self.columns.clone();
            s.last_editable = self.editable;
            s.on_rows_change = self.on_rows_change.clone();
            s.on_selection_change = self.on_selection_change.clone();
            s.editor_input.update(cx, |inp, _| {
                inp.set_editor_style(editor_style);
            });
        });

        let (
            sorted_rows,
            checked,
            sort,
            active,
            range,
            can_undo,
            can_redo,
            dragging,
            editing_cell,
            editing_tag_info,
            hovered_row,
            hovered_col,
            hovered_tool,
            hovered_add,
            hovered_delete,
            hovered_clear,
            measured_width,
            grid_focus,
            editor_input,
        ) = {
            let s = state.read(cx);
            let editing_tag = s.editing.as_ref().filter(|e| e.is_tag).map(|e| {
                (
                    e.cell,
                    e.tag_options.clone(),
                    e.tag_value.clone(),
                    e.anchor_bounds,
                )
            });
            (
                s.sorted_rows(),
                s.checked.clone(),
                s.sort.clone(),
                s.active,
                s.selection_range(),
                !s.past.is_empty(),
                !s.future.is_empty(),
                s.dragging,
                s.editing.as_ref().map(|e| (e.cell, e.is_tag)),
                editing_tag,
                s.hovered_row.or(self.pin.hover_row),
                s.hovered_col.or(self.pin.hover_col),
                s.hovered_tool,
                s.hovered_add,
                s.hovered_delete,
                s.hovered_clear,
                s.measured_width,
                s.grid_focus.clone(),
                s.editor_input.clone(),
            )
        };

        let grid_focused = grid_focus.is_focused(window) || self.pin.focused;
        let outer_w = self.width.map(f32::from).or(measured_width).unwrap_or(720.);
        // Inside tray padding (12px) and card border (2px)
        let card_inner_w = (outer_w - 14.).max(0.);
        let table_w = card_inner_w.max(MIN_TABLE_WIDTH);
        let col_widths = compute_column_widths(&self.columns, table_w);

        let all_checked = !sorted_rows.is_empty() && checked.len() == sorted_rows.len();
        let mixed_checked = !checked.is_empty() && !all_checked;

        // ---- Header ----
        let title_icon_el = self.icon.map(|ic| match ic {
            TableTitleIcon::Badge => title_badge_icon_el(),
            TableTitleIcon::Asset(bi) => svg()
                .path(bi.0)
                .size(TITLE_ICON_SIZE)
                .text_color(look.ink)
                .into_any_element(),
        });

        let tools_el = if self.editable {
            let st_undo = state.clone();
            let st_undo_h = state.clone();
            let st_redo = state.clone();
            let st_redo_h = state.clone();

            Some(
                div()
                    .ml_auto()
                    .flex()
                    .flex_row()
                    .gap(px(2.))
                    .child(
                        div()
                            .id((self.id.clone(), "undo"))
                            .role(Role::Button)
                            .aria_label("Undo")
                            .size(TOOL_SIZE)
                            .rounded(look.control_radius)
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if can_undo && hovered_tool == Some(0) {
                                look.wash
                            } else {
                                Hsla::transparent_black()
                            })
                            .when(!can_undo, |el| el.opacity(0.35))
                            .when(can_undo, |el| el.cursor_pointer())
                            .on_hover(move |h, _, cx| {
                                st_undo_h.update(cx, |s, cx| {
                                    let next = if *h {
                                        Some(0)
                                    } else if s.hovered_tool == Some(0) {
                                        None
                                    } else {
                                        s.hovered_tool
                                    };
                                    if s.hovered_tool != next {
                                        s.hovered_tool = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(move |_, window, cx| {
                                st_undo.update(cx, |s, cx| s.undo(window, cx));
                            })
                            .child(undo_icon_el(look.text)),
                    )
                    .child(
                        div()
                            .id((self.id.clone(), "redo"))
                            .role(Role::Button)
                            .aria_label("Redo")
                            .size(TOOL_SIZE)
                            .rounded(look.control_radius)
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if can_redo && hovered_tool == Some(1) {
                                look.wash
                            } else {
                                Hsla::transparent_black()
                            })
                            .when(!can_redo, |el| el.opacity(0.35))
                            .when(can_redo, |el| el.cursor_pointer())
                            .on_hover(move |h, _, cx| {
                                st_redo_h.update(cx, |s, cx| {
                                    let next = if *h {
                                        Some(1)
                                    } else if s.hovered_tool == Some(1) {
                                        None
                                    } else {
                                        s.hovered_tool
                                    };
                                    if s.hovered_tool != next {
                                        s.hovered_tool = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(move |_, window, cx| {
                                st_redo.update(cx, |s, cx| s.redo(window, cx));
                            })
                            .child(redo_icon_el(look.text)),
                    ),
            )
        } else {
            None
        };

        let title_el = paint::tracked_text_el(
            self.title.clone(),
            font_family.clone(),
            TITLE_FONT_SIZE,
            TITLE_LINE_HEIGHT,
            FontWeight::MEDIUM,
            TITLE_FONT_SIZE * -0.01,
            look.ink,
            window,
        );

        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(HEAD_GAP)
            .min_h(HEAD_MIN_HEIGHT)
            .pt(HEAD_PAD_TOP)
            .pr(HEAD_PAD_RIGHT)
            .pb(HEAD_PAD_BOTTOM)
            .pl(HEAD_PAD_LEFT)
            .when_some(title_icon_el, |el, ic| el.child(ic))
            .child(title_el)
            .when_some(tools_el, |el, tools| el.child(tools));

        // ---- Table Header Row ----
        let st_all = state.clone();
        let all_row_ids: Vec<SharedString> = sorted_rows.iter().map(|r| r.id.clone()).collect();
        let header_check = checkbox_el(
            (self.id.clone(), "chk-all"),
            all_checked,
            mixed_checked,
            "Select all rows",
            &look,
            move |window, cx| {
                st_all.update(cx, |s, cx| {
                    let next = if all_checked {
                        HashSet::new()
                    } else {
                        all_row_ids.iter().cloned().collect()
                    };
                    s.set_checked(next, window, cx);
                });
            },
        );

        let mut head_row = TableRow::new((self.id.clone(), "thead-row"), 1)
            .flex()
            .flex_row()
            .items_stretch()
            .w(px(table_w))
            .h(ROW_HEIGHT)
            .child(
                TableHead::new((self.id.clone(), "th-chk"), 1)
                    .flex_none()
                    .w(px(CHECK_COL_WIDTH))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(header_check),
            );

        for (ci, col) in self.columns.iter().enumerate() {
            let col_w = col_widths[ci];
            let col_dir = sort.as_ref().filter(|s| s.key == col.key).map(|s| s.dir);
            let col_active = range.map(|r| ci >= r.c1 && ci <= r.c2).unwrap_or(false);
            let is_hovered = hovered_col == Some(ci);
            let st_sort = state.clone();
            let st_hover = state.clone();
            let col_key = col.key.clone();

            let th_btn = div()
                .id((self.id.clone(), format!("th-btn-{ci}")))
                .role(Role::Button)
                .flex()
                .flex_row()
                .items_center()
                .gap(TH_BTN_GAP)
                .w_full()
                .h(TH_BTN_HEIGHT)
                .px(TH_BTN_PAD_X)
                .rounded(look.control_radius)
                .bg(if is_hovered {
                    look.th_hover
                } else {
                    Hsla::transparent_black()
                })
                .text_color(if is_hovered { look.text } else { look.muted })
                .cursor_pointer()
                .on_hover(move |h, _, cx| {
                    st_hover.update(cx, |s, cx| {
                        let next = if *h {
                            Some(ci)
                        } else if s.hovered_col == Some(ci) {
                            None
                        } else {
                            s.hovered_col
                        };
                        if s.hovered_col != next {
                            s.hovered_col = next;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, _, cx| {
                    st_sort.update(cx, |s, cx| {
                        s.sort = match &s.sort {
                            Some(cur) if cur.key == col_key => match cur.dir {
                                SortDir::Asc => Some(SortSpec {
                                    key: col_key.clone(),
                                    dir: SortDir::Desc,
                                }),
                                SortDir::Desc => None,
                            },
                            _ => Some(SortSpec {
                                key: col_key.clone(),
                                dir: SortDir::Asc,
                            }),
                        };
                        cx.notify();
                    });
                })
                .when_some(col.icon.clone(), |el, ic| {
                    el.child(
                        div()
                            .flex_none()
                            .size(COL_ICON_SIZE)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_col_icon(ic, look.faint)),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_weight(FontWeight(450.))
                        .child(col.label.clone()),
                )
                .when(is_hovered || col_dir.is_some(), |el| {
                    let arrow_color = if col_dir.is_some() {
                        look.accent_ink
                    } else {
                        look.faint
                    };
                    let asc = col_dir == Some(SortDir::Asc);
                    el.child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .size(SORT_ICON_SIZE)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(sort_arrow_el(asc, arrow_color)),
                    )
                });

            head_row = head_row.child(
                TableHead::new((self.id.clone(), format!("th-{ci}")), ci + 2)
                    .flex_none()
                    .w(px(col_w))
                    .h_full()
                    .px(TH_PAD_X)
                    .border_l_1()
                    .border_color(look.grid_border)
                    .bg(if col_active {
                        look.col_active
                    } else {
                        Hsla::transparent_black()
                    })
                    .flex()
                    .items_center()
                    .child(th_btn),
            );
        }

        // ---- Table Body Rows ----
        let title_col_key = self
            .columns
            .iter()
            .find(|c| c.col_type == ColumnType::Title)
            .or_else(|| self.columns.first())
            .map(|c| c.key.clone())
            .unwrap_or_default();

        let mut body = TableBody::new((self.id.clone(), "tbody"))
            .flex()
            .flex_col()
            .w(px(table_w));

        for (ri, row) in sorted_rows.iter().enumerate() {
            let row_checked = checked.contains(&row.id);
            let row_hovered = hovered_row == Some(ri);
            let row_bg = if row_checked {
                look.selected
            } else if row_hovered {
                look.hover
            } else {
                Hsla::transparent_black()
            };

            let st_row_h = state.clone();
            let st_chk = state.clone();
            let rid = row.id.clone();
            let row_title = row.get(&title_col_key).as_raw_string();
            let chk_label = if row_title.is_empty() {
                "Select row".to_owned()
            } else {
                format!("Select {row_title}")
            };

            let row_check = checkbox_el(
                (self.id.clone(), format!("chk-{ri}")),
                row_checked,
                false,
                chk_label,
                &look,
                move |window, cx| {
                    st_chk.update(cx, |s, cx| {
                        let mut next = s.checked.clone();
                        if !next.remove(&rid) {
                            next.insert(rid.clone());
                        }
                        s.set_checked(next, window, cx);
                    });
                },
            );

            let mut tr = TableRow::new((self.id.clone(), format!("tr-{ri}")), ri + 2)
                .flex()
                .flex_row()
                .items_stretch()
                .w(px(table_w))
                .h(ROW_HEIGHT)
                .border_t_1()
                .border_color(look.grid_border)
                .bg(row_bg)
                .on_hover(move |h, _, cx| {
                    st_row_h.update(cx, |s, cx| {
                        let next = if *h {
                            Some(ri)
                        } else if s.hovered_row == Some(ri) {
                            None
                        } else {
                            s.hovered_row
                        };
                        if s.hovered_row != next {
                            s.hovered_row = next;
                            cx.notify();
                        }
                    });
                })
                .child(
                    TableCell::new((self.id.clone(), format!("td-chk-{ri}")), 1)
                        .flex_none()
                        .w(px(CHECK_COL_WIDTH))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(row_check),
                );

            for (ci, col) in self.columns.iter().enumerate() {
                let col_w = col_widths[ci];
                let coord = CellCoord { row: ri, col: ci };
                let is_active = active == Some(coord);
                let in_range = range
                    .map(|r| ri >= r.r1 && ri <= r.r2 && ci >= r.c1 && ci <= r.c2)
                    .unwrap_or(false);
                let is_editing_here = editing_cell.map(|(c, _)| c == coord).unwrap_or(false);
                let is_editing_text = editing_cell
                    .map(|(c, is_tag)| c == coord && !is_tag)
                    .unwrap_or(false);

                let cell_bg = if is_editing_here {
                    look.edit_bg
                } else if in_range && !is_active {
                    look.range
                } else {
                    Hsla::transparent_black()
                };

                let st_down = state.clone();
                let st_hover = state.clone();
                let st_measure_tag = state.clone();

                let mut td = TableCell::new((self.id.clone(), format!("td-{ri}-{ci}")), ci + 2)
                    .relative()
                    .flex_none()
                    .w(px(col_w))
                    .h_full()
                    .border_l_1()
                    .border_color(look.grid_border)
                    .bg(cell_bg)
                    .flex()
                    .items_center()
                    .when(!is_editing_text, |el| el.px(CELL_PAD_X).overflow_hidden())
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                        if is_editing_text {
                            return;
                        }
                        if ev.click_count >= 2 {
                            st_down.update(cx, |s, cx| {
                                s.dragging = false;
                                s.move_to(coord, false);
                                s.start_edit(coord, None, window, cx);
                            });
                            return;
                        }
                        st_down.update(cx, |s, cx| {
                            if s.editing.is_some() {
                                s.commit_edit(true, None, None, window, cx);
                            }
                            s.grid_focus.focus(window, cx);
                            s.move_to(coord, ev.modifiers.shift);
                            s.dragging = true;
                            cx.notify();
                        });
                    })
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            st_hover.update(cx, |s, cx| {
                                if s.dragging {
                                    if s.anchor.is_none() {
                                        s.anchor = s.active;
                                    }
                                    s.active = Some(coord);
                                    cx.notify();
                                }
                            });
                        }
                    });

                if is_editing_text {
                    let st_ed_key = state.clone();
                    td = td.child(
                        div()
                            .w_full()
                            .h_full()
                            .px(CELL_PAD_X)
                            .flex()
                            .items_center()
                            .text_size(TABLE_FONT_SIZE)
                            .line_height(TABLE_LINE_HEIGHT)
                            .text_color(look.ink)
                            .when(col.col_type == ColumnType::Number, |el| {
                                el.font_features(paint::tabular_figures())
                            })
                            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                                match ev.keystroke.key.as_str() {
                                    "escape" => {
                                        st_ed_key.update(cx, |s, cx| {
                                            s.commit_edit(false, None, None, window, cx);
                                        });
                                        cx.stop_propagation();
                                    }
                                    "tab" => {
                                        st_ed_key.update(cx, |s, cx| {
                                            s.commit_edit(true, Some((0, 1)), None, window, cx);
                                        });
                                        cx.stop_propagation();
                                    }
                                    _ => {}
                                }
                            })
                            .child(Input::new(&editor_input)),
                    );
                } else {
                    td = td.child(render_cell_content(col, row, &self.tag_tones, &look));
                    if is_editing_here {
                        // Measure cell bounds for floating tag picker positioning
                        td = td.child(
                            canvas(
                                move |bounds, _, cx| {
                                    let prev = st_measure_tag
                                        .read(cx)
                                        .editing
                                        .as_ref()
                                        .and_then(|e| e.anchor_bounds);
                                    if prev != Some(bounds) {
                                        let st = st_measure_tag.clone();
                                        cx.defer(move |cx| {
                                            st.update(cx, |s, cx| {
                                                if let Some(ed) = &mut s.editing {
                                                    ed.anchor_bounds = Some(bounds);
                                                    cx.notify();
                                                }
                                            });
                                        });
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        );
                    }
                }

                if is_active {
                    let ring_color = if grid_focused {
                        look.accent
                    } else {
                        look.active_blur
                    };
                    td = td.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(3.))
                            .border_2()
                            .border_color(ring_color),
                    );
                }

                tr = tr.child(td);
            }

            body = body.child(tr);
        }

        let table_el = Table::new((self.id.clone(), "table"))
            .accessibility_label(self.title.clone())
            .row_count(sorted_rows.len() + 1)
            .column_count(self.columns.len() + 1)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(table_w))
            .text_size(TABLE_FONT_SIZE)
            .line_height(TABLE_LINE_HEIGHT)
            .child(TableHeader::new((self.id.clone(), "thead")).child(head_row))
            .child(body);

        // ---- Grid Container with Keyboard & Drag-Up Handling ----
        let st_key = state.clone();
        let st_up = state.clone();
        let editable_flag = self.editable;
        let col_count = self.columns.len();
        let row_count = sorted_rows.len();

        let mut scroll_box = div()
            .id((self.id.clone(), "scroll"))
            .role(Role::Grid)
            .aria_label(self.title.clone())
            .track_focus(&grid_focus)
            .w_full()
            .flex()
            .flex_col()
            .when(card_inner_w < MIN_TABLE_WIDTH, |el| el.overflow_x_scroll())
            .when(dragging, |el| el.cursor_crosshair())
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                st_up.update(cx, |s, cx| {
                    if s.dragging {
                        s.dragging = false;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let st_read = st_key.read(cx);
                if st_read.editing.is_some() {
                    return;
                }
                let mods = &ev.keystroke.modifiers;
                let primary = mods.platform || mods.control;
                let key = ev.keystroke.key.as_str();

                if primary {
                    match key {
                        "z" => {
                            st_key.update(cx, |s, cx| {
                                if mods.shift {
                                    s.redo(window, cx);
                                } else {
                                    s.undo(window, cx);
                                }
                            });
                            cx.stop_propagation();
                            return;
                        }
                        "y" => {
                            st_key.update(cx, |s, cx| s.redo(window, cx));
                            cx.stop_propagation();
                            return;
                        }
                        "a" => {
                            if row_count > 0 && col_count > 0 {
                                st_key.update(cx, |s, cx| {
                                    s.anchor = Some(CellCoord { row: 0, col: 0 });
                                    s.active = Some(CellCoord {
                                        row: row_count - 1,
                                        col: col_count - 1,
                                    });
                                    cx.notify();
                                });
                            }
                            cx.stop_propagation();
                            return;
                        }
                        "c" => {
                            if let Some(tsv) = st_key.read(cx).copy_tsv() {
                                cx.write_to_clipboard(ClipboardItem::new_string(tsv));
                            }
                            cx.stop_propagation();
                            return;
                        }
                        "x" => {
                            if let Some(tsv) = st_key.read(cx).copy_tsv() {
                                cx.write_to_clipboard(ClipboardItem::new_string(tsv));
                                if editable_flag {
                                    st_key.update(cx, |s, cx| {
                                        if let Some(r) = s.selection_range() {
                                            let blank = vec![
                                                vec![String::new(); r.c2 - r.c1 + 1];
                                                r.r2 - r.r1 + 1
                                            ];
                                            s.write_matrix(
                                                CellCoord {
                                                    row: r.r1,
                                                    col: r.c1,
                                                },
                                                &blank,
                                                window,
                                                cx,
                                            );
                                        }
                                    });
                                }
                            }
                            cx.stop_propagation();
                            return;
                        }
                        "v" => {
                            if editable_flag
                                && let Some(item) = cx.read_from_clipboard()
                                && let Some(text) = item.text()
                            {
                                st_key.update(cx, |s, cx| s.paste_tsv(&text, window, cx));
                            }
                            cx.stop_propagation();
                            return;
                        }
                        _ => {}
                    }
                }

                let active = st_key.read(cx).active;
                let Some(cur) = active else {
                    if matches!(key, "up" | "down" | "left" | "right" | "enter")
                        && row_count > 0
                        && col_count > 0
                    {
                        st_key.update(cx, |s, cx| {
                            s.move_to(CellCoord { row: 0, col: 0 }, false);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    return;
                };

                let handled = match key {
                    "up" => {
                        let r = if primary {
                            0
                        } else {
                            cur.row.saturating_sub(1)
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: r,
                                    col: cur.col,
                                },
                                mods.shift,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "down" => {
                        let r = if primary {
                            row_count.saturating_sub(1)
                        } else {
                            (cur.row + 1).min(row_count.saturating_sub(1))
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: r,
                                    col: cur.col,
                                },
                                mods.shift,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "left" => {
                        let c = if primary {
                            0
                        } else {
                            cur.col.saturating_sub(1)
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: cur.row,
                                    col: c,
                                },
                                mods.shift,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "right" => {
                        let c = if primary {
                            col_count.saturating_sub(1)
                        } else {
                            (cur.col + 1).min(col_count.saturating_sub(1))
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: cur.row,
                                    col: c,
                                },
                                mods.shift,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "home" => {
                        let r = if primary { 0 } else { cur.row };
                        st_key.update(cx, |s, cx| {
                            s.move_to(CellCoord { row: r, col: 0 }, mods.shift);
                            cx.notify();
                        });
                        true
                    }
                    "end" => {
                        let r = if primary {
                            row_count.saturating_sub(1)
                        } else {
                            cur.row
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: r,
                                    col: col_count.saturating_sub(1),
                                },
                                mods.shift,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "tab" => {
                        let c = if mods.shift {
                            cur.col.saturating_sub(1)
                        } else {
                            (cur.col + 1).min(col_count.saturating_sub(1))
                        };
                        st_key.update(cx, |s, cx| {
                            s.move_to(
                                CellCoord {
                                    row: cur.row,
                                    col: c,
                                },
                                false,
                            );
                            cx.notify();
                        });
                        true
                    }
                    "enter" | "f2" => {
                        st_key.update(cx, |s, cx| s.start_edit(cur, None, window, cx));
                        true
                    }
                    "escape" => {
                        st_key.update(cx, |s, cx| {
                            s.anchor = None;
                            cx.notify();
                        });
                        true
                    }
                    "delete" | "backspace" => {
                        if editable_flag {
                            st_key.update(cx, |s, cx| {
                                if let Some(r) = s.selection_range() {
                                    let blank =
                                        vec![vec![String::new(); r.c2 - r.c1 + 1]; r.r2 - r.r1 + 1];
                                    s.write_matrix(
                                        CellCoord {
                                            row: r.r1,
                                            col: r.c1,
                                        },
                                        &blank,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        }
                        true
                    }
                    _ => {
                        let key_char = ev.keystroke.key_char.as_deref().unwrap_or(key);
                        if !primary
                            && !mods.alt
                            && key_char.chars().count() == 1
                            && st_key
                                .read(cx)
                                .last_columns
                                .get(cur.col)
                                .map(|c| c.col_type != ColumnType::Tag)
                                .unwrap_or(false)
                        {
                            let s_init = key_char.to_owned();
                            st_key.update(cx, |s, cx| s.start_edit(cur, Some(s_init), window, cx));
                            true
                        } else {
                            false
                        }
                    }
                };
                if handled {
                    cx.stop_propagation();
                }
            })
            .child(table_el);

        if sorted_rows.is_empty() {
            scroll_box = scroll_box.child(
                div()
                    .w_full()
                    .p(px(24.))
                    .flex()
                    .justify_center()
                    .text_size(TABLE_FONT_SIZE)
                    .line_height(px(17.))
                    .text_color(look.muted)
                    .child("No rows yet"),
            );
        }

        let card = div()
            .bg(look.card)
            .border_1()
            .border_color(look.card_border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .child(scroll_box);

        // ---- Footer ----
        let left_foot: AnyElement = if !checked.is_empty() {
            let st_del = state.clone();
            let st_del_h = state.clone();
            let st_clr = state.clone();
            let st_clr_h = state.clone();
            div()
                .id((self.id.clone(), "bulk-status"))
                .role(Role::Status)
                .pl(px(10.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.))
                .text_size(TABLE_FONT_SIZE)
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(div().mr(px(6.)).child(format!(
                    "{} selected",
                    paint::format_grouped(checked.len() as u64)
                )))
                .when(self.editable, |el| {
                    el.child(
                        div()
                            .id((self.id.clone(), "bulk-del"))
                            .role(Role::Button)
                            .h(ADD_HEIGHT)
                            .px(ADD_PAD_X)
                            .rounded(look.control_radius)
                            .bg(if hovered_delete {
                                look.danger_wash
                            } else {
                                Hsla::transparent_black()
                            })
                            .text_size(TABLE_FONT_SIZE)
                            .font_weight(FontWeight::NORMAL)
                            .text_color(if hovered_delete {
                                look.danger_hover
                            } else {
                                look.danger
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(ADD_GAP)
                            .cursor_pointer()
                            .on_hover(move |h, _, cx| {
                                st_del_h.update(cx, |s, cx| {
                                    if s.hovered_delete != *h {
                                        s.hovered_delete = *h;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(move |_, window, cx| {
                                st_del.update(cx, |s, cx| s.delete_selected(window, cx));
                            })
                            .child(trash_icon_el(if hovered_delete {
                                look.danger_hover
                            } else {
                                look.danger
                            }))
                            .child("Delete"),
                    )
                })
                .child(
                    div()
                        .id((self.id.clone(), "bulk-clear"))
                        .role(Role::Button)
                        .h(ADD_HEIGHT)
                        .px(ADD_PAD_X)
                        .rounded(look.control_radius)
                        .bg(if hovered_clear {
                            look.wash_soft
                        } else {
                            Hsla::transparent_black()
                        })
                        .text_size(TABLE_FONT_SIZE)
                        .font_weight(FontWeight::NORMAL)
                        .text_color(if hovered_clear { look.ink } else { look.muted })
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .on_hover(move |h, _, cx| {
                            st_clr_h.update(cx, |s, cx| {
                                if s.hovered_clear != *h {
                                    s.hovered_clear = *h;
                                    cx.notify();
                                }
                            });
                        })
                        .on_click(move |_, window, cx| {
                            st_clr.update(cx, |s, cx| s.set_checked(HashSet::new(), window, cx));
                        })
                        .child("Clear"),
                )
                .into_any_element()
        } else if self.editable {
            let st_add = state.clone();
            let st_add_h = state.clone();
            div()
                .id((self.id.clone(), "add-row"))
                .role(Role::Button)
                .h(ADD_HEIGHT)
                .px(ADD_PAD_X)
                .rounded(look.control_radius)
                .bg(if hovered_add {
                    look.wash_soft
                } else {
                    Hsla::transparent_black()
                })
                .text_size(TABLE_FONT_SIZE)
                .text_color(if hovered_add { look.ink } else { look.muted })
                .flex()
                .flex_row()
                .items_center()
                .gap(ADD_GAP)
                .cursor_pointer()
                .on_hover(move |h, _, cx| {
                    st_add_h.update(cx, |s, cx| {
                        if s.hovered_add != *h {
                            s.hovered_add = *h;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, window, cx| {
                    st_add.update(cx, |s, cx| s.add_row(window, cx));
                })
                .child(plus_icon_el(if hovered_add {
                    look.ink
                } else {
                    look.muted
                }))
                .child("Add row")
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let summary_text = compute_summary(range, active, &sorted_rows, &self.columns)
            .unwrap_or_else(|| {
                if self.editable {
                    "Double-click a cell to edit".to_owned()
                } else {
                    String::new()
                }
            });

        let foot = div()
            .min_h(FOOT_MIN_HEIGHT)
            .pt(FOOT_PAD_TOP)
            .pr(FOOT_PAD_RIGHT)
            .pb(FOOT_PAD_BOTTOM)
            .pl(FOOT_PAD_LEFT)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(left_foot)
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(SUMMARY_FONT_SIZE)
                    .text_color(look.muted)
                    .font_features(paint::tabular_figures())
                    .child(summary_text),
            );

        // ---- Floating Tag Picker Overlay ----
        let tag_overlay = editing_tag_info.and_then(|(_cell, opts, current, bounds)| {
            let bounds = bounds?;
            let min_w = (f32::from(bounds.size.width) - 12.).max(160.);
            let pos = point(bounds.left() + px(6.), bounds.top() + px(4.));
            let st_out = state.clone();

            let mut list = div()
                .id((self.id.clone(), "tag-picker"))
                .role(Role::ListBox)
                .min_w(px(min_w))
                .p(px(4.))
                .rounded(look.pop_radius)
                .bg(look.pop_bg)
                .shadow(look.pop_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, window, cx| {
                    st_out.update(cx, |s, cx| s.commit_edit(false, None, None, window, cx));
                });

            for (oi, opt) in opts.into_iter().enumerate() {
                let is_sel = opt == current;
                let st_pick = state.clone();
                let picked = opt.to_string();
                let hover_bg = look.option_hover;
                list = list.child(
                    div()
                        .id((self.id.clone(), format!("tag-opt-{oi}")))
                        .role(Role::ListBoxOption)
                        .aria_selected(is_sel)
                        .h(px(30.))
                        .px(px(10.))
                        .rounded(look.control_radius)
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .font_weight(if is_sel {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_sel { look.accent_ink } else { look.text })
                        .hover(move |s| s.bg(hover_bg))
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            st_pick.update(cx, |s, cx| {
                                s.commit_edit(true, None, Some(picked.clone()), window, cx);
                            });
                        })
                        .child(opt),
                );
            }

            Some(deferred(anchored().position(pos).child(list)).with_priority(1))
        });

        let st_measure = state.clone();
        let measure_layer = canvas(
            move |bounds, _, cx| {
                let w = f32::from(bounds.size.width);
                if w > 0. {
                    let prev = st_measure.read(cx).measured_width;
                    if prev.map(|p| (p - w).abs() > 0.5).unwrap_or(true) {
                        let st = st_measure.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.measured_width = Some(w);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let mut root = div()
            .id(self.id)
            .relative()
            .min_w_0()
            .bg(look.tray)
            .p(TRAY_PAD)
            .rounded(look.tray_radius)
            .font_family(font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(measure_layer)
            .child(head)
            .child(card)
            .child(foot)
            .when_some(tag_overlay, |el, pop| el.child(pop));

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full();
        }

        root
    }
}

fn compute_summary(
    range: Option<CellRange>,
    active: Option<CellCoord>,
    rows: &[DataRow],
    columns: &[DataColumn],
) -> Option<String> {
    let range = range?;
    let active = active?;
    let count_cells = (range.r2 - range.r1 + 1) * (range.c2 - range.c1 + 1);
    if count_cells == 1 {
        return Some(format!("{}{}", col_letter(active.col), active.row + 1));
    }
    let mut values = 0u64;
    let mut sum = 0.0f64;
    let mut has_num = false;
    for r in range.r1..=range.r2 {
        let Some(row) = rows.get(r) else {
            continue;
        };
        for c in range.c1..=range.c2 {
            let Some(col) = columns.get(c) else {
                continue;
            };
            let v = row.get(&col.key);
            if !v.is_empty() {
                values += 1;
            }
            if col.col_type == ColumnType::Number
                && let Some(n) = v.as_number()
            {
                has_num = true;
                sum += n;
            }
        }
    }
    let noun = if values == 1 { "value" } else { "values" };
    if has_num {
        Some(format!(
            "{} {noun} · Sum {}",
            paint::format_grouped(values),
            format_table_number(sum)
        ))
    } else {
        Some(format!("{} {noun}", paint::format_grouped(values)))
    }
}

fn render_cell_content(
    col: &DataColumn,
    row: &DataRow,
    tag_tones: &HashMap<SharedString, TagTone>,
    look: &Look,
) -> AnyElement {
    let val = row.get(&col.key);
    match col.col_type {
        ColumnType::Title => {
            let text = val.as_raw_string();
            let empty = text.is_empty();
            let logo = if let Some(bi) = &row.logo {
                div()
                    .flex_none()
                    .size(LOGO_SIZE)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path(bi.0.clone())
                            .size(LOGO_SIZE)
                            .text_color(look.ink),
                    )
            } else {
                div()
                    .flex_none()
                    .size(LOGO_SIZE)
                    .rounded(LOGO_RADIUS)
                    .bg(look.grid_empty)
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(NAME_GAP)
                .min_w_0()
                .w_full()
                .child(logo)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(if empty { look.faint } else { look.ink })
                        .child(if empty { "Untitled".to_owned() } else { text }),
                )
                .into_any_element()
        }
        ColumnType::Tag => {
            let text = val.as_raw_string();
            if text.is_empty() {
                return div().into_any_element();
            }
            let tone = tag_tones
                .get(text.as_str())
                .copied()
                .unwrap_or(TagTone::Blue);
            let tl = look.tag(tone);
            div()
                .relative()
                .max_w_full()
                .py(TAG_PAD_Y)
                .px(TAG_PAD_X)
                .rounded(look.tag_radius)
                .bg(tl.bg)
                .text_size(TAG_FONT_SIZE)
                .font_weight(FontWeight(450.))
                .line_height(TAG_LINE_HEIGHT)
                .text_color(tl.fg)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(look.tag_radius)
                        .border_1()
                        .border_color(tl.ring),
                )
                .into_any_element()
        }
        ColumnType::Link => {
            let raw = val.as_raw_string();
            if raw.is_empty() {
                return div().into_any_element();
            }
            let display = strip_url_scheme(&raw).to_owned();
            div()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(look.text)
                .border_b_1()
                .border_color(look.underline)
                .child(display)
                .into_any_element()
        }
        ColumnType::Number => {
            if val.is_empty() {
                return div().into_any_element();
            }
            let text = match val.as_number() {
                Some(n) => col
                    .format
                    .as_ref()
                    .map(|f| f(n))
                    .unwrap_or_else(|| format_table_number(n)),
                None => val.as_raw_string(),
            };
            div()
                .min_w_0()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(look.text)
                .font_features(paint::tabular_figures())
                .child(text)
                .into_any_element()
        }
        ColumnType::Text => {
            let text = val.as_raw_string();
            if text.is_empty() {
                return div().into_any_element();
            }
            div()
                .min_w_0()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(look.text)
                .font_features(paint::tabular_figures())
                .child(text)
                .into_any_element()
        }
    }
}

fn checkbox_el(
    id: impl Into<ElementId>,
    checked: bool,
    mixed: bool,
    label: impl Into<SharedString>,
    look: &Look,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let filled = checked || mixed;
    let toggled = if mixed {
        Toggled::Mixed
    } else if checked {
        Toggled::True
    } else {
        Toggled::False
    };
    let hover_border = look.check_border_hover;
    let mark_color = look.check_mark;

    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.into())
        .aria_toggled(toggled)
        .flex_none()
        .size(CHECK_SIZE)
        .rounded(CHECK_RADIUS)
        .border_1()
        .border_color(if filled {
            look.check_fill
        } else {
            look.check_border
        })
        .bg(if filled {
            look.check_fill
        } else {
            look.check_bg
        })
        .when(!filled, |el| {
            el.hover(move |s| s.border_color(hover_border))
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_toggle(window, cx);
        })
        .when(filled, |el| el.child(check_mark_el(mixed, mark_color)))
        .into_any_element()
}

fn pt(bounds: Bounds<Pixels>, scale: f32, x: f32, y: f32) -> Point<Pixels> {
    bounds.origin + point(px(x * scale), px(y * scale))
}

fn check_mark_el(mixed: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let mut pb = PathBuilder::stroke(px(1.8 * s));
            if mixed {
                pb.move_to(pt(bounds, s, 4.5, 8.));
                pb.line_to(pt(bounds, s, 11.5, 8.));
            } else {
                pb.move_to(pt(bounds, s, 4.25, 8.25));
                pb.line_to(pt(bounds, s, 6.75, 10.75));
                pb.line_to(pt(bounds, s, 11.75, 5.25));
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(CHECK_MARK_SIZE)
    .into_any_element()
}

fn plus_icon_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(pt(bounds, s, 8., 3.));
            pb.line_to(pt(bounds, s, 8., 13.));
            pb.move_to(pt(bounds, s, 3., 8.));
            pb.line_to(pt(bounds, s, 13., 8.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(14.))
    .into_any_element()
}

fn trash_icon_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(bounds, s, 3., 4.5));
            pb.line_to(pt(bounds, s, 13., 4.5));
            pb.move_to(pt(bounds, s, 6.5, 4.5));
            pb.line_to(pt(bounds, s, 6.5, 3.));
            pb.line_to(pt(bounds, s, 9.5, 3.));
            pb.line_to(pt(bounds, s, 9.5, 4.5));
            pb.move_to(pt(bounds, s, 4.5, 4.5));
            pb.line_to(pt(bounds, s, 5.1, 13.));
            pb.line_to(pt(bounds, s, 10.9, 13.));
            pb.line_to(pt(bounds, s, 11.5, 4.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(14.))
    .into_any_element()
}

fn undo_icon_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(bounds, s, 5.5, 3.5));
            pb.line_to(pt(bounds, s, 2.5, 6.5));
            pb.line_to(pt(bounds, s, 5.5, 9.5));
            pb.move_to(pt(bounds, s, 2.5, 6.5));
            pb.line_to(pt(bounds, s, 9.5, 6.5));
            pb.arc_to(
                point(px(4. * s), px(4. * s)),
                px(0.),
                false,
                true,
                pt(bounds, s, 9.5, 14.5),
            );
            pb.line_to(pt(bounds, s, 7., 14.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(TOOL_ICON_SIZE)
    .into_any_element()
}

fn redo_icon_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(bounds, s, 10.5, 3.5));
            pb.line_to(pt(bounds, s, 13.5, 6.5));
            pb.line_to(pt(bounds, s, 10.5, 9.5));
            pb.move_to(pt(bounds, s, 13.5, 6.5));
            pb.line_to(pt(bounds, s, 6.5, 6.5));
            pb.arc_to(
                point(px(4. * s), px(4. * s)),
                px(0.),
                false,
                false,
                pt(bounds, s, 6.5, 14.5),
            );
            pb.line_to(pt(bounds, s, 9., 14.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(TOOL_ICON_SIZE)
    .into_any_element()
}

fn sort_arrow_el(asc: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let ry = if asc { 12. - y } else { y };
                pt(bounds, s, x, ry)
            };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(6., 2.5));
            pb.line_to(p(6., 9.5));
            pb.move_to(p(3.5, 7.));
            pb.line_to(p(6., 9.5));
            pb.line_to(p(8.5, 7.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(SORT_ICON_SIZE)
    .into_any_element()
}

fn render_col_icon(icon: ColumnIcon, color: Hsla) -> AnyElement {
    match icon {
        ColumnIcon::Asset(bi) => svg()
            .path(bi.0)
            .size(COL_ICON_SIZE)
            .text_color(color)
            .into_any_element(),
        other => canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let s = f32::from(bounds.size.width) / 16.;
                let mut pb = PathBuilder::stroke(px(1.3 * s));
                match other {
                    ColumnIcon::Text => {
                        for &(y, x2) in &[(4., 13.), (7., 13.), (10., 13.), (13., 9.)] {
                            pb.move_to(pt(bounds, s, 3., y));
                            pb.line_to(pt(bounds, s, x2, y));
                        }
                    }
                    ColumnIcon::Tag => {
                        for &(x, y) in &[(3., 3.), (9., 3.), (3., 9.), (9., 9.)] {
                            pb.move_to(pt(bounds, s, x, y));
                            pb.line_to(pt(bounds, s, x + 4., y));
                            pb.line_to(pt(bounds, s, x + 4., y + 4.));
                            pb.line_to(pt(bounds, s, x, y + 4.));
                            pb.close();
                        }
                    }
                    ColumnIcon::Link => {
                        pb.move_to(pt(bounds, s, 6.5, 9.5));
                        pb.line_to(pt(bounds, s, 9.5, 6.5));
                        pb.move_to(pt(bounds, s, 7.25, 4.75));
                        pb.line_to(pt(bounds, s, 8.25, 3.75));
                        pb.arc_to(
                            point(px(2.5 * s), px(2.5 * s)),
                            px(0.),
                            false,
                            true,
                            pt(bounds, s, 11.75, 7.25),
                        );
                        pb.line_to(pt(bounds, s, 10.75, 8.25));
                        pb.move_to(pt(bounds, s, 8.75, 11.25));
                        pb.line_to(pt(bounds, s, 7.75, 12.25));
                        pb.arc_to(
                            point(px(2.5 * s), px(2.5 * s)),
                            px(0.),
                            false,
                            true,
                            pt(bounds, s, 4.25, 8.75),
                        );
                        pb.line_to(pt(bounds, s, 5.25, 7.75));
                    }
                    ColumnIcon::Calendar => {
                        pb.move_to(pt(bounds, s, 3., 4.5));
                        pb.line_to(pt(bounds, s, 13., 4.5));
                        pb.line_to(pt(bounds, s, 13., 13.5));
                        pb.line_to(pt(bounds, s, 3., 13.5));
                        pb.close();
                        pb.move_to(pt(bounds, s, 3., 7.5));
                        pb.line_to(pt(bounds, s, 13., 7.5));
                        pb.move_to(pt(bounds, s, 6., 2.5));
                        pb.line_to(pt(bounds, s, 6., 5.5));
                        pb.move_to(pt(bounds, s, 10., 2.5));
                        pb.line_to(pt(bounds, s, 10., 5.5));
                    }
                    ColumnIcon::Asset(_) => {}
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            },
        )
        .size(COL_ICON_SIZE)
        .into_any_element(),
    }
}

fn title_badge_icon_el() -> AnyElement {
    let badge_blue = paint::hex(0x2f6bff);
    let white = paint::hex(0xffffff);
    div()
        .flex_none()
        .size(TITLE_ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let s = f32::from(bounds.size.width) / 20.;
                    // Rounded square x=2 y=2 w=16 h=16 rx=4.5
                    let mut bg = PathBuilder::fill();
                    let r = 4.5;
                    let k = 0.552_284_8 * r;
                    let (x, y, w, h) = (2., 2., 16., 16.);
                    bg.move_to(pt(bounds, s, x + r, y));
                    bg.line_to(pt(bounds, s, x + w - r, y));
                    bg.cubic_bezier_to(
                        pt(bounds, s, x + w, y + r),
                        pt(bounds, s, x + w - r + k, y),
                        pt(bounds, s, x + w, y + r - k),
                    );
                    bg.line_to(pt(bounds, s, x + w, y + h - r));
                    bg.cubic_bezier_to(
                        pt(bounds, s, x + w - r, y + h),
                        pt(bounds, s, x + w, y + h - r + k),
                        pt(bounds, s, x + w - r + k, y + h),
                    );
                    bg.line_to(pt(bounds, s, x + r, y + h));
                    bg.cubic_bezier_to(
                        pt(bounds, s, x, y + h - r),
                        pt(bounds, s, x + r - k, y + h),
                        pt(bounds, s, x, y + h - r + k),
                    );
                    bg.line_to(pt(bounds, s, x, y + r));
                    bg.cubic_bezier_to(
                        pt(bounds, s, x + r, y),
                        pt(bounds, s, x, y + r - k),
                        pt(bounds, s, x + r - k, y),
                    );
                    bg.close();
                    if let Ok(path) = bg.build() {
                        window.paint_path(path, badge_blue);
                    }
                    let mut fg = PathBuilder::stroke(px(1.4 * s));
                    fg.move_to(pt(bounds, s, 6., 7.5));
                    fg.line_to(pt(bounds, s, 14., 7.5));
                    fg.move_to(pt(bounds, s, 6., 10.));
                    fg.line_to(pt(bounds, s, 14., 10.));
                    fg.move_to(pt(bounds, s, 6., 12.5));
                    fg.line_to(pt(bounds, s, 11., 12.5));
                    if let Ok(path) = fg.build() {
                        window.paint_path(path, white);
                    }
                },
            )
            .size(TITLE_ICON_SIZE),
        )
        .into_any_element()
}
