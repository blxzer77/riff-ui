//! Dropzone: story cells matching `stories/dropzone.json` plus a live demo.

use gpui_kit::*;
use riff_ui::dropzone::{Dropzone, DropzoneItem, DropzonePinState};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "accept",
    "maxSize",
    "hint",
    "dragging",
    "defaultItems",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut dz = Dropzone::new(SharedString::from(format!("story-dz-{id}")));
    if let Some(w) = props.f32("width") {
        dz = dz.w(px(w));
    }
    if let Some(exts) = props.strings("accept") {
        dz = dz.accept(exts.into_iter().map(str::to_owned));
    }
    if let Some(max) = props.i64("maxSize") {
        dz = dz.max_size(Some(max.max(0) as u64));
    }
    if let Some(hint) = props.str("hint") {
        dz = dz.hint(hint.to_owned());
    }
    if let Some(raw_items) = props.objects("defaultItems") {
        let mut items = Vec::with_capacity(raw_items.len());
        for obj in raw_items {
            let iid = obj.str("id").ok_or_else(|| "item missing id".to_owned())?;
            let name = obj
                .str("name")
                .ok_or_else(|| "item missing name".to_owned())?;
            let size = obj.i64("size").unwrap_or(0).max(0) as u64;
            let progress = obj.f32("progress").unwrap_or(0.);
            let item = match obj.str("status") {
                Some("done") => DropzoneItem::done(iid.to_owned(), name.to_owned(), size),
                Some("error") => DropzoneItem::error(
                    iid.to_owned(),
                    name.to_owned(),
                    size,
                    progress,
                    obj.str("error").unwrap_or("Upload failed").to_owned(),
                    obj.bool("retryable"),
                ),
                _ => DropzoneItem::uploading(iid.to_owned(), name.to_owned(), size, progress),
            };
            items.push(item);
        }
        dz = dz.default_items(items);
    }

    let dragging = props.bool("dragging");
    if pin.state.is_some() || dragging {
        dz = dz.force_state(DropzonePinState {
            area_hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
            area_focused: pin.state == Some(PinnedState::Focus),
            dragging_count: if dragging { 2 } else { 0 },
        });
    }
    if let Some(at) = pin.freeze {
        dz = dz.freeze_motion_at(at);
    }

    Ok(dz.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    count: usize,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                Dropzone::new("demo-dropzone")
                    .accept([".pdf", ".png", ".jpg", ".xlsx"])
                    .autoplay(true)
                    .on_change(move |items, _, cx| {
                        let len = items.len();
                        let _ = weak.update(cx, |this, cx| {
                            this.count = len;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("{} item(s) in queue", self.count)),
            )
    }
}
