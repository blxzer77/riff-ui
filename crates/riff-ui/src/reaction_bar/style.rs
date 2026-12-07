use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::theme::RiffTheme;

pub(crate) const BTN_HEIGHT: Pixels = px(42.);
pub(crate) const BTN_MIN_WIDTH: Pixels = px(42.);
pub(crate) const ICON_SIZE: Pixels = px(22.);
pub(crate) const PILL_RADIUS: Pixels = px(25.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub surface: Hsla,
    pub subtle: Hsla,
    pub ink: Hsla,
    pub like: Hsla,
    pub comment: Hsla,
    pub repost: Hsla,
    pub share: Hsla,
    pub shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        Self {
            surface: theme.surface,
            subtle: theme.subtle,
            ink: theme.ink,
            like: theme.pink,
            comment: theme.blue,
            repost: theme.purple,
            share: theme.ink,
            shadow: theme.shadow_card.clone(),
        }
    }
}
