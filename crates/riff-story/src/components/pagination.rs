//! Pagination: story cells matching `stories/pagination.json` plus a live demo.

use gpui_kit::*;
use riff_ui::pagination::{Pagination, PaginationPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "page",
    "total",
    "pageSize",
    "pageCount",
    "pageSizes",
    "siblings",
    "compact",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let page = props
        .i64("page")
        .ok_or_else(|| "missing page prop".to_owned())?
        .max(1) as usize;

    let mut pgn = Pagination::new(SharedString::from(format!("story-pgn-{id}")), page);
    if let Some(total) = props.i64("total") {
        pgn = pgn.total(total.max(0) as usize);
    }
    if let Some(page_size) = props.i64("pageSize") {
        pgn = pgn.page_size(page_size.max(1) as usize);
    }
    if let Some(page_count) = props.i64("pageCount") {
        pgn = pgn.page_count(page_count.max(1) as usize);
    }
    if let Some(siblings) = props.i64("siblings") {
        pgn = pgn.siblings(siblings.max(0) as usize);
    }
    if props.bool("compact") {
        pgn = pgn.compact(true);
    }
    if props.bool("disabled") {
        pgn = pgn.disabled(true);
    }
    if let Some(w) = props.f32("width") {
        pgn = pgn.w(px(w));
    }
    if props.keys().any(|k| k == "pageSizes") {
        // Read array of numbers via raw serde if present:
        let sizes = read_usize_list(props, "pageSizes")?;
        pgn = pgn.page_sizes(sizes);
    }

    if matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)) {
        pgn = pgn.pin(PaginationPin {
            hover_all: true,
            ..Default::default()
        });
    }

    Ok(pgn.into_any_element())
}

fn read_usize_list(props: &Props, key: &str) -> Result<Vec<usize>, String> {
    // Props doesn't expose raw arrays of ints yet; let's check via helper or add Props::i64s!
    props
        .i64s(key)
        .map(|v| {
            v.into_iter()
                .filter(|&n| n > 0)
                .map(|n| n as usize)
                .collect()
        })
        .ok_or_else(|| format!("{key} must be an array of integers"))
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    page: usize,
    page_size: usize,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 25,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_p = cx.entity().downgrade();
        let weak_s = cx.entity().downgrade();
        let page = self.page;
        let page_size = self.page_size;

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .max_w(px(760.))
            .child(
                Pagination::new("demo-pagination", page)
                    .total(1284)
                    .page_size(page_size)
                    .page_sizes([25, 50, 100])
                    .on_page_change(move |next, _, cx| {
                        let _ = weak_p.update(cx, |this, cx| {
                            this.page = next;
                            cx.notify();
                        });
                    })
                    .on_page_size_change(move |next, _, cx| {
                        let _ = weak_s.update(cx, |this, cx| {
                            this.page_size = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Page {page} · {page_size} rows per page")),
            )
    }
}
