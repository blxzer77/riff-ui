//! FilterMenu: story cells matching `stories/filter-menu.json` plus a live demo.

use std::collections::HashMap;

use gpui_kit::*;
use riff_ui::filter_menu::{FilterGroup, FilterMenu, FilterOption, FilterValue};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "groups",
    "defaultValue",
    "defaultOpen",
    "title",
    "hints",
];

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let raw_groups = props
        .objects("groups")
        .ok_or_else(|| "missing groups array".to_owned())?;
    let mut groups = Vec::with_capacity(raw_groups.len());
    for g in raw_groups {
        let gid = g.str("id").ok_or_else(|| "group missing id".to_owned())?;
        let label = g.str("label").unwrap_or("");
        let raw_opts = g.objects("options").unwrap_or_default();
        let mut opts = Vec::with_capacity(raw_opts.len());
        for o in raw_opts {
            let oid = o.str("id").ok_or_else(|| "option missing id".to_owned())?;
            let olabel = o.str("label").unwrap_or("");
            opts.push(FilterOption::new(oid.to_owned(), olabel.to_owned()));
        }
        let mut fg = FilterGroup::new(gid.to_owned(), label.to_owned(), opts);
        if let Some(pfx) = g.str("chipPrefix") {
            fg = fg.chip_prefix(pfx.to_owned());
        }
        groups.push(fg);
    }

    let mut fm = FilterMenu::new(SharedString::from(format!("story-fm-{id}")), groups.clone());
    if let Some(w) = props.f32("width") {
        fm = fm.w(px(w));
    }
    if let Some(title) = props.str("title") {
        fm = fm.title(title.to_owned());
    }
    if props.keys().any(|k| k == "hints") {
        fm = fm.hints(props.bool_or("hints", true));
    }
    if let Some(open_list) = props.strings("defaultOpen") {
        fm = fm.default_open(open_list.into_iter().map(str::to_owned));
    }
    if let Some(dv) = props.object("defaultValue") {
        let mut map: FilterValue = HashMap::new();
        for g in &groups {
            if let Some(ids) = dv.strings(g.id.as_ref()) {
                map.insert(
                    g.id.clone(),
                    ids.into_iter()
                        .map(|s| SharedString::from(s.to_owned()))
                        .collect(),
                );
            }
        }
        fm = fm.default_value(map);
    }

    Ok(fm.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    picked: FilterValue,
}

impl Default for Demo {
    fn default() -> Self {
        let mut picked = HashMap::new();
        picked.insert(
            SharedString::from("status"),
            vec![SharedString::from("open")],
        );
        Self { picked }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();
        let groups = vec![
            FilterGroup::new(
                "status",
                "Status",
                [
                    FilterOption::new("open", "Open"),
                    FilterOption::new("review", "In review"),
                    FilterOption::new("blocked", "Blocked"),
                ],
            ),
            FilterGroup::new(
                "priority",
                "Priority",
                [
                    FilterOption::new("urgent", "Urgent"),
                    FilterOption::new("high", "High"),
                    FilterOption::new("normal", "Normal"),
                ],
            )
            .chip_prefix("Priority: "),
            FilterGroup::new(
                "assignee",
                "Assignee",
                [
                    FilterOption::new("maya", "Maya Chen"),
                    FilterOption::new("leo", "Leo Park"),
                ],
            ),
        ];

        let total: usize = self.picked.values().map(Vec::len).sum();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                FilterMenu::new("demo-filter-menu", groups)
                    .value(self.picked.clone())
                    .on_change(move |val, _, cx| {
                        let next = val.clone();
                        let _ = weak.update(cx, |this, cx| {
                            this.picked = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("{total} active filter(s)")),
            )
    }
}
