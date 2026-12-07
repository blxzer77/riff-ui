//! riff-uiux `Combobox`: searchable multi- or single-select picker with chips, avatars,
//! color dots, grouped rows, substring highlighting, creatable items, overflow `+N` chip,
//! gliding active pill, and keyboard footer hints, backed by [`gpui_base::Combobox`].

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::base::{self, LayoutDirection, Transition, transition};
use gpui_kit::{
    AnyElement, App, AppContext as _, AvailableSpace, Bounds, Context, Corners, CursorStyle,
    DispatchPhase, Element, ElementId, Entity, FocusHandle, Focusable as _, FontWeight,
    GlobalElementId, HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, StyledImage as _, StyledText, Subscription, Window,
    canvas, div, img, point, prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Fill, Scale};
use crate::theme::{RiffTheme, css_shadow};
use style::{
    CARD_RADIUS, CHIP_HEIGHT, CHIP_MAX_WIDTH, CHIP_RADIUS, ComboboxLook, DRIFT, FIELD_MAX_HEIGHT,
    FIELD_MIN_HEIGHT, FOOTER_HEIGHT, LIST_MAX_HEIGHT, OPEN_DURATION, OPTION_HEIGHT, OPTION_RADIUS,
    PILL_DURATION, TOGGLE_SIZE, TRAY_PAD, TRAY_RADIUS, VIEWPORT_MARGIN,
};

/// Icon for [`ComboboxOption`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ComboboxIcon(pub(crate) SharedString);

impl<T: gpui_kit::assets::IconNamed> From<T> for ComboboxIcon {
    fn from(icon: T) -> Self {
        Self(icon.path())
    }
}

impl ComboboxIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self(path.into())
    }
}

/// Optional avatar on a [`ComboboxOption`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComboboxAvatar {
    Initials,
    Image(SharedString),
}

/// One selectable option in [`Combobox`].
#[derive(Clone, Debug)]
pub struct ComboboxOption {
    pub value: SharedString,
    pub label: SharedString,
    pub hint: Option<SharedString>,
    pub avatar: Option<ComboboxAvatar>,
    pub color: Option<Hsla>,
    pub icon: Option<ComboboxIcon>,
    pub group: Option<SharedString>,
    pub keywords: Option<SharedString>,
}

impl ComboboxOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            hint: None,
            avatar: None,
            color: None,
            icon: None,
            group: None,
            keywords: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        let h = hint.into();
        self.hint = (!h.is_empty()).then_some(h);
        self
    }

    pub fn avatar_initials(mut self) -> Self {
        self.avatar = Some(ComboboxAvatar::Initials);
        self
    }

    pub fn avatar_url(mut self, url: impl Into<SharedString>) -> Self {
        self.avatar = Some(ComboboxAvatar::Image(url.into()));
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn icon(mut self, icon: impl Into<ComboboxIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        let g = group.into();
        self.group = (!g.is_empty()).then_some(g);
        self
    }

    pub fn keywords(mut self, keywords: impl Into<SharedString>) -> Self {
        let k = keywords.into();
        self.keywords = (!k.is_empty()).then_some(k);
        self
    }
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComboboxPinState {
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

type ChangeHandler =
    Rc<dyn Fn(&[SharedString], &[ComboboxOption], &mut Window, &mut App) + 'static>;
type CreateHandler = Rc<dyn Fn(&str) -> Option<ComboboxOption> + 'static>;
type CreateLabelFn = Rc<dyn Fn(&str) -> SharedString + 'static>;

/// Searchable multi/single picker matching `riff-uiux`'s `Combobox`.
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    options: Vec<ComboboxOption>,
    multiple: bool,
    value: Option<Vec<SharedString>>,
    default_value: Vec<SharedString>,
    placeholder: SharedString,
    creatable: bool,
    on_create: Option<CreateHandler>,
    create_label: Option<CreateLabelFn>,
    max_visible_tags: Option<usize>,
    label: Option<SharedString>,
    default_open: bool,
    empty_text: SharedString,
    disabled: bool,
    inline: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<ComboboxPinState>,
    freeze_at: Option<Duration>,
}

impl Combobox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: Vec::new(),
            multiple: true,
            value: None,
            default_value: Vec::new(),
            placeholder: SharedString::from("Search…"),
            creatable: false,
            on_create: None,
            create_label: None,
            max_visible_tags: None,
            label: None,
            default_open: false,
            empty_text: SharedString::from("No results"),
            disabled: false,
            inline: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = ComboboxOption>) -> Self {
        let mut seen = HashSet::new();
        self.options = options
            .into_iter()
            .filter(|o| seen.insert(o.value.clone()))
            .collect();
        self
    }

    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    pub fn value(mut self, values: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = Some(values.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_value(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_value = values.into_iter().map(Into::into).collect();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn creatable(mut self, creatable: bool) -> Self {
        self.creatable = creatable;
        self
    }

    pub fn on_create(mut self, f: impl Fn(&str) -> Option<ComboboxOption> + 'static) -> Self {
        self.on_create = Some(Rc::new(f));
        self
    }

    pub fn create_label(mut self, f: impl Fn(&str) -> SharedString + 'static) -> Self {
        self.create_label = Some(Rc::new(f));
        self
    }

    pub fn max_visible_tags(mut self, max: usize) -> Self {
        self.max_visible_tags = Some(max);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = text.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[doc(hidden)]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &[ComboboxOption], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: ComboboxPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

pub(crate) fn avatar_initials(label: &str) -> String {
    let parts: Vec<&str> = label.split_whitespace().take(2).collect();
    parts
        .into_iter()
        .filter_map(|p| p.chars().next())
        .map(|c| c.to_uppercase().to_string())
        .collect()
}

pub(crate) fn match_ranges(haystack: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let hl = haystack.to_lowercase();
    let ql = q.to_lowercase();
    if hl.len() != haystack.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(pos) = hl[start..].find(&ql) {
        let abs = start + pos;
        out.push(abs..abs + ql.len());
        start = abs + ql.len();
    }
    out
}

struct ComboboxController {
    input: Entity<InputState>,
    list_focus: FocusHandle,
    initialized: bool,
    controlled: bool,
    own_values: Vec<SharedString>,
    created_options: Vec<ComboboxOption>,
    open: bool,
    open_since: Option<Instant>,
    active_key: Option<SharedString>,
    armed: bool,
    hovered: bool,
    hovered_rm: Option<usize>,
    last_placeholder: SharedString,
    suppress_change: Rc<Cell<bool>>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    row_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    _sub: Subscription,
}

impl ComboboxController {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let suppress = Rc::new(Cell::new(false));
        let suppress_c = suppress.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this: &mut Self, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    if suppress_c.replace(false) {
                        return;
                    }
                    this.armed = false;
                    if !this.open {
                        this.open = true;
                        this.open_since = Some(Instant::now());
                    }
                    cx.notify();
                }
                InputEvent::Focus => {
                    cx.notify();
                }
                InputEvent::Blur => {
                    this.armed = false;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {}
            },
        );
        Self {
            input,
            list_focus: cx.focus_handle().tab_stop(false),
            initialized: false,
            controlled: false,
            own_values: Vec::new(),
            created_options: Vec::new(),
            open: false,
            open_since: None,
            active_key: None,
            armed: false,
            hovered: false,
            hovered_rm: None,
            last_placeholder: SharedString::default(),
            suppress_change: suppress,
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            list_bounds: Rc::new(Cell::new(None)),
            row_bounds: Rc::new(RefCell::new(Vec::new())),
            _sub: sub,
        }
    }

    fn clear_query(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        self.suppress_change.set(false);
    }
}

fn item_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = ComboboxLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            ComboboxController::new(window, cx)
        });

        let is_controlled = self.value.is_some();
        let default_vals = self.default_value.clone();
        let def_open = self.default_open;

        let (
            input_entity,
            list_focus,
            own_values,
            created_options,
            state_open,
            open_since,
            active_key,
            armed,
            hovered,
            hovered_rm,
            trigger_bounds,
            list_bounds,
            row_bounds,
        ) = ctrl_entity.update(cx, |ctrl, _| {
            ctrl.controlled = is_controlled;
            if !ctrl.initialized {
                ctrl.own_values = default_vals.clone();
                ctrl.open = def_open;
                ctrl.initialized = true;
            }
            (
                ctrl.input.clone(),
                ctrl.list_focus.clone(),
                ctrl.own_values.clone(),
                ctrl.created_options.clone(),
                ctrl.open,
                ctrl.open_since,
                ctrl.active_key.clone(),
                ctrl.armed,
                ctrl.hovered,
                ctrl.hovered_rm,
                ctrl.trigger_bounds.clone(),
                ctrl.list_bounds.clone(),
                ctrl.row_bounds.clone(),
            )
        });
        input_entity.update(cx, |inp, cx| inp.set_disabled(self.disabled, cx));

        // Merge caller options + dynamically created options (deduped).
        let mut all_options = self.options.clone();
        let known_vals: HashSet<SharedString> =
            all_options.iter().map(|o| o.value.clone()).collect();
        for c in created_options {
            if !known_vals.contains(&c.value) {
                all_options.push(c);
            }
        }

        let current_values: Vec<SharedString> = {
            let mut seen = HashSet::new();
            self.value
                .clone()
                .unwrap_or(own_values)
                .into_iter()
                .filter(|v| seen.insert(v.clone()))
                .collect()
        };
        let selected_set: HashSet<SharedString> = current_values.iter().cloned().collect();

        let query = input_entity.read(cx).value().to_string();
        let query_trimmed = query.trim();
        let query_lower = query_trimmed.to_lowercase();

        let filtered: Vec<ComboboxOption> = all_options
            .iter()
            .filter(|o| {
                if query_lower.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {}",
                    o.label,
                    o.hint.as_deref().unwrap_or(""),
                    o.keywords.as_deref().unwrap_or("")
                )
                .to_lowercase();
                hay.contains(&query_lower)
            })
            .cloned()
            .collect();

        let can_create = self.creatable
            && !query_trimmed.is_empty()
            && !all_options
                .iter()
                .any(|o| o.label.to_lowercase() == query_lower);

        let is_open = !self.disabled && (state_open || self.pin_state.is_some_and(|p| p.open));
        let box_hovered = !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));

        // Build navigable row keys (filtered options + optional create row).
        let create_sentinel = SharedString::from("__riff_cbx_create__");
        let mut nav_keys: Vec<SharedString> = filtered.iter().map(|o| o.value.clone()).collect();
        if can_create {
            nav_keys.push(create_sentinel.clone());
        }
        row_bounds.borrow_mut().resize(nav_keys.len(), None);
        let active_row_idx = active_key
            .as_ref()
            .and_then(|k| nav_keys.iter().position(|x| x == k))
            .or_else(|| (!nav_keys.is_empty()).then_some(0));

        let input_focus = input_entity.focus_handle(cx);
        let box_focused = !self.disabled
            && (input_focus.is_focused(window) || self.pin_state.is_some_and(|p| p.focused));

        let single_chosen = (!self.multiple && !current_values.is_empty()).then(|| {
            let v = &current_values[0];
            all_options
                .iter()
                .find(|o| &o.value == v)
                .cloned()
                .unwrap_or_else(|| ComboboxOption::new(v.clone(), v.clone()))
        });

        let active_ph = if !current_values.is_empty() {
            SharedString::default()
        } else {
            self.placeholder.clone()
        };
        ctrl_entity.update(cx, |ctrl, cx| {
            if ctrl.last_placeholder != active_ph {
                ctrl.last_placeholder = active_ph.clone();
                ctrl.input.update(cx, |inp, cx| {
                    inp.set_placeholder(active_ph.clone(), window, cx)
                });
            }
        });

        let enter_t = if !is_open || frozen || reduce_motion {
            1.
        } else if let Some(since) = open_since {
            let p = (since.elapsed().as_secs_f32() / OPEN_DURATION.as_secs_f32()).clamp(0., 1.);
            if p < 1. {
                window.request_animation_frame();
            }
            1. - (1. - p).powi(3)
        } else {
            1.
        };

        let visible_cap = self.max_visible_tags.unwrap_or(usize::MAX);
        let shown_chips: Vec<_> = current_values.iter().take(visible_cap).cloned().collect();
        let overflow_count = if current_values.len() > visible_cap {
            current_values.len() - visible_cap
        } else {
            0
        };

        let on_change = self.on_change.clone();
        let on_create = self.on_create.clone();
        let all_opts_c = all_options.clone();

        let resolve_opts =
            |vals: &[SharedString], pool: &[ComboboxOption]| -> Vec<ComboboxOption> {
                vals.iter()
                    .map(|v| {
                        pool.iter()
                            .find(|o| &o.value == v)
                            .cloned()
                            .unwrap_or_else(|| ComboboxOption::new(v.clone(), v.clone()))
                    })
                    .collect()
            };

        let chips_ui = shown_chips.iter().enumerate().map(|(idx, val)| {
            let opt = all_options
                .iter()
                .find(|o| &o.value == val)
                .cloned()
                .unwrap_or_else(|| ComboboxOption::new(val.clone(), val.clone()));
            let is_armed = armed && idx + 1 == shown_chips.len();
            let plain = opt.avatar.is_none() && opt.color.is_none();
            let rm_hover = hovered_rm == Some(idx);
            let ctrl_rm_h = ctrl_entity.clone();
            let ctrl_rm_c = ctrl_entity.clone();
            let cb_rm = on_change.clone();
            let vals_rm = current_values.clone();
            let pool_rm = all_opts_c.clone();
            let val_rm = opt.value.clone();

            div()
                .id(item_key(&self.id, "chip", idx))
                .flex()
                .flex_initial()
                .items_center()
                .gap(px(6.))
                .max_w_full()
                .h(CHIP_HEIGHT)
                .when(plain, |d| d.pl(px(9.)))
                .when(!plain, |d| d.pl(px(5.)))
                .pr(px(3.))
                .rounded(CHIP_RADIUS)
                .bg(if is_armed { look.armed } else { look.chip })
                .border_1()
                .border_color(if is_armed { look.faint } else { look.chip_line })
                .text_size(px(13.))
                .text_color(look.ink)
                .when_some(opt.avatar, |d, av| match av {
                    ComboboxAvatar::Image(url) => d.child(
                        img(url)
                            .size(px(18.))
                            .rounded(px(999.))
                            .object_fit(gpui_kit::ObjectFit::Cover),
                    ),
                    ComboboxAvatar::Initials => d.child(
                        div()
                            .size(px(18.))
                            .rounded(px(999.))
                            .bg(look.avatar)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(8.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.avatar_ink)
                            .child(avatar_initials(&opt.label)),
                    ),
                })
                .when_some(opt.color, |d, col| {
                    d.child(div().size(px(8.)).mx(px(2.)).rounded(px(999.)).bg(col))
                })
                .child(
                    div()
                        .max_w(CHIP_MAX_WIDTH)
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(opt.label),
                )
                .child(
                    div()
                        .id(item_key(&self.id, "chip-rm", idx))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Remove {}", val_rm)))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .rounded(px(6.))
                        .when(rm_hover, |d| d.bg(look.armed))
                        .when(!self.disabled, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .on_hover(move |over, _, cx| {
                                    ctrl_rm_h.update(cx, |s, cx| {
                                        s.hovered_rm = if *over { Some(idx) } else { None };
                                        cx.notify();
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    let next: Vec<SharedString> =
                                        vals_rm.iter().filter(|v| *v != &val_rm).cloned().collect();
                                    let pool_resolved = resolve_opts(&next, &pool_rm);
                                    ctrl_rm_c.update(cx, |s, cx| {
                                        if !s.controlled {
                                            s.own_values = next.clone();
                                        }
                                        s.input.update(cx, |inp, cx| inp.focus(window, cx));
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb_rm {
                                        cb(&next, &pool_resolved, window, cx);
                                    }
                                })
                        })
                        .child(
                            div().size(px(10.)).child(
                                canvas(|_, _, _| {}, {
                                    let col = if rm_hover { look.ink } else { look.muted };
                                    move |bounds, _, window, _| paint_x(bounds, col, window)
                                })
                                .size_full(),
                            ),
                        ),
                )
        });

        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: if !self.multiple && single_chosen.is_some() {
                look.ink
            } else {
                look.faint
            },
            caret: look.ink,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };
        let a11y = InputAccessibility::new(Some(Role::TextInput))
            .with_label(self.accessibility_label.clone().or(self.label.clone()))
            .with_placeholder((!active_ph.is_empty()).then(|| active_ph.clone()))
            .with_value_exposed(true);
        ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.input.update(cx, |inp, _| {
                inp.set_editor_style(editor_style);
                inp.set_accessibility(a11y);
            });
        });

        let input_el = div()
            .flex_1()
            .min_w(px(72.))
            .h(CHIP_HEIGHT)
            .pl(px(6.))
            .pr(px(4.))
            .flex()
            .items_center()
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(look.ink)
            .child(Input::new(&input_entity));

        let field_edge = if box_focused || box_hovered || is_open {
            look.edge
        } else {
            look.line
        };
        let box_shadows = vec![css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04))];
        let card_bg = look.card;
        let card_radius = theme.radius;
        let ctrl_fh = ctrl_entity.clone();
        let ctrl_fk = ctrl_entity.clone();
        let ctrl_ftog = ctrl_entity.clone();
        let click_focus = input_focus.clone();
        let toggle_col = look.muted;

        let nav_keys_k = nav_keys.clone();
        let filtered_k = filtered.clone();
        let cur_vals_k = current_values.clone();
        let all_opts_k = all_opts_c.clone();
        let cb_k = on_change.clone();
        let on_create_k = on_create.clone();
        let create_sent_k = create_sentinel.clone();
        let query_k = query_trimmed.to_owned();
        let multiple = self.multiple;

        let query_empty = query.is_empty();
        let ctrl_md = ctrl_entity.clone();
        let field_box = div()
            .id((self.id.clone(), "field"))
            .relative()
            .w_full()
            .min_w_0()
            .min_h(FIELD_MIN_HEIGHT)
            .max_h(FIELD_MAX_HEIGHT)
            .overflow_y_scroll()
            .cursor(if self.disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::IBeam
            })
            .when(!self.disabled, |d| {
                d.on_hover(move |over, _, cx| {
                    ctrl_fh.update(cx, |s, cx| {
                        if s.hovered != *over {
                            s.hovered = *over;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    click_focus.focus(window, cx);
                    ctrl_md.update(cx, |s, cx| {
                        if !s.open {
                            s.open = true;
                            s.open_since = Some(Instant::now());
                            cx.notify();
                        }
                    });
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    match key {
                        "down" | "up" => {
                            cx.stop_propagation();
                            let open_now = ctrl_fk.read(cx).open;
                            if !open_now {
                                ctrl_fk.update(cx, |s, cx| {
                                    s.open = true;
                                    s.open_since = Some(Instant::now());
                                    if s.active_key.is_none() {
                                        s.active_key = nav_keys_k.first().cloned();
                                    }
                                    cx.notify();
                                });
                            } else if !nav_keys_k.is_empty() {
                                let pos = active_row_idx.unwrap_or(0);
                                let next = if key == "down" {
                                    (pos + 1) % nav_keys_k.len()
                                } else {
                                    (pos + nav_keys_k.len() - 1) % nav_keys_k.len()
                                };
                                ctrl_fk.update(cx, |s, cx| {
                                    s.active_key = Some(nav_keys_k[next].clone());
                                    cx.notify();
                                });
                            }
                        }
                        "enter" => {
                            if !ctrl_fk.read(cx).open {
                                return;
                            }
                            if let Some(idx) = active_row_idx
                                && let Some(ak) = nav_keys_k.get(idx)
                            {
                                cx.stop_propagation();
                                if ak == &create_sent_k {
                                    let new_opt = on_create_k
                                        .as_ref()
                                        .and_then(|f| f(&query_k))
                                        .unwrap_or_else(|| {
                                            ComboboxOption::new(query_k.clone(), query_k.clone())
                                        });
                                    let mut next = if multiple {
                                        cur_vals_k.clone()
                                    } else {
                                        Vec::new()
                                    };
                                    if !next.contains(&new_opt.value) {
                                        next.push(new_opt.value.clone());
                                    }
                                    let mut pool = all_opts_k.clone();
                                    pool.push(new_opt.clone());
                                    let resolved = resolve_opts(&next, &pool);
                                    ctrl_fk.update(cx, |s, cx| {
                                        s.created_options.push(new_opt);
                                        if !s.controlled {
                                            s.own_values = next.clone();
                                        }
                                        s.clear_query(window, cx);
                                        if !multiple {
                                            s.open = false;
                                        }
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb_k {
                                        cb(&next, &resolved, window, cx);
                                    }
                                } else if let Some(opt) = filtered_k.iter().find(|o| &o.value == ak)
                                {
                                    let mut next = cur_vals_k.clone();
                                    if multiple {
                                        if let Some(p) = next.iter().position(|v| v == &opt.value) {
                                            next.remove(p);
                                        } else {
                                            next.push(opt.value.clone());
                                        }
                                    } else {
                                        next = vec![opt.value.clone()];
                                    }
                                    let resolved = resolve_opts(&next, &all_opts_k);
                                    ctrl_fk.update(cx, |s, cx| {
                                        if !s.controlled {
                                            s.own_values = next.clone();
                                        }
                                        s.clear_query(window, cx);
                                        if !multiple {
                                            s.open = false;
                                        }
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb_k {
                                        cb(&next, &resolved, window, cx);
                                    }
                                }
                            }
                        }
                        "backspace" if multiple && query_empty && !cur_vals_k.is_empty() => {
                            cx.stop_propagation();
                            if ctrl_fk.read(cx).armed {
                                let mut next = cur_vals_k.clone();
                                next.pop();
                                let resolved = resolve_opts(&next, &all_opts_k);
                                ctrl_fk.update(cx, |s, cx| {
                                    s.armed = false;
                                    if !s.controlled {
                                        s.own_values = next.clone();
                                    }
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_k {
                                    cb(&next, &resolved, window, cx);
                                }
                            } else {
                                ctrl_fk.update(cx, |s, cx| {
                                    s.armed = true;
                                    cx.notify();
                                });
                            }
                        }
                        "escape" => {
                            cx.stop_propagation();
                            ctrl_fk.update(cx, |s, cx| {
                                if s.open {
                                    s.open = false;
                                } else {
                                    s.clear_query(window, cx);
                                }
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                })
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint::paint_box(
                            bounds,
                            card_radius,
                            px(1.),
                            Fill::Solid(card_bg),
                            field_edge,
                            &box_shadows,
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
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(6.))
                    .pr(px(40.))
                    .py(px(6.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .children(chips_ui)
                    .when(overflow_count > 0, |d| {
                        d.child(
                            div()
                                .h(CHIP_HEIGHT)
                                .px(px(9.))
                                .rounded(CHIP_RADIUS)
                                .bg(look.chip)
                                .border_1()
                                .border_color(look.chip_line)
                                .flex()
                                .items_center()
                                .text_size(px(13.))
                                .font_features(paint::tabular_figures())
                                .text_color(look.text)
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child("+")
                                .child(format!("{overflow_count}")),
                        )
                    })
                    .child(input_el),
            )
            .child(
                div()
                    .id((self.id.clone(), "toggle"))
                    .role(Role::Button)
                    .aria_label("Toggle list")
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(TOGGLE_SIZE)
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!self.disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                ctrl_ftog.update(cx, |s, cx| {
                                    s.open = !s.open;
                                    if s.open {
                                        s.open_since = Some(Instant::now());
                                    }
                                    s.input.update(cx, |inp, cx| inp.focus(window, cx));
                                    cx.notify();
                                });
                            })
                    })
                    .child(
                        div().size(px(14.)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_chevron(bounds, is_open, toggle_col, window);
                                },
                            )
                            .size_full(),
                        ),
                    ),
            )
            .into_any_element();

        let popup = if is_open {
            type OptionGroup = (Option<SharedString>, Vec<(usize, ComboboxOption)>);
            // Group options while preserving order of first appearance.
            let mut groups: Vec<OptionGroup> = Vec::new();
            for (nav_idx, opt) in filtered.iter().enumerate() {
                if let Some(entry) = groups.iter_mut().find(|(g, _)| g == &opt.group) {
                    entry.1.push((nav_idx, opt.clone()));
                } else {
                    groups.push((opt.group.clone(), vec![(nav_idx, opt.clone())]));
                }
            }

            let (pill_top, pill_h, has_pill) = match (active_row_idx, list_bounds.get()) {
                (Some(idx), Some(lb)) => {
                    if let Some(rb) = row_bounds.borrow().get(idx).and_then(|x| *x) {
                        (
                            (rb.top() - lb.top()).as_f32(),
                            rb.size.height.as_f32(),
                            true,
                        )
                    } else {
                        (0., 0., false)
                    }
                }
                _ => (0., 0., false),
            };
            let (anim_y, anim_h) = if !has_pill || frozen || reduce_motion {
                (pill_top, pill_h)
            } else {
                let y = transition(
                    (self.id.clone(), "cbx-pill-y"),
                    pill_top,
                    Transition::new(PILL_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                );
                let h = transition(
                    (self.id.clone(), "cbx-pill-h"),
                    pill_h,
                    Transition::new(PILL_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                );
                (y, h)
            };

            let lb_pre = list_bounds.clone();
            let lb_paint = list_bounds.clone();
            let rb_paint = row_bounds.clone();
            let pill_col = look.active;
            let pill_layer = canvas(
                move |bounds, _, _| {
                    lb_pre.set(Some(bounds));
                },
                move |bounds, _, window, _| {
                    let (gy, gh) = if has_pill && !frozen && !reduce_motion {
                        (anim_y, anim_h)
                    } else if let (Some(idx), Some(lb)) = (active_row_idx, lb_paint.get()) {
                        if let Some(rb) = rb_paint.borrow().get(idx).and_then(|x| *x) {
                            ((rb.top() - lb.top()).as_f32(), rb.size.height.as_f32())
                        } else {
                            return;
                        }
                    } else {
                        return;
                    };
                    if gh <= 0. {
                        return;
                    }
                    let pbounds = Bounds::new(
                        point(bounds.left() + px(4.), bounds.top() + px(gy)),
                        size(bounds.size.width - px(8.), px(gh)),
                    );
                    window.paint_quad(quad(
                        pbounds,
                        Corners::all(OPTION_RADIUS),
                        pill_col,
                        gpui_kit::Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        gpui_kit::BorderStyle::Solid,
                    ));
                },
            )
            .absolute()
            .inset_0();

            let mut list_items: Vec<AnyElement> = Vec::new();
            let mut is_first_group = true;
            for (group_name, group_opts) in groups {
                let mut group_col = div().flex().flex_col();
                if let Some(g) = group_name {
                    group_col = group_col.child(
                        div()
                            .px(px(8.))
                            .pt(if is_first_group { px(5.) } else { px(9.) })
                            .pb(px(4.))
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.faint)
                            .child(g),
                    );
                }
                is_first_group = false;

                for (nav_idx, opt) in group_opts {
                    let selected = selected_set.contains(&opt.value);
                    let rb_pre = row_bounds.clone();
                    let ctrl_h = ctrl_entity.clone();
                    let ctrl_c = ctrl_entity.clone();
                    let cb_c = on_change.clone();
                    let key_h = opt.value.clone();
                    let val_c = opt.value.clone();
                    let cur_vals_c = current_values.clone();
                    let pool_c = all_opts_c.clone();
                    let check_col = look.ink;

                    let label_ranges = match_ranges(&opt.label, &query);
                    let label_el: AnyElement = if label_ranges.is_empty() {
                        div().child(opt.label.clone()).into_any_element()
                    } else {
                        let hs = HighlightStyle {
                            background_color: Some(look.mark),
                            ..Default::default()
                        };
                        let runs: Vec<_> = label_ranges.into_iter().map(|r| (r, hs)).collect();
                        StyledText::new(opt.label.clone())
                            .with_highlights(runs)
                            .into_any_element()
                    };

                    group_col = group_col.child(
                        div()
                            .id(item_key(&self.id, "cbx-opt", nav_idx))
                            .role(Role::ListItem)
                            .relative()
                            .h(OPTION_HEIGHT)
                            .px(px(8.))
                            .rounded(OPTION_RADIUS)
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |over, _, cx| {
                                if *over {
                                    ctrl_h.update(cx, |s, cx| {
                                        if s.active_key.as_ref() != Some(&key_h) {
                                            s.active_key = Some(key_h.clone());
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let mut next = cur_vals_c.clone();
                                if multiple {
                                    if let Some(p) = next.iter().position(|v| v == &val_c) {
                                        next.remove(p);
                                    } else {
                                        next.push(val_c.clone());
                                    }
                                } else {
                                    next = vec![val_c.clone()];
                                }
                                let resolved = resolve_opts(&next, &pool_c);
                                ctrl_c.update(cx, |s, cx| {
                                    if !s.controlled {
                                        s.own_values = next.clone();
                                    }
                                    s.clear_query(window, cx);
                                    if !multiple {
                                        s.open = false;
                                    } else {
                                        s.input.update(cx, |inp, cx| inp.focus(window, cx));
                                    }
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_c {
                                    cb(&next, &resolved, window, cx);
                                }
                            })
                            .child(
                                canvas(
                                    move |bounds, _, _| {
                                        if let Ok(mut list) = rb_pre.try_borrow_mut()
                                            && nav_idx < list.len()
                                        {
                                            list[nav_idx] = Some(bounds);
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .when_some(opt.avatar, |d, av| match av {
                                ComboboxAvatar::Image(url) => d.child(
                                    img(url)
                                        .size(px(24.))
                                        .rounded(px(999.))
                                        .object_fit(gpui_kit::ObjectFit::Cover),
                                ),
                                ComboboxAvatar::Initials => d.child(
                                    div()
                                        .size(px(24.))
                                        .rounded(px(999.))
                                        .bg(look.avatar)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.avatar_ink)
                                        .child(avatar_initials(&opt.label)),
                                ),
                            })
                            .when_some(opt.color, |d, col| {
                                d.child(div().size(px(8.)).mx(px(4.)).rounded(px(999.)).bg(col))
                            })
                            .when_some(opt.icon, |d, ic| {
                                d.child(
                                    svg()
                                        .path(ic.0)
                                        .size(px(16.))
                                        .flex_none()
                                        .text_color(look.muted),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_initial()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_color(look.ink)
                                            .child(label_el),
                                    )
                                    .when_some(opt.hint, |d, h| {
                                        d.child(
                                            div()
                                                .flex_initial()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(12.5))
                                                .text_color(look.muted)
                                                .child(h),
                                        )
                                    }),
                            )
                            .when(selected, |d| {
                                d.child(
                                    div().size(px(16.)).ml_auto().flex_none().child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                paint_check(bounds, check_col, window);
                                            },
                                        )
                                        .size_full(),
                                    ),
                                )
                            }),
                    );
                }
                list_items.push(group_col.into_any_element());
            }

            if filtered.is_empty() && !can_create {
                list_items.push(
                    div()
                        .pt(px(14.))
                        .pb(px(10.))
                        .px(px(10.))
                        .text_center()
                        .text_color(look.muted)
                        .child(self.empty_text)
                        .into_any_element(),
                );
            }

            if can_create {
                let create_idx = filtered.len();
                let create_lbl = self
                    .create_label
                    .as_ref()
                    .map(|f| f(query_trimmed))
                    .unwrap_or_else(|| SharedString::from(format!("Create “{query_trimmed}”")));
                let rb_pre = row_bounds.clone();
                let ctrl_h = ctrl_entity.clone();
                let ctrl_c = ctrl_entity.clone();
                let cb_c = on_change.clone();
                let on_create_c = on_create.clone();
                let sent_h = create_sentinel.clone();
                let cur_vals_c = current_values.clone();
                let pool_c = all_opts_c.clone();
                let q_c = query_trimmed.to_owned();

                list_items.push(
                    div()
                        .id((self.id.clone(), "cbx-create"))
                        .relative()
                        .h(OPTION_HEIGHT)
                        .px(px(8.))
                        .rounded(OPTION_RADIUS)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |over, _, cx| {
                            if *over {
                                ctrl_h.update(cx, |s, cx| {
                                    s.active_key = Some(sent_h.clone());
                                    cx.notify();
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let new_opt = on_create_c
                                .as_ref()
                                .and_then(|f| f(&q_c))
                                .unwrap_or_else(|| ComboboxOption::new(q_c.clone(), q_c.clone()));
                            let mut next = if multiple {
                                cur_vals_c.clone()
                            } else {
                                Vec::new()
                            };
                            if !next.contains(&new_opt.value) {
                                next.push(new_opt.value.clone());
                            }
                            let mut pool = pool_c.clone();
                            pool.push(new_opt.clone());
                            let resolved = resolve_opts(&next, &pool);
                            ctrl_c.update(cx, |s, cx| {
                                s.created_options.push(new_opt);
                                if !s.controlled {
                                    s.own_values = next.clone();
                                }
                                s.clear_query(window, cx);
                                if !multiple {
                                    s.open = false;
                                }
                                cx.notify();
                            });
                            if let Some(cb) = &cb_c {
                                cb(&next, &resolved, window, cx);
                            }
                        })
                        .child(
                            canvas(
                                move |bounds, _, _| {
                                    if let Ok(mut list) = rb_pre.try_borrow_mut()
                                        && create_idx < list.len()
                                    {
                                        list[create_idx] = Some(bounds);
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(
                            div()
                                .size(px(24.))
                                .flex_none()
                                .rounded(px(999.))
                                .border_1()
                                .border_color(look.edge)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div().size(px(13.)).child(
                                        canvas(|_, _, _| {}, {
                                            let col = look.muted;
                                            move |bounds, _, window, _| {
                                                paint_plus(bounds, col, window);
                                            }
                                        })
                                        .size_full(),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(look.ink)
                                .child(create_lbl),
                        )
                        .into_any_element(),
                );
            }

            let selected_count = current_values.len();
            let narrow_pop = self.width.is_some_and(|w| w <= px(380.));
            let kbd_chip = |text: &'static str| {
                div()
                    .min_w(px(18.))
                    .h(px(18.))
                    .px(px(4.))
                    .rounded(px(5.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child(text)
            };

            let tray = div()
                .id((self.id.clone(), "pop"))
                .p(TRAY_PAD)
                .rounded(TRAY_RADIUS)
                .bg(look.tray)
                .shadow(look.pop_shadows)
                .opacity(enter_t)
                .child(
                    div()
                        .rounded(CARD_RADIUS)
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line)
                        .overflow_hidden()
                        .child(
                            div()
                                .id((self.id.clone(), "list"))
                                .role(Role::List)
                                .relative()
                                .p(px(4.))
                                .max_h(LIST_MAX_HEIGHT)
                                .overflow_y_scroll()
                                .child(pill_layer)
                                .children(list_items),
                        ),
                )
                .child(
                    div()
                        .h(FOOTER_HEIGHT)
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(
                            div()
                                .font_features(paint::tabular_figures())
                                .child(format!("{selected_count}\u{00a0}selected")),
                        )
                        .when(!narrow_pop, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .child(kbd_chip("↑"))
                                    .child(kbd_chip("↓"))
                                    .child(div().mx(px(4.)).child("to move"))
                                    .child(kbd_chip("↵"))
                                    .child(div().ml(px(4.)).child(if self.multiple {
                                        "to toggle"
                                    } else {
                                        "to pick"
                                    })),
                            )
                        }),
                )
                .into_any_element();

            Some(tray)
        } else {
            None
        };

        let ctrl_open = ctrl_entity.clone();
        let ctrl_dismiss = ctrl_entity.clone();

        let body = ComboboxHostElement {
            id: self.id.clone(),
            field: field_box,
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity,
        };

        base::Combobox::new((self.id.clone(), "base"))
            .open(is_open)
            .disabled(self.disabled)
            .focus_handle(&input_focus)
            .content_focus_handle(&list_focus)
            .on_open_change(move |next, _, cx| {
                ctrl_open.update(cx, |s, cx| {
                    s.open = next;
                    if next {
                        s.open_since = Some(Instant::now());
                    }
                    cx.notify();
                });
            })
            .on_dismiss(move |_, cx| {
                ctrl_dismiss.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            })
            .w_full()
            .max_w(px(440.))
            .min_w_0()
            .flex()
            .flex_col()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .text_color(look.text)
            .when_some(self.width, |d, w| d.w(w).max_w(w))
            .when(self.disabled, |d| d.opacity(0.55))
            .when_some(self.label, |d, lbl| {
                let fh = input_focus.clone();
                d.child(
                    div()
                        .ml(px(2.))
                        .mb(px(7.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .when(!self.disabled, |l| {
                            l.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                fh.focus(window, cx);
                            })
                        })
                        .child(lbl),
                )
            })
            .child(body)
            .into_any_element()
    }
}

struct ComboboxHostElement {
    id: ElementId,
    field: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<ComboboxController>,
}

impl IntoElement for ComboboxHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct ComboboxHostPrepaint {
    field_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for ComboboxHostElement {
    type RequestLayoutState = ();
    type PrepaintState = ComboboxHostPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "cbx-host").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.field.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> ComboboxHostPrepaint {
        self.field.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let field_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredComboboxPopup {
                id: self.id.clone(),
                tray: Some(pop),
                trigger_bounds: self.trigger_bounds.clone(),
                enter_t: self.enter_t,
                inline: self.inline,
                controller: self.controller.clone(),
            }
            .into_any_element();
            if self.inline {
                let mut el = anchored;
                let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                el.layout_as_root(avail, window, cx);
                el.prepaint_at(point(px(0.), px(0.)), window, cx);
                Some(el)
            } else {
                window.defer_draw(anchored, point(px(0.), px(0.)), 1000, None);
                None
            }
        } else {
            None
        };

        ComboboxHostPrepaint {
            field_hitbox,
            inline_popup,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut ComboboxHostPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.field.paint(window, cx);
        if let Some(mut pop) = prepaint.inline_popup.take() {
            pop.paint(window, cx);
            return;
        }
        let field_hb = prepaint.field_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                return;
            }
            if ctrl.read(cx).open && !field_hb.is_hovered(window) {
                ctrl.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }
        });
    }
}

struct AnchoredComboboxPopup {
    id: ElementId,
    tray: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<ComboboxController>,
}

impl IntoElement for AnchoredComboboxPopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredComboboxPrepaint {
    tray: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredComboboxPopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredComboboxPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "cbx-pop-anchor").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            window.request_layout(gpui_kit::Style::default(), [], cx),
            (),
        )
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnchoredComboboxPrepaint {
        let tb = self.trigger_bounds.get();
        let target_w = tb.size.width;
        let mut tray = div()
            .w(target_w)
            .child(self.tray.take().expect("tray"))
            .into_any_element();
        let avail = size(
            AvailableSpace::Definite(target_w),
            AvailableSpace::MinContent,
        );
        let popup_size = tray.layout_as_root(avail, window, cx);
        let viewport = if self.inline {
            Bounds::new(
                point(px(-1_000_000.), px(-1_000_000.)),
                size(px(2_000_000.), px(2_000_000.)),
            )
        } else {
            Bounds::new(point(px(0.), px(0.)), window.viewport_size())
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let placed = overlay::place_side_with(
            tb,
            popup_size,
            viewport,
            OverlaySide::Bottom,
            OverlayAlign::Start,
            px(6.),
            VIEWPORT_MARGIN,
            rtl,
            PlaceOptions {
                flip_align: false,
                flip_align_beside: false,
                prefer_bottom_fallback: true,
            },
        );
        let drift = placed.side.enter_drift(self.enter_t, DRIFT);
        let origin = placed.origin + drift;
        tray.prepaint_at(origin, window, cx);
        let popup_hitbox =
            window.insert_hitbox(Bounds::new(origin, popup_size), HitboxBehavior::BlockMouse);
        AnchoredComboboxPrepaint { tray, popup_hitbox }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredComboboxPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hb = prepaint.popup_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && ev.button == MouseButton::Left
                && hb.is_hovered(window)
            {
                let _ = &ctrl;
                cx.stop_propagation();
            }
        });
        prepaint.tray.paint(window, cx);
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, open: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| {
        let y = if open { 24. - vy } else { vy };
        point(bounds.origin.x + px(vx * s), bounds.origin.y + px(y * s))
    };
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(7., 10.));
    b.line_to(p(12., 15.));
    b.line_to(p(17., 10.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.2 * s));
    b.move_to(p(5., 12.5));
    b.line_to(p(9.5, 17.));
    b.line_to(p(19., 7.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_x(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 12.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.0 * s));
    b.move_to(p(3., 3.));
    b.line_to(p(9., 9.));
    b.move_to(p(9., 3.));
    b.line_to(p(3., 9.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_plus(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 16.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.0 * s));
    b.move_to(p(3., 8.));
    b.line_to(p(13., 8.));
    b.move_to(p(8., 3.));
    b.line_to(p(8., 13.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
