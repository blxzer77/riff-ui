//! Breadcrumb: story cells matching `stories/breadcrumb.json` plus a live demo.

use gpui_kit::*;
use riff_ui::breadcrumb::{Breadcrumb, BreadcrumbItem, BreadcrumbPin, BreadcrumbSeparator};
use riff_ui::button::ButtonIcon;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "items",
    "separator",
    "maxItems",
    "width",
    "pinCrumb",
    "pinMore",
];

fn icon_path(name: &str) -> Result<ButtonIcon, String> {
    let valid = matches!(name, "house" | "folder" | "file" | "globe" | "layers");
    if !valid {
        return Err(format!("unknown icon {name:?}"));
    }
    Ok(ButtonIcon::path(format!("icons/{name}.svg")))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_items = props
        .objects("items")
        .ok_or_else(|| "missing items prop".to_owned())?;
    let mut items = Vec::with_capacity(raw_items.len());
    for raw in raw_items {
        let label = raw
            .str("label")
            .ok_or_else(|| "item missing label".to_owned())?;
        let mut item = BreadcrumbItem::new(label.to_owned());
        if let Some(href) = raw.str("href") {
            item = item.href(href.to_owned());
        }
        if let Some(ic) = raw.str("icon") {
            item = item.icon(icon_path(ic)?);
        }
        items.push(item);
    }

    let mut bc = Breadcrumb::new(SharedString::from(format!("story-bcr-{id}")), items);
    if let Some(sep) = props.str("separator") {
        bc = match sep {
            "chevron" => bc.separator(BreadcrumbSeparator::Chevron),
            "slash" => bc.separator(BreadcrumbSeparator::Slash),
            other => bc.separator(BreadcrumbSeparator::Custom(other.to_owned().into())),
        };
    }
    if let Some(max_items) = props.i64("maxItems") {
        bc = bc.max_items(max_items.max(1) as usize);
    }
    if let Some(w) = props.f32("width") {
        bc = bc.w(px(w));
    }

    let mut bpin = BreadcrumbPin::default();
    let pin_more = props.bool("pinMore");
    let pin_crumb = props.i64("pinCrumb").map(|v| v.max(0) as usize);
    match pin.state {
        Some(PinnedState::Hover | PinnedState::Active) => {
            if pin_more {
                bpin.more_hover = true;
                bpin.hover_all_links = true;
            }
            if let Some(idx) = pin_crumb {
                bpin.hover_crumb = Some(idx);
            } else if !pin_more {
                bpin.hover_crumb = Some(0);
            }
        }
        Some(PinnedState::Focus) => {
            if pin_more {
                bpin.more_focus = true;
            }
            if let Some(idx) = pin_crumb {
                bpin.focus_crumb = Some(idx);
            } else if !pin_more {
                bpin.focus_crumb = Some(0);
            }
        }
        None => {}
    }
    bc = bc.pin(bpin);

    Ok(bc.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    trail: Vec<(&'static str, &'static str)>,
    last_nav: String,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            trail: vec![
                ("Acme", "/"),
                ("Engineering", "/eng"),
                ("Agents", "/eng/agents"),
                ("Code reviewer", "/eng/agents/reviewer"),
                ("Runs", "/eng/agents/reviewer/runs"),
                (
                    "PR #418 — Fix retry backoff",
                    "/eng/agents/reviewer/runs/418",
                ),
            ],
            last_nav: "Click any crumb or open the … menu".to_owned(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();
        let items: Vec<BreadcrumbItem> = self
            .trail
            .iter()
            .enumerate()
            .map(|(idx, (label, href))| {
                let weak = weak.clone();
                let label_s = (*label).to_owned();
                let mut item = BreadcrumbItem::new(*label)
                    .href(*href)
                    .on_click(move |_, cx| {
                        let msg = format!("Navigated to {label_s} (level {})", idx + 1);
                        let _ = weak.update(cx, |this, cx| {
                            this.last_nav = msg;
                            cx.notify();
                        });
                    });
                if idx == 0 {
                    item = item.icon(ButtonIcon::path("icons/house.svg"));
                }
                item
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(Breadcrumb::new("demo-breadcrumb", items).max_items(4))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(self.last_nav.clone()),
            )
    }
}
