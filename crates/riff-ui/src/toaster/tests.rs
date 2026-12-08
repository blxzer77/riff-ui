use std::time::Duration;

use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window};

use crate::theme::{ThemeMode, set_mode};

use super::{ToastAction, ToastItem, ToastKind, ToastPosition, Toaster, ToasterStore};

struct Host {
    expand: bool,
    position: ToastPosition,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Toaster::new("ts-test")
            .position(self.position)
            .expand(self.expand)
            .freeze_motion_at(Duration::from_millis(400))
            .toasts([
                ToastItem::success("t1", "Draft saved")
                    .description("Q3 Board Report · all changes kept"),
                ToastItem::new("t2", "File moved to trash")
                    .description("Budget-2027.xlsx")
                    .action(ToastAction::new("Undo")),
                ToastItem::loading("t3", "Uploading report…")
                    .description("Q3-Board-Report.pdf · 4.2 MB"),
            ])
    }
}

#[test]
fn store_pushes_updates_and_dismisses_toasts() {
    let mut store = ToasterStore::new();
    let id = store.push(ToastItem::loading("up", "Uploading…"));
    assert_eq!(id.as_ref(), "up");
    assert_eq!(store.items().len(), 1);

    assert!(store.update("up", |t| {
        t.kind = ToastKind::Success;
        t.title = "Uploaded".into();
    }));
    assert_eq!(store.items()[0].kind, ToastKind::Success);
    assert_eq!(store.items()[0].title.as_ref(), "Uploaded");

    assert!(store.dismiss("up"));
    assert!(store.items().is_empty());
}

#[gpui_kit::test]
fn renders_toaster_stacked_and_expanded_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for (expand, position) in [
            (false, ToastPosition::BottomRight),
            (true, ToastPosition::TopCenter),
        ] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host { expand, position });
            vcx.run_until_parked();
        }
    }
}
