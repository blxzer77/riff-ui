//! ProfileMenu: story cells matching `stories/profile-menu.json` plus a live demo.

use std::sync::{Arc, OnceLock};

use gpui_kit::*;
use riff_ui::button::ButtonIcon;
use riff_ui::profile_menu::{
    ProfileBuiltinIcon, ProfileItemIcon, ProfileMenu, ProfileMenuItem, ProfileMenuPin, ProfileSetup,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "name", "email", "photo", "items", "setup"];
const ITEM_PROPS: &[&str] = &["id", "label", "icon", "badge"];
const SETUP_PROPS: &[&str] = &["done", "total", "next"];

const SAMPLE_PHOTO_BYTES: &[u8] = include_bytes!("../../assets/sample-avatar.png");

fn sample_photo() -> ImageSource {
    static RENDER: OnceLock<Arc<RenderImage>> = OnceLock::new();
    ImageSource::Custom(Arc::new(|_, cx| {
        if let Some(cached) = RENDER.get() {
            return Some(Ok(cached.clone()));
        }
        let img = Image::from_bytes(ImageFormat::Png, SAMPLE_PHOTO_BYTES.to_vec());
        match img.to_image_data(cx.svg_renderer()) {
            Ok(data) => {
                let data = RENDER.get_or_init(|| data).clone();
                Some(Ok(data))
            }
            Err(err) => Some(Err(err.into())),
        }
    }))
}

fn parse_icon(name: &str) -> Result<ProfileItemIcon, String> {
    match name {
        "settings" => Ok(ProfileBuiltinIcon::Settings.into()),
        "language" => Ok(ProfileBuiltinIcon::Language.into()),
        "docs" => Ok(ProfileBuiltinIcon::Docs.into()),
        "apps" => Ok(ProfileBuiltinIcon::Apps.into()),
        "logout" => Ok(ProfileBuiltinIcon::Logout.into()),
        "bell" | "mail" | "user" => Ok(ButtonIcon::path(format!("icons/{name}.svg")).into()),
        other => Err(format!("unknown profile-menu icon {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let name = props.str("name").unwrap_or("");
    let email = props.str("email").unwrap_or("");

    let mut menu = ProfileMenu::new(
        SharedString::from(format!("story-pm-{id}")),
        name.to_owned(),
        email.to_owned(),
    );

    if props.bool("photo") {
        menu = menu.avatar_image(sample_photo());
    }

    if let Some(raw_items) = props.objects("items") {
        let mut items = Vec::with_capacity(raw_items.len());
        for raw in raw_items {
            if let Some(unknown) = raw.keys().find(|k| !ITEM_PROPS.contains(k)) {
                return Err(format!("unknown item prop {unknown:?}"));
            }
            let item_id = raw.str("id").ok_or_else(|| "item missing id".to_owned())?;
            let label = raw.str("label").unwrap_or("");
            let mut item = ProfileMenuItem::new(item_id.to_owned(), label.to_owned());
            if let Some(ic) = raw.str("icon") {
                item = item.icon(parse_icon(ic)?);
            }
            if let Some(badge) = raw.str("badge") {
                item = item.badge(badge.to_owned());
            }
            items.push(item);
        }
        menu = menu.items(items);
    }

    if let Some(raw_setup) = props.object("setup") {
        if let Some(unknown) = raw_setup.keys().find(|k| !SETUP_PROPS.contains(k)) {
            return Err(format!("unknown setup prop {unknown:?}"));
        }
        let done = raw_setup.i64("done").unwrap_or(0).max(0) as usize;
        let total = raw_setup.i64("total").unwrap_or(0).max(0) as usize;
        let mut setup = ProfileSetup::new(done, total);
        if let Some(next) = raw_setup.str("next") {
            setup = setup.next(next.to_owned());
        }
        menu = menu.setup(setup);
    }

    if let Some(w) = props.f32("width") {
        menu = menu.w(px(w));
    }

    menu = match pin.state {
        Some(PinnedState::Hover) => menu.pin(ProfileMenuPin {
            hover_all: true,
            hover_next: true,
            ..Default::default()
        }),
        Some(PinnedState::Active) => menu.pin(ProfileMenuPin {
            hover_all: true,
            active_all: true,
            ..Default::default()
        }),
        Some(PinnedState::Focus) => menu.pin(ProfileMenuPin {
            focus_item: Some(0),
            ..Default::default()
        }),
        None => menu,
    };

    Ok(menu.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    done: usize,
    last_action: String,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            done: 3,
            last_action: "None yet".to_owned(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let done = self.done;
        let last_action = self.last_action.clone();

        let make_item = |id: &'static str,
                         label: &'static str,
                         icon: ProfileBuiltinIcon,
                         badge: Option<&'static str>| {
            let weak = cx.entity().downgrade();
            let mut item = ProfileMenuItem::new(id, label)
                .icon(icon)
                .on_select(move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.last_action = format!("Selected {label}");
                        cx.notify();
                    });
                });
            if let Some(b) = badge {
                item = item.badge(b);
            }
            item
        };

        let weak_cont = cx.entity().downgrade();
        let next_step = match done {
            0..=3 => "Add a profile photo",
            4 => "Enable two-factor auth",
            _ => "All done",
        };

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ProfileMenu::new(
                    "demo-profile-menu",
                    "Lena Hartmann",
                    "lena.hartmann@fastmail.com",
                )
                .items(vec![
                    make_item("settings", "Settings", ProfileBuiltinIcon::Settings, None),
                    make_item("language", "Language", ProfileBuiltinIcon::Language, None),
                    make_item("docs", "Docs", ProfileBuiltinIcon::Docs, None),
                    make_item("apps", "Apps", ProfileBuiltinIcon::Apps, Some("New")),
                    make_item("logout", "Logout", ProfileBuiltinIcon::Logout, None),
                ])
                .setup(
                    ProfileSetup::new(done, 5)
                        .next(next_step)
                        .on_continue(move |_, cx| {
                            let _ = weak_cont.update(cx, |this, cx| {
                                this.done = (this.done + 1).min(5);
                                this.last_action = format!("Completed setup step {}/5", this.done);
                                cx.notify();
                            });
                        }),
                ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Last event: {last_action}")),
            )
    }
}
