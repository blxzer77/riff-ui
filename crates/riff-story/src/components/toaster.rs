use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::button::{Button, ButtonIcon};
use riff_ui::toaster::{ToastAction, ToastItem, ToastPosition, Toaster, ToasterStore};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

pub const DEMO: Option<DemoFn> = Some(demo);

fn build_preset(preset: &str) -> Result<Vec<ToastItem>, String> {
    let dur = Duration::from_millis(4000);
    Ok(match preset {
        "default" => vec![
            ToastItem::new("d1", "Link copied")
                .description("Ready to paste in chat")
                .duration(dur),
        ],
        "success" => vec![
            ToastItem::success("s1", "Draft saved")
                .description("Q3 Board Report · all changes kept")
                .duration(dur),
        ],
        "error" => vec![
            ToastItem::error("e1", "Couldn't sync")
                .description("Google Drive didn't respond. Try again in a minute.")
                .duration(dur),
        ],
        "info" => vec![
            ToastItem::info("i1", "New version ready")
                .description("Reload when you have a moment")
                .duration(dur),
        ],
        "loading" => vec![
            ToastItem::loading("l1", "Uploading report…")
                .description("Q3-Board-Report.pdf · 4.2 MB"),
        ],
        "action" => vec![
            ToastItem::new("a1", "File moved to trash")
                .description("Budget-2027.xlsx")
                .icon(ButtonIcon::path("icons/trash.svg"))
                .action(ToastAction::new("Undo"))
                .duration(dur),
        ],
        "stack" => vec![
            ToastItem::success("st1", "Draft saved")
                .description("Q3 Board Report · all changes kept")
                .duration(dur),
            ToastItem::new("st2", "File moved to trash")
                .description("Budget-2027.xlsx")
                .action(ToastAction::new("Undo"))
                .duration(dur),
            ToastItem::loading("st3", "Uploading report…")
                .description("Q3-Board-Report.pdf · 4.2 MB"),
        ],
        other => return Err(format!("unknown preset {other:?}")),
    })
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    props.only(&["preset", "expand", "hairline"])?;
    let preset = props.str("preset").unwrap_or("success");
    let expand = props.bool("expand");
    let hairline = props.bool_or("hairline", true);
    let toasts = build_preset(preset)?;

    let mut toaster = Toaster::new(gpui_kit::SharedString::from(format!("toaster-{id}")))
        .inline(true)
        .position(ToastPosition::TopCenter)
        .expand(expand)
        .hairline(hairline)
        .toasts(toasts);

    if pin.state == Some(PinnedState::Hover) {
        toaster = toaster.pinned_hover(true);
    }
    if let Some(at) = pin.freeze {
        toaster = toaster.freeze_motion_at(at);
    }

    let height = if preset == "stack" {
        if expand { 260. } else { 120. }
    } else {
        96.
    };

    Ok(div()
        .w(px(396.))
        .h(px(height))
        .pt(px(12.))
        .flex()
        .justify_center()
        .items_start()
        .child(toaster)
        .into_any_element())
}

struct Demo {
    store: ToasterStore,
    seq: usize,
}

impl Demo {
    fn new() -> Self {
        let mut store = ToasterStore::new();
        store.push(
            ToastItem::success("init-1", "Draft saved")
                .description("Q3 Board Report · all changes kept"),
        );
        Self { store, seq: 1 }
    }
}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("btn-save")
                            .label("Save draft")
                            .secondary()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.seq += 1;
                                this.store.push(
                                    ToastItem::success(format!("s-{}", this.seq), "Draft saved")
                                        .description("Q3 Board Report · all changes kept"),
                                );
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("btn-err")
                            .label("Trigger error")
                            .secondary()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.seq += 1;
                                this.store.push(
                                    ToastItem::error(format!("e-{}", this.seq), "Couldn't sync")
                                        .description("Google Drive didn't respond."),
                                );
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("btn-clear")
                            .label("Clear all")
                            .ghost()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.dismiss_all();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Toaster::new("toaster-demo")
                    .inline(true)
                    .position(ToastPosition::TopCenter)
                    .toasts(self.store.items().iter().cloned()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo::new()).into()
}
