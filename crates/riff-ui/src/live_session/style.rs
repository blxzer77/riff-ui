//! Layout constants for [`crate::live_session`], matching riff-uiux's
//! `live-session.tsx` CSS (`--ui-lss-gap`, `--ui-lss-stream-w`,
//! `--ui-lss-side-w`, and the `860px` container breakpoint).

use gpui_kit::{Pixels, px};

pub(crate) const GAP: Pixels = px(16.);
pub(crate) const STREAM_MAX_W: Pixels = px(640.);
pub(crate) const SIDE_W: Pixels = px(360.);
pub(crate) const DEFAULT_WIDTH: Pixels = px(1016.);
pub(crate) const STACK_BP: Pixels = px(860.);
pub(crate) const MIN_MAIN_HEIGHT: Pixels = px(360.);
pub(crate) const DEFAULT_MAX_HEIGHT: Pixels = px(560.);
pub(crate) const MIN_SCROLL_HEIGHT: Pixels = px(120.);

/// Initial vertical chrome estimate for `CollaborationStream` outside its
/// scrollable body: tray padding (8px) + top bar (40px) + optional composer (102px).
pub(crate) const STREAM_CHROME_WITH_COMPOSER: Pixels = px(150.);
pub(crate) const STREAM_CHROME_NO_COMPOSER: Pixels = px(48.);

pub(crate) const CONTEXT_CELLS: usize = 120;
pub(crate) const CONTEXT_COLUMNS: usize = 30;
