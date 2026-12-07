//! riff-uiux `Dropzone`: drag-and-drop file upload tray with fanned document stack,
//! colored extension badges, determinate progress bars with remaining-time estimates,
//! validation errors, retry/remove actions, clear-all footer, and autoplay preview.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, ExternalPaths, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::paint::{self, Fill, Scale, tabular_figures};
use crate::theme::RiffTheme;
use style::{DropzoneLook, MAX_WIDTH, STACK_HEIGHT, STACK_WIDTH, ext_badge_color};

/// Upload lifecycle status of a single [`DropzoneItem`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UploadStatus {
    #[default]
    Uploading,
    Done,
    Error,
}

/// One queued, uploading, completed, or failed file item.
#[derive(Clone, Debug, PartialEq)]
pub struct DropzoneItem {
    pub id: SharedString,
    pub name: SharedString,
    pub size: u64,
    pub status: UploadStatus,
    pub progress: f32,
    pub error: Option<SharedString>,
    pub retryable: bool,
    pub started_at: Option<Instant>,
}

impl DropzoneItem {
    /// Creates an item in `Uploading` status.
    pub fn uploading(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        size: u64,
        progress: f32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size,
            status: UploadStatus::Uploading,
            progress: progress.clamp(0., 1.),
            error: None,
            retryable: false,
            started_at: None,
        }
    }

    /// Creates an already completed item.
    pub fn done(id: impl Into<SharedString>, name: impl Into<SharedString>, size: u64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size,
            status: UploadStatus::Done,
            progress: 1.,
            error: None,
            retryable: false,
            started_at: None,
        }
    }

    /// Creates a failed item with optional retry button.
    pub fn error(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        size: u64,
        progress: f32,
        msg: impl Into<SharedString>,
        retryable: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size,
            status: UploadStatus::Error,
            progress: progress.clamp(0., 1.),
            error: Some(msg.into()),
            retryable,
            started_at: None,
        }
    }
}

/// Pinned visual state used by riff-story captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropzonePinState {
    pub area_hovered: bool,
    pub area_focused: bool,
    pub dragging_count: usize,
}

type ItemsCb = Rc<dyn Fn(&[DropzoneItem], &mut Window, &mut App)>;

/// Drag-and-drop multi-file uploader matching riff-uiux's tray & card layout.
#[derive(IntoElement)]
pub struct Dropzone {
    id: ElementId,
    accept: Vec<SharedString>,
    max_size: Option<u64>,
    hint: Option<SharedString>,
    default_items: Vec<DropzoneItem>,
    items: Option<Vec<DropzoneItem>>,
    width: Option<Pixels>,
    autoplay: bool,
    on_change: Option<ItemsCb>,
    pin_state: Option<DropzonePinState>,
    freeze_at: Option<Duration>,
}

struct DropzoneController {
    focus_handle: FocusHandle,
    initialized: bool,
    own_items: Vec<DropzoneItem>,
    area_hovered: bool,
    dragging_count: usize,
    seq: usize,
    last_tick: Instant,
}

/// Human-readable byte size (`1.4 MB`, `240 KB`, `512 B`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = 1024. * 1024.;
    const GB: f64 = 1024. * 1024. * 1024.;
    let b = bytes as f64;
    if b < KB {
        format!("{}\u{00a0}B", bytes)
    } else if b < MB {
        format!(
            "{}\u{00a0}KB",
            paint::format_grouped((b / KB).round() as u64)
        )
    } else if b < GB {
        if b < 10. * MB {
            format!("{:.1}\u{00a0}MB", b / MB)
        } else {
            format!("{:.0}\u{00a0}MB", b / MB)
        }
    } else {
        format!("{:.1}\u{00a0}GB", b / GB)
    }
}

fn format_eta(secs_left: f32) -> String {
    if !secs_left.is_finite() {
        "starting".to_owned()
    } else if secs_left < 1. {
        "almost done".to_owned()
    } else if secs_left < 60. {
        format!("{}s left", secs_left.ceil() as u64)
    } else if secs_left < 3600. {
        format!("{} min left", (secs_left / 60.).ceil() as u64)
    } else {
        format!("{} h left", (secs_left / 3600.).ceil() as u64)
    }
}

fn format_upload_progress(done: f64, total: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = 1024. * 1024.;
    const GB: f64 = 1024. * 1024. * 1024.;
    let t = total as f64;
    let d = done.min(t);
    if t < KB {
        format!("{} of {}", d.round() as u64, format_bytes(total))
    } else if t < MB {
        format!(
            "{} of {}",
            paint::format_grouped((d / KB).round() as u64),
            format_bytes(total)
        )
    } else if t < GB {
        format!("{:.1} of {}", d / MB, format_bytes(total))
    } else {
        format!("{:.1} of {}", d / GB, format_bytes(total))
    }
}

fn format_default_hint(accept: &[SharedString], max_size: Option<u64>) -> String {
    let clean: Vec<String> = accept
        .iter()
        .map(|s| s.trim_start_matches('.').to_ascii_uppercase())
        .collect();
    let types = if clean.is_empty() {
        "Any file".to_owned()
    } else if clean.len() <= 3 {
        clean.join(", ")
    } else {
        format!("{} and more", clean[..3].join(", "))
    };
    match max_size {
        Some(limit) if limit > 0 => format!("{types} · up to {} each", format_bytes(limit)),
        _ => types,
    }
}

fn validate_drop_file(
    accept: &[SharedString],
    max_size: Option<u64>,
    name: &str,
    size: u64,
) -> Option<String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !accept.is_empty() {
        let allowed = accept
            .iter()
            .any(|a| a.trim_start_matches('.').eq_ignore_ascii_case(&ext));
        if !allowed {
            return Some(if ext.is_empty() {
                "This file type isn't supported".to_owned()
            } else {
                format!(".{ext} files aren't supported")
            });
        }
    }
    if let Some(limit) = max_size
        && size > limit
    {
        return Some(format!("Too large – max {}", format_bytes(limit)));
    }
    None
}

impl Dropzone {
    /// Creates a new dropzone (25 MB limit by default).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            accept: Vec::new(),
            max_size: Some(25 * 1024 * 1024),
            hint: None,
            default_items: Vec::new(),
            items: None,
            width: None,
            autoplay: false,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    /// Allowed file extensions (e.g., `[".pdf", ".png"]`).
    pub fn accept<I, S>(mut self, exts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<SharedString>,
    {
        self.accept = exts.into_iter().map(Into::into).collect();
        self
    }

    /// Maximum accepted file size in bytes (`None` disables the size cap).
    pub fn max_size(mut self, bytes: Option<u64>) -> Self {
        self.max_size = bytes;
        self
    }

    /// Custom helper text under the title.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Initial upload items when uncontrolled.
    pub fn default_items(mut self, items: impl IntoIterator<Item = DropzoneItem>) -> Self {
        self.default_items = items.into_iter().collect();
        self
    }

    /// Controlled list of upload items.
    pub fn items(mut self, items: impl IntoIterator<Item = DropzoneItem>) -> Self {
        self.items = Some(items.into_iter().collect());
        self
    }

    /// Overrides the outer max-width (`520px` default).
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Starts with sample files progressing automatically (for demos).
    pub fn autoplay(mut self, autoplay: bool) -> Self {
        self.autoplay = autoplay;
        self
    }

    /// Called whenever items are added, retried, removed, or cleared.
    pub fn on_change(
        mut self,
        f: impl Fn(&[DropzoneItem], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: DropzonePinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    #[doc(hidden)]
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }

    #[cfg(test)]
    pub(crate) fn validate_file(&self, name: &str, size: u64) -> Option<String> {
        validate_drop_file(&self.accept, self.max_size, name, size)
    }
}

fn row_key(base: &ElementId, prefix: &str, idx: usize) -> ElementId {
    (
        base.clone(),
        SharedString::from(format!("dz-{prefix}-{idx}")),
    )
        .into()
}

impl RenderOnce for Dropzone {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = DropzoneLook::from_theme(&theme);
        let frozen = self.freeze_at.is_some();

        let def_items = self.default_items.clone();
        let autoplay = self.autoplay;
        let accept_list = self.accept.clone();
        let max_limit = self.max_size;

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |_, cx| DropzoneController {
            focus_handle: cx.focus_handle().tab_stop(true),
            initialized: false,
            own_items: def_items,
            area_hovered: false,
            dragging_count: 0,
            seq: 0,
            last_tick: Instant::now(),
        });

        let (focus_handle, own_items, area_hovered, dragging_count) =
            ctrl_entity.update(cx, |ctrl, _| {
                if !ctrl.initialized {
                    if autoplay && ctrl.own_items.is_empty() {
                        ctrl.own_items = vec![
                            DropzoneItem::uploading("demo-1", "Q4-board-deck.pdf", 3_800_000, 0.72),
                            DropzoneItem::uploading(
                                "demo-2",
                                "metrics-export.xlsx",
                                6_200_000,
                                0.34,
                            ),
                            DropzoneItem::done("demo-3", "hero-render.png", 1_450_000),
                        ];
                    }
                    ctrl.initialized = true;
                }
                if !frozen && autoplay {
                    let elapsed = ctrl.last_tick.elapsed().as_secs_f32();
                    if elapsed >= 0.08 {
                        ctrl.last_tick = Instant::now();
                        for it in &mut ctrl.own_items {
                            if it.status == UploadStatus::Uploading {
                                it.progress = (it.progress + 0.03).min(1.);
                                if it.progress >= 1. {
                                    it.status = UploadStatus::Done;
                                }
                            }
                        }
                    }
                }
                (
                    ctrl.focus_handle.clone(),
                    ctrl.own_items.clone(),
                    ctrl.area_hovered,
                    ctrl.dragging_count,
                )
            });

        let is_controlled = self.items.is_some();
        let items = self.items.clone().unwrap_or(own_items);
        if !frozen && items.iter().any(|i| i.status == UploadStatus::Uploading) {
            window.request_animation_frame();
        }

        let effective_drag = self
            .pin_state
            .map_or(dragging_count, |p| p.dragging_count.max(dragging_count));
        let effective_hover = area_hovered || self.pin_state.is_some_and(|p| p.area_hovered);
        let hint_str = self.hint.clone().unwrap_or_else(|| {
            SharedString::from(format_default_hint(&self.accept, self.max_size))
        });

        let ctrl_ah = ctrl_entity.clone();
        let ctrl_drag = ctrl_entity.clone();
        let ctrl_drop = ctrl_entity.clone();
        let ctrl_demo_add = ctrl_entity.clone();
        let dz_id = self.id.clone();
        let on_change_drop = self.on_change.clone();
        let on_change_click = self.on_change.clone();
        let area_focused = (focus_handle.is_focused(window) && window.last_input_was_keyboard())
            || self.pin_state.is_some_and(|p| p.area_focused);
        let area_focus_col = look.focus;
        let area_border = if effective_drag > 0 {
            look.accent
        } else if effective_hover {
            look.faint
        } else {
            look.dash
        };
        let area_bg = if effective_drag > 0 {
            look.accent_soft
        } else {
            look.area
        };
        let area_radius = (theme.radius_lg - px(4.)).max(px(4.));

        let upload_icon_col = if effective_drag > 0 {
            look.accent
        } else {
            look.ink
        };
        let sheet_col = look.sheet;
        let line_col = look.line;
        let dash_col = look.dash;

        let stack_graphic = div()
            .relative()
            .w(STACK_WIDTH)
            .h(STACK_HEIGHT)
            .mb(px(12.))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // Left tilted mini-badge + Right tilted mini-badge
                        let spread = if effective_drag > 0 { 22. } else { 9. };
                        let l_bounds = Bounds::new(
                            point(
                                bounds.center().x - px(17. + spread),
                                bounds.bottom() - px(40.),
                            ),
                            size(px(34.), px(42.)),
                        );
                        let r_bounds = Bounds::new(
                            point(
                                bounds.center().x - px(17. - spread),
                                bounds.bottom() - px(40.),
                            ),
                            size(px(34.), px(42.)),
                        );
                        paint_doc_badge(l_bounds, sheet_col, dash_col, None, window);
                        paint_doc_badge(r_bounds, sheet_col, dash_col, None, window);
                        // Front center sheet
                        let mid_y = if effective_drag > 0 {
                            -9.
                        } else if effective_hover {
                            -4.
                        } else {
                            -2.
                        };
                        let m_bounds = Bounds::new(
                            point(
                                bounds.center().x - px(17.),
                                bounds.bottom() - px(42. - mid_y),
                            ),
                            size(px(34.), px(42.)),
                        );
                        paint::paint_box(
                            m_bounds,
                            px(7.),
                            px(1.),
                            Fill::Solid(sheet_col),
                            line_col,
                            &[crate::theme::css_shadow(
                                0.,
                                2.,
                                6.,
                                paint::rgba(0, 0, 0, 0.06),
                            )],
                            Scale {
                                center: m_bounds.center(),
                                factor: if effective_drag > 0 { 1.06 } else { 1. },
                            },
                            false,
                            window,
                        );
                    },
                )
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pt(px(if effective_drag > 0 { 0. } else { 4. }))
                    .child(
                        svg()
                            .path("icons/upload.svg")
                            .size(px(18.))
                            .text_color(upload_icon_col),
                    ),
            );

        let drop_area = div()
            .id((dz_id.clone(), "area"))
            .role(Role::Button)
            .relative()
            .w_full()
            .px(px(20.))
            .pt(px(26.))
            .pb(px(22.))
            .rounded(area_radius)
            .bg(area_bg)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .track_focus(&focus_handle)
            .on_hover(move |over, _, cx| {
                ctrl_ah.update(cx, |s, cx| {
                    if s.area_hovered != *over {
                        s.area_hovered = *over;
                        cx.notify();
                    }
                });
            })
            .on_drag_move::<ExternalPaths>(move |ev, _, cx| {
                let count = ev.drag(cx).paths().len().max(1);
                ctrl_drag.update(cx, |s, cx| {
                    if s.dragging_count != count {
                        s.dragging_count = count;
                        cx.notify();
                    }
                });
            })
            .on_drop::<ExternalPaths>(move |paths, window, cx| {
                let mut added = Vec::new();
                for path in paths.paths() {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file")
                        .to_owned();
                    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                    let err = validate_drop_file(&accept_list, max_limit, &name, size);
                    added.push((name, size, err));
                }
                let next_snapshot = ctrl_drop.update(cx, |s, cx| {
                    s.dragging_count = 0;
                    for (name, size, err) in added {
                        s.seq += 1;
                        let id = SharedString::from(format!("drop-{}", s.seq));
                        let item = match err {
                            Some(e) => DropzoneItem::error(id, name, size, 0., e, false),
                            None => DropzoneItem::done(id, name, size),
                        };
                        if !is_controlled {
                            s.own_items.push(item);
                        }
                    }
                    cx.notify();
                    s.own_items.clone()
                });
                if let Some(cb) = &on_change_drop {
                    cb(&next_snapshot, window, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                let snapshot = ctrl_demo_add.update(cx, |s, cx| {
                    s.seq += 1;
                    let idx = s.seq;
                    let sample_names = [
                        ("quarterly-summary.pdf", 2_400_000u64),
                        ("revenue-model.xlsx", 4_100_000u64),
                        ("brand-preview.png", 1_150_000u64),
                    ];
                    let (name, sz) = sample_names[(idx - 1) % sample_names.len()];
                    let item = DropzoneItem::done(format!("pick-{idx}"), name, sz);
                    if !is_controlled {
                        s.own_items.push(item);
                    }
                    cx.notify();
                    s.own_items.clone()
                });
                if let Some(cb) = &on_change_click {
                    cb(&snapshot, window, cx);
                }
            })
            .on_key_down(|ev: &KeyDownEvent, _, _| {
                let _ = ev;
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        window.paint_quad(quad(
                            bounds,
                            Corners::all(area_radius),
                            Hsla::transparent_black(),
                            gpui_kit::Edges::all(px(1.5)),
                            area_border,
                            if effective_drag > 0 {
                                gpui_kit::BorderStyle::Solid
                            } else {
                                gpui_kit::BorderStyle::Dashed
                            },
                        ));
                        if area_focused {
                            paint::paint_focus_ring(
                                bounds,
                                area_radius,
                                area_focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(stack_graphic)
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .when(effective_drag > 0, |d| {
                        d.child(if effective_drag == 1 {
                            "Drop 1 file here".to_owned()
                        } else {
                            format!("Drop {effective_drag} files here")
                        })
                    })
                    .when(effective_drag == 0, |d| {
                        d.child("Drop files here or ")
                            .child(div().text_color(look.accent).child("browse"))
                    }),
            )
            .child(
                div()
                    .mt(px(3.))
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child(hint_str),
            );

        let uploading_count = items
            .iter()
            .filter(|i| i.status == UploadStatus::Uploading)
            .count();
        let done_count = items
            .iter()
            .filter(|i| i.status == UploadStatus::Done)
            .count();
        let error_count = items
            .iter()
            .filter(|i| i.status == UploadStatus::Error)
            .count();
        let uploading_total: u64 = items
            .iter()
            .filter(|i| i.status == UploadStatus::Uploading)
            .map(|i| i.size)
            .sum();
        let uploading_done: f64 = items
            .iter()
            .filter(|i| i.status == UploadStatus::Uploading)
            .map(|i| i.size as f64 * f64::from(i.progress))
            .sum();

        let ctrl_for_rows = ctrl_entity.clone();
        let on_change_rows = self.on_change.clone();

        let dz_row_id = dz_id.clone();
        let row_els: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                let ext_text: SharedString = item
                    .name
                    .rsplit_once('.')
                    .map(|(_, e)| e.chars().take(4).collect::<String>().to_ascii_uppercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "FILE".to_owned())
                    .into();
                let badge_col = ext_badge_color(&item.name);
                let show_bar = item.status != UploadStatus::Done;
                let bar_fill = if item.status == UploadStatus::Error {
                    look.danger
                } else {
                    look.ink
                };
                let eta_text = item.started_at.map(|st| {
                    let dt = st.elapsed().as_secs_f32();
                    if item.progress > 0.02 && dt > 0.1 {
                        format_eta(dt * (1. - item.progress) / item.progress)
                    } else {
                        "starting".to_owned()
                    }
                });

                let item_id_retry = item.id.clone();
                let item_id_rm = item.id.clone();
                let ctrl_rt = ctrl_for_rows.clone();
                let ctrl_rm = ctrl_for_rows.clone();
                let cb_rt = on_change_rows.clone();
                let cb_rm = on_change_rows.clone();
                let track_col = look.track;
                let progress_val = item.progress.clamp(0., 1.);
                let s_col = look.sheet;
                let d_col = look.dash;

                div()
                    .id(row_key(&dz_row_id, "row", idx))
                    .w_full()
                    .when(idx == 0, |d| d.mt(px(6.)))
                    .when(idx > 0, |d| d.border_t_1().border_color(look.line))
                    .pl(px(10.))
                    .pr(px(6.))
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(34.))
                            .flex_none()
                            .relative()
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint_doc_badge(
                                            bounds,
                                            s_col,
                                            d_col,
                                            Some(badge_col),
                                            window,
                                        );
                                    },
                                )
                                .size_full(),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .pt(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(7.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(badge_col)
                                    .child(ext_text),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(item.name.clone()),
                                    )
                                    .when(item.status == UploadStatus::Done, |d| {
                                        d.child(
                                            svg()
                                                .path("icons/check.svg")
                                                .size(px(14.))
                                                .flex_none()
                                                .text_color(look.muted),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .mt(px(1.))
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.5))
                                    .line_height(px(18.125))
                                    .font_features(tabular_figures())
                                    .text_color(look.muted)
                                    .child(match item.status {
                                        UploadStatus::Error => div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .text_color(look.danger)
                                            .child(
                                                item.error
                                                    .clone()
                                                    .unwrap_or_else(|| "Upload failed".into()),
                                            )
                                            .into_any_element(),
                                        UploadStatus::Uploading => {
                                            let done_bytes =
                                                item.size as f64 * f64::from(item.progress);
                                            let eta =
                                                eta_text.unwrap_or_else(|| "starting".to_owned());
                                            div()
                                                .flex()
                                                .items_center()
                                                .child(format_upload_progress(
                                                    done_bytes, item.size,
                                                ))
                                                .child(
                                                    div()
                                                        .mx(px(5.))
                                                        .text_color(look.faint)
                                                        .child("·"),
                                                )
                                                .child(if item.progress < 0.04 {
                                                    "starting".to_owned()
                                                } else {
                                                    eta
                                                })
                                                .into_any_element()
                                        }
                                        UploadStatus::Done => {
                                            div().child(format_bytes(item.size)).into_any_element()
                                        }
                                    }),
                            )
                            .when(show_bar, |d| {
                                d.child(
                                    div()
                                        .mt(px(7.))
                                        .h(px(4.))
                                        .w_full()
                                        .rounded(px(2.))
                                        .bg(track_col)
                                        .child(
                                            canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    let w = bounds.size.width * progress_val;
                                                    if w > px(0.) {
                                                        window.paint_quad(quad(
                                                            Bounds::new(
                                                                bounds.origin,
                                                                size(w, bounds.size.height),
                                                            ),
                                                            Corners::all(px(2.)),
                                                            bar_fill,
                                                            gpui_kit::Edges::all(px(0.)),
                                                            Hsla::transparent_black(),
                                                            gpui_kit::BorderStyle::Solid,
                                                        ));
                                                    }
                                                },
                                            )
                                            .size_full(),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(2.))
                            .when(item.status == UploadStatus::Error && item.retryable, |d| {
                                d.child(
                                    div()
                                        .id(row_key(&self.id, "retry", idx))
                                        .role(Role::Button)
                                        .aria_label(SharedString::from(format!(
                                            "Retry {}",
                                            item.name
                                        )))
                                        .size(px(30.))
                                        .rounded(theme.radius_sm + px(1.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(look.muted)
                                        .cursor(CursorStyle::PointingHand)
                                        .hover(|s| s.bg(look.track).text_color(look.ink))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            let snap = ctrl_rt.update(cx, |s, cx| {
                                                if !is_controlled
                                                    && let Some(it) = s
                                                        .own_items
                                                        .iter_mut()
                                                        .find(|x| x.id == item_id_retry)
                                                {
                                                    it.status = UploadStatus::Uploading;
                                                    it.progress = 0.;
                                                    it.error = None;
                                                    it.started_at = Some(Instant::now());
                                                }
                                                cx.notify();
                                                s.own_items.clone()
                                            });
                                            if let Some(cb) = &cb_rt {
                                                cb(&snap, window, cx);
                                            }
                                        })
                                        .child(
                                            div().size(px(16.)).child(
                                                canvas(|_, _, _| {}, {
                                                    let col = look.muted;
                                                    move |bounds, _, window, _| {
                                                        paint_retry(bounds, col, window);
                                                    }
                                                })
                                                .size_full(),
                                            ),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .id(row_key(&self.id, "rm", idx))
                                    .role(Role::Button)
                                    .aria_label(SharedString::from(format!("Remove {}", item.name)))
                                    .size(px(30.))
                                    .rounded(theme.radius_sm + px(1.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(look.muted)
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.bg(look.track).text_color(look.ink))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        let snap = ctrl_rm.update(cx, |s, cx| {
                                            if !is_controlled {
                                                s.own_items.retain(|x| x.id != item_id_rm);
                                            }
                                            cx.notify();
                                            s.own_items.clone()
                                        });
                                        if let Some(cb) = &cb_rm {
                                            cb(&snap, window, cx);
                                        }
                                    })
                                    .child(
                                        svg()
                                            .path("icons/x.svg")
                                            .size(px(16.))
                                            .text_color(look.muted),
                                    ),
                            ),
                    )
            })
            .collect();

        let has_items = !items.is_empty();
        let can_clear = items.iter().any(|i| i.status != UploadStatus::Uploading);
        let ctrl_clr = ctrl_entity.clone();
        let cb_clr = self.on_change.clone();

        let footer = has_items.then(|| {
            let summary = if uploading_count > 0 {
                div()
                    .text_color(look.muted)
                    .child(format!(
                        "Uploading {uploading_count} of {} · {}",
                        items.len(),
                        format_upload_progress(uploading_done, uploading_total)
                    ))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(look.ink)
                    .child(
                        svg()
                            .path(if error_count > 0 {
                                "icons/alert-triangle.svg"
                            } else {
                                "icons/check.svg"
                            })
                            .size(px(14.))
                            .text_color(look.muted),
                    )
                    .child(if error_count > 0 {
                        format!("{done_count} of {} uploaded", items.len())
                    } else {
                        format!(
                            "{done_count} {} uploaded",
                            if done_count == 1 { "file" } else { "files" }
                        )
                    })
                    .into_any_element()
            };

            div()
                .min_h(px(40.))
                .pl(px(12.))
                .pr(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .text_size(px(12.5))
                .font_features(tabular_figures())
                .child(summary)
                .when(can_clear, |d| {
                    d.child(
                        div()
                            .id((self.id.clone(), "clear"))
                            .role(Role::Button)
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(theme.radius_sm + px(1.))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(look.text)
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let snap = ctrl_clr.update(cx, |s, cx| {
                                    if !is_controlled {
                                        s.own_items.retain(|x| x.status == UploadStatus::Uploading);
                                    }
                                    cx.notify();
                                    s.own_items.clone()
                                });
                                if let Some(cb) = &cb_clr {
                                    cb(&snap, window, cx);
                                }
                            })
                            .child("Clear"),
                    )
                })
        });

        let card_r = theme.radius_lg;
        let card_bg = look.card;
        let card_line = look.line;
        let card_shadows = look.card_shadows.clone();

        div()
            .id(dz_id.clone())
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w).max_w(w))
            .p(px(4.))
            .rounded(theme.radius_lg + px(4.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(19.6))
            .text_color(look.text)
            .child(
                div()
                    .relative()
                    .w_full()
                    .p(px(6.))
                    .rounded(card_r)
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint::paint_box(
                                    bounds,
                                    card_r,
                                    px(1.),
                                    Fill::Solid(card_bg),
                                    card_line,
                                    &card_shadows,
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(drop_area)
                    .when(has_items, |d| {
                        d.child(
                            div()
                                .id((dz_id.clone(), "list"))
                                .role(Role::List)
                                .max_h(px(360.))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .children(row_els),
                        )
                    }),
            )
            .when_some(footer, |d, f| d.child(f))
            .into_any_element()
    }
}

fn paint_doc_badge(
    bounds: Bounds<Pixels>,
    sheet: Hsla,
    stroke: Hsla,
    tint: Option<Hsla>,
    window: &mut Window,
) {
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    let sx = w / 28.;
    let sy = h / 34.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * sx), bounds.origin.y + px(vy * sy));
    let mut fill = PathBuilder::fill();
    fill.move_to(p(4., 1.));
    fill.line_to(p(19., 1.));
    fill.line_to(p(27., 9.));
    fill.line_to(p(27., 30.));
    fill.line_to(p(24., 33.));
    fill.line_to(p(4., 33.));
    fill.line_to(p(1., 30.));
    fill.line_to(p(1., 4.));
    fill.close();
    if let Ok(path) = fill.build() {
        window.paint_path(path, sheet);
    }

    let edge = tint.map_or(stroke, |t| paint::mix(stroke, t, 0.2));
    let mut border = PathBuilder::stroke(px(1.2 * sx));
    border.move_to(p(4., 1.));
    border.line_to(p(19., 1.));
    border.line_to(p(27., 9.));
    border.line_to(p(27., 30.));
    border.line_to(p(24., 33.));
    border.line_to(p(4., 33.));
    border.line_to(p(1., 30.));
    border.line_to(p(1., 4.));
    border.close();
    if let Ok(path) = border.build() {
        window.paint_path(path, edge);
    }

    let mut fold = PathBuilder::stroke(px(1.2 * sx));
    fold.move_to(p(19., 1.));
    fold.line_to(p(19., 9.));
    fold.line_to(p(27., 9.));
    if let Ok(path) = fold.build() {
        window.paint_path(path, edge);
    }
}

fn paint_retry(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(20., 12.));
    b.cubic_bezier_to(p(12., 20.), p(20., 16.4), p(16.4, 20.));
    b.cubic_bezier_to(p(4., 12.), p(7.6, 20.), p(4., 16.4));
    b.cubic_bezier_to(p(12., 4.), p(4., 7.6), p(7.6, 4.));
    b.cubic_bezier_to(p(20., 8.5), p(15., 4.), p(18., 5.6));
    b.move_to(p(20., 4.));
    b.line_to(p(20., 8.5));
    b.line_to(p(15.5, 8.5));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
