//! SegmentedControl: story cells matching `stories/segmented-control.json` plus a live demo.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use riff_ui::segmented_control::{
    SegmentIcon, SegmentOption, SegmentedControl, SegmentedControlPinState, SegmentedControlSize,
    SegmentedControlVariant,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "options",
    "defaultValue",
    "size",
    "variant",
    "fullWidth",
    "kind",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => SegmentedControlSize::Md,
        Some("sm") => SegmentedControlSize::Sm,
        Some("lg") => SegmentedControlSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };
    let variant = match props.str("variant") {
        None | Some("tray") => SegmentedControlVariant::Tray,
        Some("underline") => SegmentedControlVariant::Underline,
        Some(other) => return Err(format!("unknown variant {other:?}")),
    };

    let raw_opts = props
        .objects("options")
        .ok_or_else(|| "missing options array".to_owned())?;

    let mut options = Vec::with_capacity(raw_opts.len());
    for obj in raw_opts {
        let value = obj
            .str("value")
            .ok_or_else(|| "option missing value".to_owned())?;
        let label = obj.str("label").unwrap_or("");
        let mut opt = SegmentOption::new(value.to_owned(), label.to_owned());
        if let Some(icon) = obj.str("icon") {
            opt = opt.icon(SegmentIcon::path(format!("icons/{icon}.svg")));
        }
        if let Some(s) = obj
            .str("count")
            .map(str::to_owned)
            .or_else(|| obj.i64("count").map(|n| n.to_string()))
        {
            opt = opt.count(s);
        }
        if let Some(badge) = obj.str("badge") {
            opt = opt.badge(badge.to_owned());
        }
        if obj.bool("disabled") {
            opt = opt.disabled(true);
        }
        if let Some(a11y) = obj.str("ariaLabel") {
            opt = opt.accessibility_label(a11y.to_owned());
        }
        options.push(opt);
    }

    let mut sc = SegmentedControl::new(SharedString::from(format!("story-seg-{id}")))
        .options(options)
        .size(size)
        .variant(variant);
    if let Some(w) = props.f32("width") {
        sc = sc.w(px(w));
    }
    if let Some(dv) = props.str("defaultValue") {
        sc = sc.default_value(dv.to_owned());
    }
    if props.bool("fullWidth") {
        sc = sc.full_width(true);
    }
    if props.bool("disabled") {
        sc = sc.disabled(true);
    }
    if let Some(state) = pin.state {
        sc = sc.force_state(SegmentedControlPinState {
            hovered_index: matches!(state, PinnedState::Hover).then_some(1),
            active: state == PinnedState::Active,
            focused_index: (state == PinnedState::Focus).then_some(0),
        });
    }
    if let Some(at) = pin.freeze {
        sc = sc.freeze_motion_at(at);
    }

    Ok(sc.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    view: String,
    tab: String,
    billing: String,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            view: "grid".to_owned(),
            tab: "overview".to_owned(),
            billing: "yearly".to_owned(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(360.))
            .child(
                SegmentedControl::new("demo-seg-view")
                    .options([
                        SegmentOption::new("grid", "Grid").icon(IconName::LayoutGrid),
                        SegmentOption::new("list", "List").icon(IconName::List),
                        SegmentOption::new("code", "Code").icon(IconName::Code),
                    ])
                    .value(self.view.clone())
                    .on_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.view = v.to_owned();
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                SegmentedControl::new("demo-seg-tabs")
                    .underline()
                    .options([
                        SegmentOption::new("overview", "Overview"),
                        SegmentOption::new("runs", "Runs").count("14"),
                        SegmentOption::new("settings", "Settings"),
                    ])
                    .value(self.tab.clone())
                    .on_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.tab = v.to_owned();
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                SegmentedControl::new("demo-seg-billing")
                    .full_width(true)
                    .options([
                        SegmentOption::new("monthly", "Monthly"),
                        SegmentOption::new("yearly", "Yearly").badge("Save 20%"),
                    ])
                    .value(self.billing.clone())
                    .on_change(move |v, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.billing = v.to_owned();
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "view={} · tab={} · billing={}",
                self.view, self.tab, self.billing
            )))
    }
}
