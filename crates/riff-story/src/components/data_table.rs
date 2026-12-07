//! DataTable: story cells matching `stories/data-table.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::ButtonIcon;
use riff_ui::data_table::{
    ColumnIcon, ColumnType, ColumnWidth, DataColumn, DataRow, DataTable, TableTitleIcon, TagTone,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width", "title", "icon", "columns", "rows", "tagTones", "editable",
];

fn icon_asset(name: &str) -> Result<ButtonIcon, String> {
    let valid = matches!(
        name,
        "table-2"
            | "type"
            | "layout-grid"
            | "link"
            | "calendar"
            | "pen-tool"
            | "layers"
            | "triangle"
            | "sparkles"
            | "video"
    );
    if !valid {
        return Err(format!("unknown data-table icon {name:?}"));
    }
    Ok(ButtonIcon::path(format!("icons/{name}.svg")))
}

fn parse_col_type(s: &str) -> Result<ColumnType, String> {
    match s {
        "title" => Ok(ColumnType::Title),
        "tag" => Ok(ColumnType::Tag),
        "link" => Ok(ColumnType::Link),
        "number" => Ok(ColumnType::Number),
        "text" => Ok(ColumnType::Text),
        other => Err(format!("unknown column type {other:?}")),
    }
}

fn parse_width(s: &str) -> Result<ColumnWidth, String> {
    if let Some(pct) = s.strip_suffix('%') {
        let v: f32 = pct
            .parse()
            .map_err(|_| format!("invalid percent width {s:?}"))?;
        Ok(ColumnWidth::Percent(v))
    } else if let Some(p) = s.strip_suffix("px") {
        let v: f32 = p.parse().map_err(|_| format!("invalid px width {s:?}"))?;
        Ok(ColumnWidth::Pixels(v))
    } else {
        Err(format!("unsupported width {s:?}"))
    }
}

fn parse_tone(s: &str) -> Result<TagTone, String> {
    match s {
        "blue" => Ok(TagTone::Blue),
        "violet" => Ok(TagTone::Violet),
        "pink" => Ok(TagTone::Pink),
        "green" => Ok(TagTone::Green),
        "amber" => Ok(TagTone::Amber),
        "gray" => Ok(TagTone::Gray),
        other => Err(format!("unknown tag tone {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let title = props
        .str("title")
        .ok_or_else(|| "missing title prop".to_owned())?;
    let raw_cols = props
        .objects("columns")
        .ok_or_else(|| "missing columns prop".to_owned())?;
    let raw_rows = props
        .objects("rows")
        .ok_or_else(|| "missing rows prop".to_owned())?;

    let mut columns = Vec::with_capacity(raw_cols.len());
    for raw in raw_cols {
        let key = raw
            .str("key")
            .ok_or_else(|| "column missing key".to_owned())?;
        let label = raw.str("label").unwrap_or("");
        let mut col = DataColumn::new(key.to_owned(), label.to_owned())
            .editable(raw.bool_or("editable", true));
        if let Some(t) = raw.str("type") {
            col = col.col_type(parse_col_type(t)?);
        }
        if let Some(ic) = raw.str("icon") {
            col = col.icon(icon_asset(ic)?);
        }
        if let Some(w_str) = raw.str("width") {
            col = col.width(parse_width(w_str)?);
        } else if let Some(w_px) = raw.f32("width") {
            col = col.width(ColumnWidth::Pixels(w_px));
        }
        if let Some(opts) = raw.strings("options") {
            col = col.options(opts.into_iter().map(str::to_owned));
        }
        columns.push(col);
    }

    let mut rows = Vec::with_capacity(raw_rows.len());
    for raw in raw_rows {
        let rid = raw.str("id").ok_or_else(|| "row missing id".to_owned())?;
        let mut row = DataRow::new(rid.to_owned());
        if let Some(logo) = raw.str("logo") {
            row = row.logo(icon_asset(logo)?);
        }
        for col in &columns {
            if let Some(s) = raw.str(&col.key) {
                row = row.set(col.key.clone(), s.to_owned());
            } else if let Some(n) = raw.i64(&col.key) {
                row = row.set(col.key.clone(), n);
            } else if let Some(f) = raw.f32(&col.key) {
                row = row.set(col.key.clone(), f as f64);
            }
        }
        rows.push(row);
    }

    let mut dt = DataTable::new(
        SharedString::from(format!("story-dt-{id}")),
        title.to_owned(),
        columns,
        rows,
    )
    .editable(props.bool_or("editable", true));

    if let Some(ic) = props.str("icon") {
        dt = dt.icon(icon_asset(ic)?);
    }
    if let Some(raw_tones) = props.object("tagTones") {
        let mut tones = Vec::new();
        for k in raw_tones.keys() {
            let val = raw_tones
                .str(k)
                .ok_or_else(|| format!("tag tone for {k:?} must be string"))?;
            tones.push((k.to_owned(), parse_tone(val)?));
        }
        dt = dt.tag_tones(tones);
    }
    if let Some(w) = props.f32("width") {
        dt = dt.w(px(w));
    }

    Ok(dt.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    row_count: usize,
    selected_count: usize,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            row_count: 5,
            selected_count: 0,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_r = cx.entity().downgrade();
        let weak_s = cx.entity().downgrade();
        let row_count = self.row_count;
        let selected_count = self.selected_count;

        let cols = vec![
            DataColumn::new("tool", "Tool")
                .col_type(ColumnType::Title)
                .icon(ColumnIcon::Text)
                .width(ColumnWidth::Percent(28.)),
            DataColumn::new("category", "Category")
                .col_type(ColumnType::Tag)
                .icon(ColumnIcon::Tag)
                .options(["Design", "Issue tracking", "Hosting", "Website", "Video"])
                .width(ColumnWidth::Percent(24.)),
            DataColumn::new("website", "Website")
                .col_type(ColumnType::Link)
                .icon(ColumnIcon::Link),
            DataColumn::new("seats", "Seats")
                .col_type(ColumnType::Number)
                .width(ColumnWidth::Percent(14.)),
            DataColumn::new("renews", "Renews")
                .col_type(ColumnType::Text)
                .icon(ColumnIcon::Calendar)
                .width(ColumnWidth::Percent(18.)),
        ];

        let rows = vec![
            DataRow::new("figma")
                .logo(ButtonIcon::path("icons/pen-tool.svg"))
                .set("tool", "Figma")
                .set("category", "Design")
                .set("website", "https://figma.com")
                .set("seats", 24_i64)
                .set("renews", "Mar 12, 2026"),
            DataRow::new("linear")
                .logo(ButtonIcon::path("icons/layers.svg"))
                .set("tool", "Linear")
                .set("category", "Issue tracking")
                .set("website", "https://linear.app")
                .set("seats", 48_i64)
                .set("renews", "Jan 4, 2026"),
            DataRow::new("vercel")
                .logo(ButtonIcon::path("icons/triangle.svg"))
                .set("tool", "Vercel")
                .set("category", "Hosting")
                .set("website", "https://vercel.com")
                .set("seats", 16_i64)
                .set("renews", "Aug 21, 2026"),
            DataRow::new("framer")
                .logo(ButtonIcon::path("icons/sparkles.svg"))
                .set("tool", "Framer")
                .set("category", "Website")
                .set("website", "https://framer.com")
                .set("seats", 8_i64)
                .set("renews", "May 2, 2026"),
            DataRow::new("loom")
                .logo(ButtonIcon::path("icons/video.svg"))
                .set("tool", "Loom")
                .set("category", "Video")
                .set("website", "https://loom.com")
                .set("seats", 32_i64)
                .set("renews", "Nov 18, 2026"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .max_w(px(760.))
            .child(
                DataTable::new("demo-data-table", "Design Stack", cols, rows)
                    .icon(TableTitleIcon::Badge)
                    .tag_tones([
                        ("Design", TagTone::Violet),
                        ("Issue tracking", TagTone::Blue),
                        ("Hosting", TagTone::Gray),
                        ("Website", TagTone::Pink),
                        ("Video", TagTone::Green),
                    ])
                    .on_rows_change(move |updated, _, cx| {
                        let count = updated.len();
                        let _ = weak_r.update(cx, |this, cx| {
                            this.row_count = count;
                            cx.notify();
                        });
                    })
                    .on_selection_change(move |ids, _, cx| {
                        let count = ids.len();
                        let _ = weak_s.update(cx, |this, cx| {
                            this.selected_count = count;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!(
                        "Rows: {row_count} · Checked: {selected_count} · Click/drag cells, double-click or press Enter to edit, Ctrl+Z/Y to undo/redo"
                    )),
            )
    }
}
