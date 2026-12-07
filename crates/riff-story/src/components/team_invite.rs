//! Team Invite: story cells + live looping demo.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui_kit::*;
use riff_ui::team_invite::{TeamInvite, TeamInviteAvatar, TeamInvitePin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "freezeMs", "label"];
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

fn sample_avatars() -> [TeamInviteAvatar; 3] {
    [
        TeamInviteAvatar::new().src(sample_photo()).name("Ava"),
        TeamInviteAvatar::new().src(sample_photo()).name("Liam"),
        TeamInviteAvatar::new().src(sample_photo()).name("Maya"),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let width = props.f32("width").unwrap_or(480.0);
    let freeze = props
        .i64("freezeMs")
        .map(|ms| Duration::from_millis(ms.max(0) as u64))
        .or(pin.freeze);

    let mut el = TeamInvite::new(cid, sample_avatars()).width(px(width));
    if let Some(label) = props.str("label") {
        el = el.label(label.to_owned());
    }
    if let Some(at) = freeze {
        el = el.pin(TeamInvitePin { freeze: Some(at) });
    }
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(540.))
            .child(TeamInvite::new("ti-demo", sample_avatars()).width(px(540.)))
    }
}
