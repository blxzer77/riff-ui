//! Combobox: story cells matching `stories/combobox.json` plus a live demo.

use gpui_kit::*;
use riff_ui::combobox::{Combobox, ComboboxIcon, ComboboxOption, ComboboxPinState};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "stageWidth",
    "stageHeight",
    "label",
    "placeholder",
    "multiple",
    "defaultValue",
    "defaultOpen",
    "maxVisibleTags",
    "creatable",
    "emptyText",
    "disabled",
    "options",
];

fn parse_hex_color(s: &str) -> Option<Hsla> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(
        Rgba {
            r: f32::from(r) / 255.,
            g: f32::from(g) / 255.,
            b: f32::from(b) / 255.,
            a: 1.,
        }
        .into(),
    )
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let raw_opts = props
        .objects("options")
        .ok_or_else(|| "missing options array".to_owned())?;
    let mut options = Vec::with_capacity(raw_opts.len());
    for obj in raw_opts {
        let value = obj
            .str("value")
            .ok_or_else(|| "option missing value".to_owned())?;
        let label = obj.str("label").unwrap_or(value);
        let mut opt = ComboboxOption::new(value.to_owned(), label.to_owned());
        if let Some(hint) = obj.str("hint") {
            opt = opt.hint(hint.to_owned());
        }
        if obj.bool("avatar") {
            opt = opt.avatar_initials();
        } else if let Some(url) = obj.str("avatar") {
            opt = opt.avatar_url(url.to_owned());
        }
        if let Some(col) = obj.str("color").and_then(parse_hex_color) {
            opt = opt.color(col);
        }
        if let Some(icon) = obj.str("icon") {
            opt = opt.icon(ComboboxIcon::path(format!("icons/{icon}.svg")));
        }
        if let Some(group) = obj.str("group") {
            opt = opt.group(group.to_owned());
        }
        if let Some(kw) = obj.str("keywords") {
            opt = opt.keywords(kw.to_owned());
        }
        options.push(opt);
    }

    let open = props.bool("defaultOpen");
    let mut cbx = Combobox::new(SharedString::from(format!("story-cbx-{id}"))).options(options);
    if let Some(w) = props.f32("width").or_else(|| props.f32("stageWidth")) {
        cbx = cbx.w(px(w));
    }
    if let Some(label) = props.str("label") {
        cbx = cbx.label(label.to_owned());
    }
    if let Some(ph) = props.str("placeholder") {
        cbx = cbx.placeholder(ph.to_owned());
    }
    if !props.bool_or("multiple", true) {
        cbx = cbx.multiple(false);
    }
    if let Some(vals) = props.strings("defaultValue") {
        cbx = cbx.default_value(vals.into_iter().map(str::to_owned));
    }
    if let Some(max) = props.i64("maxVisibleTags") {
        cbx = cbx.max_visible_tags(max.max(0) as usize);
    }
    if props.bool("creatable") {
        cbx = cbx.creatable(true);
    }
    if let Some(empty) = props.str("emptyText") {
        cbx = cbx.empty_text(empty.to_owned());
    }
    if props.bool("disabled") {
        cbx = cbx.disabled(true);
    }
    if open {
        cbx = cbx.default_open(true).inline(true);
    }
    if pin.state.is_some() || open {
        cbx = cbx.force_state(ComboboxPinState {
            hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
            focused: pin.state == Some(PinnedState::Focus),
            open,
        });
    }
    if let Some(at) = pin.freeze {
        cbx = cbx.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        Ok(div().w(px(sw)).h(px(sh)).child(cbx).into_any_element())
    } else {
        Ok(cbx.into_any_element())
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    reviewers: Vec<SharedString>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            reviewers: vec![SharedString::from("maya")],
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
            .w(px(380.))
            .child(
                Combobox::new("demo-cbx-reviewers")
                    .label("Reviewers")
                    .placeholder("Search or create…")
                    .creatable(true)
                    .max_visible_tags(3)
                    .options([
                        ComboboxOption::new("maya", "Maya Chen")
                            .hint("Product Designer")
                            .avatar_initials()
                            .group("Design"),
                        ComboboxOption::new("sara", "Sara Okafor")
                            .hint("Staff Engineer")
                            .avatar_initials()
                            .group("Engineering"),
                        ComboboxOption::new("elif", "Elif Yilmaz")
                            .hint("Head of Product")
                            .avatar_initials()
                            .group("Product"),
                        ComboboxOption::new("bug", "Bug fix")
                            .color(theme.red)
                            .group("Labels"),
                    ])
                    .value(self.reviewers.iter().cloned())
                    .on_change(move |vals, _, _, cx| {
                        let next = vals.to_vec();
                        _ = weak.update(cx, |this, cx| {
                            this.reviewers = next;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                        "selected=[{}]",
                        self.reviewers
                            .iter()
                            .map(|s| s.as_ref())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )))
    }
}
