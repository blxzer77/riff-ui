//! Side Folder: story cells matching `stories/side-folder.json` plus a live
//! interactive demo with hover, pinned-hover, size, and reduced-motion toggles.

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::side_folder::{SideFolder, SideFolderPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(360.0);
    let mut folder = SideFolder::new(SharedString::from(format!("story-sf-{id}"))).w(px(width));
    if let Some(label) = props.str("label") {
        folder = folder.label(label.to_owned());
    }

    let hovered_pin =
        matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)).then_some(true);
    if hovered_pin.is_some() || pin.freeze.is_some() {
        folder = folder.pin(SideFolderPin {
            hovered: hovered_pin,
            freeze: pin.freeze,
        });
    }

    Ok(folder.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::new()).into());

const WIDTHS: [(&str, f32); 3] = [("Compact", 240.0), ("Default", 360.0), ("Wide", 480.0)];

struct Demo {
    width_idx: usize,
    pinned_hover: bool,
    reduce_motion: bool,
}

impl Demo {
    fn new() -> Self {
        Self {
            width_idx: 1,
            pinned_hover: false,
            reduce_motion: false,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let (size_name, width) = WIDTHS[self.width_idx];

        let w_size = cx.entity().downgrade();
        let w_pin = cx.entity().downgrade();
        let w_motion = cx.entity().downgrade();

        let mut folder = SideFolder::new("sf-demo-folder")
            .w(px(width))
            .reduce_motion(self.reduce_motion);
        if self.pinned_hover {
            folder = folder.pin(SideFolderPin {
                hovered: Some(true),
                freeze: None,
            });
        }

        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .font_family(theme.font_family.clone())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        Button::new("sf-demo-size")
                            .secondary()
                            .small()
                            .label(format!("Size: {size_name} ({:.0}px)", width))
                            .on_click(move |_, _, cx| {
                                let _ = w_size.update(cx, |this, cx| {
                                    this.width_idx = (this.width_idx + 1) % WIDTHS.len();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sf-demo-hover")
                            .secondary()
                            .small()
                            .label(if self.pinned_hover {
                                "State: Pinned Hover"
                            } else {
                                "State: Live Hover"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = w_pin.update(cx, |this, cx| {
                                    this.pinned_hover = !this.pinned_hover;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sf-demo-motion")
                            .secondary()
                            .small()
                            .label(if self.reduce_motion {
                                "Motion: Reduced"
                            } else {
                                "Motion: Smooth"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = w_motion.update(cx, |this, cx| {
                                    this.reduce_motion = !this.reduce_motion;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .overflow_hidden()
                    .child(folder),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child("Hover the folder to hinge open the frosted front pocket and fan out the three paper sheets."),
            )
    }
}
