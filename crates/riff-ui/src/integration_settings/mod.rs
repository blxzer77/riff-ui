//! riff-uiux `IntegrationSettings`: settings card for a connected service with
//! on/off sync switch, API key generator/mask/copy, validated site domain input,
//! searchable time-zone picker, and dirty save bar.

mod style;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, CursorStyle, ElementId, Entity,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window, canvas, deferred, div, font,
    linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

/// Built-in time zone list matching riff-uiux.
pub const DEFAULT_TIME_ZONES: &[&str] = &[
    "(GMT −08:00) Los Angeles",
    "(GMT −05:00) New York",
    "(GMT −03:00) São Paulo",
    "(GMT +00:00) London",
    "(GMT +01:00) Berlin",
    "(GMT +01:00) Amsterdam",
    "(GMT +01:00) Warsaw",
    "(GMT +02:00) Athens",
    "(GMT +04:00) Dubai",
    "(GMT +05:30) Mumbai",
    "(GMT +08:00) Singapore",
    "(GMT +09:00) Tokyo",
    "(GMT +10:00) Sydney",
];

/// Saved / draft configuration values for [`IntegrationSettings`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrationValues {
    pub enabled: bool,
    pub site_url: String,
    pub time_zone: String,
    pub api_key: Option<String>,
}

impl Default for IntegrationValues {
    fn default() -> Self {
        Self {
            enabled: true,
            site_url: String::new(),
            time_zone: DEFAULT_TIME_ZONES[0].to_owned(),
            api_key: None,
        }
    }
}

impl IntegrationValues {
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn site_url(mut self, url: impl Into<String>) -> Self {
        self.site_url = url.into();
        self
    }

    pub fn time_zone(mut self, tz: impl Into<String>) -> Self {
        self.time_zone = tz.into();
        self
    }

    pub fn api_key(mut self, key: Option<impl Into<String>>) -> Self {
        self.api_key = key.map(Into::into);
        self
    }
}

type GenKeyFn = Arc<dyn Fn() -> String>;
type SaveCb = Arc<dyn Fn(&IntegrationValues, &mut Window, &mut App)>;
type ToggleCb = Arc<dyn Fn(bool, &mut Window, &mut App)>;

pub(crate) fn clean_site_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("https://") {
        &trimmed[8..]
    } else if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("http://") {
        &trimmed[7..]
    } else {
        trimmed
    };
    stripped.trim_end_matches('/').to_owned()
}

pub(crate) fn is_valid_domain(domain: &str) -> bool {
    if domain.is_empty() {
        return true;
    }
    if domain.starts_with('-') {
        return false;
    }
    let parts: Vec<&str> = domain.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return false;
        }
        if i == parts.len() - 1 {
            if part.chars().count() < 2 || !part.chars().all(char::is_alphabetic) {
                return false;
            }
        } else if !part.chars().all(|c| c.is_alphanumeric() || c == '-') {
            return false;
        }
    }
    true
}

pub(crate) fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() < 16 {
        "•".repeat(14)
    } else {
        let head: String = chars[..8].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{head}{}{tail}", "•".repeat(14))
    }
}

fn first_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

static DEMO_KEY_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_demo_key() -> String {
    let n = DEMO_KEY_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut x = 0x517c_c1b7_2722_0a95u64 ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut hex = String::with_capacity(32);
    for _ in 0..4 {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let v = x.wrapping_mul(0x2545_f491_4f6c_dd1d);
        hex.push_str(&format!("{:08x}", (v >> 32) as u32));
    }
    format!("sk_live_{hex}")
}

struct SettingsState {
    saved: IntegrationValues,
    draft: IntegrationValues,
    revealed: bool,
    copied: bool,
    zone_open: bool,
    site_input: Entity<InputState>,
    search_input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

/// Connected-service settings card with sync toggle, API key management,
/// validated domain input, searchable time-zone picker, and dirty save bar.
#[derive(IntoElement)]
pub struct IntegrationSettings {
    id: ElementId,
    name: SharedString,
    logo: Option<AnyElement>,
    count: Option<i64>,
    meta: SharedString,
    default_values: IntegrationValues,
    site_hint: SharedString,
    time_zones: Vec<SharedString>,
    on_generate_key: Option<GenKeyFn>,
    on_save: Option<SaveCb>,
    on_toggle: Option<ToggleCb>,
}

impl IntegrationSettings {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            count: None,
            meta: SharedString::default(),
            default_values: IntegrationValues::default(),
            site_hint: "Your store's primary domain, without https://".into(),
            time_zones: DEFAULT_TIME_ZONES
                .iter()
                .map(|z| SharedString::from(*z))
                .collect(),
            on_generate_key: None,
            on_save: None,
            on_toggle: None,
        }
    }

    pub fn logo(mut self, logo: impl IntoElement) -> Self {
        self.logo = Some(logo.into_any_element());
        self
    }

    pub fn count(mut self, count: i64) -> Self {
        self.count = Some(count);
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = meta.into();
        self
    }

    pub fn default_values(mut self, values: IntegrationValues) -> Self {
        self.default_values = values;
        self
    }

    pub fn site_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.site_hint = hint.into();
        self
    }

    pub fn time_zones(mut self, zones: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        let list: Vec<SharedString> = zones.into_iter().map(Into::into).collect();
        if !list.is_empty() {
            self.time_zones = list;
        }
        self
    }

    pub fn on_generate_key(mut self, f: impl Fn() -> String + 'static) -> Self {
        self.on_generate_key = Some(Arc::new(f));
        self
    }

    pub fn on_save(
        mut self,
        cb: impl Fn(&IntegrationValues, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_save = Some(Arc::new(cb));
        self
    }

    pub fn on_toggle(mut self, cb: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Arc::new(cb));
        self
    }
}

fn key_glyph(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    // Key bow ring centered at (10.5, 5.5), r=3.3
                    let steps = 20;
                    let mut ring = PathBuilder::stroke(px(1.8));
                    for i in 0..=steps {
                        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                        let p = pt(10.5 + a.cos() * 3.1, 5.5 + a.sin() * 3.1);
                        if i == 0 {
                            ring.move_to(p);
                        } else {
                            ring.line_to(p);
                        }
                    }
                    if let Ok(p) = ring.build() {
                        window.paint_path(p, color);
                    }
                    // Key shaft + teeth
                    let mut shaft = PathBuilder::stroke(px(1.8));
                    shaft.move_to(pt(8.2, 7.8));
                    shaft.line_to(pt(2.4, 13.6));
                    shaft.line_to(pt(4.5, 13.6));
                    if let Ok(p) = shaft.build() {
                        window.paint_path(p, color);
                    }
                    let mut tooth = PathBuilder::stroke(px(1.6));
                    tooth.move_to(pt(5.0, 11.0));
                    tooth.line_to(pt(6.6, 12.6));
                    if let Ok(p) = tooth.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn clock_glyph(fill: Hsla, hand: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let steps = 24;
                    let mut disc = PathBuilder::fill();
                    for i in 0..=steps {
                        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                        let p = pt(8.0 + a.cos() * 6.5, 8.0 + a.sin() * 6.5);
                        if i == 0 {
                            disc.move_to(p);
                        } else {
                            disc.line_to(p);
                        }
                    }
                    if let Ok(p) = disc.build() {
                        window.paint_path(p, fill);
                    }
                    let mut hands = PathBuilder::stroke(px(1.5));
                    hands.move_to(pt(8.0, 4.5));
                    hands.line_to(pt(8.0, 8.0));
                    hands.line_to(pt(11.0, 8.0));
                    if let Ok(p) = hands.build() {
                        window.paint_path(p, hand);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_glyph(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(3.5, 8.5));
                    pb.line_to(pt(6.5, 11.5));
                    pb.line_to(pt(12.5, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn eye_glyph(hidden: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut top = PathBuilder::stroke(px(1.3));
                    top.move_to(pt(2.0, 8.0));
                    top.curve_to(pt(14.0, 8.0), pt(8.0, 2.2));
                    if let Ok(p) = top.build() {
                        window.paint_path(p, color);
                    }
                    let mut bot = PathBuilder::stroke(px(1.3));
                    bot.move_to(pt(2.0, 8.0));
                    bot.curve_to(pt(14.0, 8.0), pt(8.0, 13.8));
                    if let Ok(p) = bot.build() {
                        window.paint_path(p, color);
                    }
                    if hidden {
                        let mut slash = PathBuilder::stroke(px(1.3));
                        slash.move_to(pt(2.5, 2.5));
                        slash.line_to(pt(13.5, 13.5));
                        if let Ok(p) = slash.build() {
                            window.paint_path(p, color);
                        }
                    } else {
                        let mut pupil = PathBuilder::stroke(px(1.3));
                        let steps = 16;
                        for i in 0..=steps {
                            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                            let p = pt(8.0 + a.cos() * 1.8, 8.0 + a.sin() * 1.8);
                            if i == 0 {
                                pupil.move_to(p);
                            } else {
                                pupil.line_to(p);
                            }
                        }
                        if let Ok(p) = pupil.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn copy_glyph(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    // Front square (3.5..10.5, 5.5..12.5)
                    let mut front = PathBuilder::stroke(px(1.3));
                    front.move_to(pt(3.5, 5.5));
                    front.line_to(pt(10.5, 5.5));
                    front.line_to(pt(10.5, 12.5));
                    front.line_to(pt(3.5, 12.5));
                    front.line_to(pt(3.5, 5.5));
                    if let Ok(p) = front.build() {
                        window.paint_path(p, color);
                    }
                    // Back square edge
                    let mut back = PathBuilder::stroke(px(1.3));
                    back.move_to(pt(5.5, 5.5));
                    back.line_to(pt(5.5, 3.0));
                    back.line_to(pt(13.0, 3.0));
                    back.line_to(pt(13.0, 10.5));
                    back.line_to(pt(10.5, 10.5));
                    if let Ok(p) = back.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for IntegrationSettings {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let mut init = self.default_values.clone();
        if init.time_zone.is_empty()
            && let Some(first) = self.time_zones.first()
        {
            init.time_zone = first.to_string();
        }
        let init_site = init.site_url.clone();
        let look_for_init = look.clone();
        let font_for_init = theme.font_family.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let site_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("yourstore.com");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Site address".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_for_init.ink,
                        muted_foreground: look_for_init.placeholder,
                        caret: look_for_init.ink,
                        selection: look_for_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    if !init_site.is_empty() {
                        st.set_value(init_site.clone(), window, cx);
                    }
                    st
                });
                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search city or offset");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search time zones".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_for_init.ink,
                        muted_foreground: look_for_init.placeholder,
                        caret: look_for_init.ink,
                        selection: look_for_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st
                });
                let _ = font_for_init;
                let sub_site =
                    cx.subscribe(&site_input, |this: &mut SettingsState, inp, ev, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let raw = inp.read(cx).value().to_string();
                            let stripped = clean_site_url(&raw);
                            if this.draft.site_url != stripped {
                                this.draft.site_url = stripped;
                                cx.notify();
                            }
                        }
                    });
                let sub_search =
                    cx.subscribe(&search_input, |_this: &mut SettingsState, _, ev, cx| {
                        if matches!(ev, InputEvent::Change) {
                            cx.notify();
                        }
                    });
                SettingsState {
                    saved: init.clone(),
                    draft: init,
                    revealed: false,
                    copied: false,
                    zone_open: false,
                    site_input,
                    search_input,
                    _subs: vec![sub_site, sub_search],
                }
            },
        );

        let (saved, draft, revealed, copied, zone_open, site_input, search_input) = {
            let s = state.read(cx);
            (
                s.saved.clone(),
                s.draft.clone(),
                s.revealed,
                s.copied,
                s.zone_open,
                s.site_input.clone(),
                s.search_input.clone(),
            )
        };

        // Keep input colors synced with active light/dark theme
        site_input.update(cx, |inp, _| {
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.placeholder,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
        });
        search_input.update(cx, |inp, _| {
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.placeholder,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
        });

        let cleaned_url = clean_site_url(&draft.site_url);
        let url_valid = is_valid_domain(&cleaned_url);
        let dirty = draft.site_url != saved.site_url
            || draft.time_zone != saved.time_zone
            || draft.api_key != saved.api_key;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header
        let logo_tile = div()
            .flex_none()
            .w(px(40.))
            .h(px(40.))
            .rounded(px(11.))
            .bg(look.raised)
            .shadow(look.logo_shadow)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(self.logo.unwrap_or_else(|| {
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.text)
                    .child(first_initial(self.name.as_ref()))
                    .into_any_element()
            }));

        let mut name_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .text_size(px(15.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(22.))
            .text_color(look.ink)
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.name.clone()),
            );

        if let Some(n) = self.count {
            name_row = name_row.child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .rounded(look.count_radius)
                    .bg(look.raised)
                    .border_1()
                    .border_color(look.ring)
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(18.))
                    .text_color(look.text)
                    .child(format_grouped(n.max(0) as u64)),
            );
        }

        let meta_line = if draft.enabled {
            self.meta.clone()
        } else {
            SharedString::from("Paused – no data is synced")
        };

        let st_tog = state.clone();
        let on_tog = self.on_toggle.clone();
        let switch_btn = div()
            .id(ElementId::from((self.id.clone(), "switch")))
            .role(Role::Switch)
            .aria_label(SharedString::from(format!("{} sync", self.name)))
            .test_support()
            .relative()
            .flex_none()
            .w(px(40.))
            .h(px(24.))
            .rounded_full()
            .bg(if draft.enabled {
                look.accent
            } else {
                look.switch_off
            })
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                let next = st_tog.update(cx, |s, cx| {
                    let e = !s.draft.enabled;
                    s.draft.enabled = e;
                    s.saved.enabled = e;
                    if !e {
                        s.zone_open = false;
                    }
                    cx.notify();
                    e
                });
                if let Some(cb) = &on_tog {
                    cb(next, window, cx);
                }
            })
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .left(if draft.enabled { px(19.) } else { px(3.) })
                    .w(px(18.))
                    .h(px(18.))
                    .rounded_full()
                    .bg(crate::paint::hex(0xffffff))
                    .shadow(look.knob_shadow),
            );

        let head = div()
            .w_full()
            .pt(px(14.))
            .pr(px(16.))
            .pb(px(14.))
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(logo_tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(name_row)
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(meta_line),
                    ),
            )
            .child(switch_btn);

        let mut root = div()
            .id(self.id.clone())
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family.clone())
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(head);

        if draft.enabled {
            // Section 1: API key
            let gen_cb = self.on_generate_key.clone();
            let st_gen = state.clone();
            let mut sec_key = div().pt(px(16.)).px(px(18.)).pb(px(18.)).flex().flex_col();

            if let Some(ref key) = draft.api_key {
                let shown = if revealed {
                    key.clone()
                } else {
                    mask_api_key(key)
                };
                let st_eye = state.clone();
                let st_copy = state.clone();
                let key_copy = key.clone();
                let hover_bg = look.hover;
                let ink_hov = look.ink;
                let raised_hov = look.raised_hover;

                let key_row = div()
                    .h(px(42.))
                    .pl(px(14.))
                    .pr(px(6.))
                    .rounded(look.field_radius)
                    .bg(if revealed { look.ok_soft } else { look.well })
                    .when(revealed, |d| d.border_1().border_color(look.ok_ring))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme.font_mono.clone())
                            .text_size(px(12.5))
                            .text_color(look.text)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(shown),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "toggle-key")))
                            .role(Role::Button)
                            .aria_label(if revealed { "Hide key" } else { "Show key" })
                            .test_support()
                            .flex_none()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded(look.mini_radius)
                            .hover(move |s| s.bg(hover_bg).text_color(ink_hov))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_eye.update(cx, |s, cx| {
                                    s.revealed = !s.revealed;
                                    cx.notify();
                                });
                            })
                            .child(eye_glyph(revealed, look.muted)),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "copy-key")))
                            .role(Role::Button)
                            .aria_label("Copy key")
                            .test_support()
                            .flex_none()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded(look.mini_radius)
                            .hover(move |s| s.bg(hover_bg).text_color(ink_hov))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(key_copy.clone()));
                                st_copy.update(cx, |s, cx| {
                                    s.copied = true;
                                    cx.notify();
                                });
                            })
                            .child(if copied {
                                check_glyph(px(15.), look.ok)
                            } else {
                                copy_glyph(look.muted)
                            }),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "regen-key")))
                            .role(Role::Button)
                            .aria_label("Regenerate")
                            .test_support()
                            .flex_none()
                            .min_w(px(92.))
                            .h(px(30.))
                            .ml(px(2.))
                            .px(px(10.))
                            .rounded(look.mini_radius)
                            .bg(look.raised)
                            .shadow(look.regen_shadow)
                            .hover(move |s| s.bg(raised_hov))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                let new_key = gen_cb
                                    .as_ref()
                                    .map(|f| f())
                                    .unwrap_or_else(default_demo_key);
                                st_gen.update(cx, |s, cx| {
                                    s.draft.api_key = Some(new_key);
                                    s.revealed = true;
                                    s.copied = false;
                                    cx.notify();
                                });
                            })
                            .child("Regenerate"),
                    );
                sec_key = sec_key.child(key_row);
                if revealed {
                    sec_key = sec_key.child(
                        div()
                            .mt(px(8.))
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.ok)
                            .child(if copied {
                                "Copied to the clipboard."
                            } else {
                                "Copy it now – it is shown in full only once."
                            }),
                    );
                }
            } else {
                let well_hov = look.well_hover;
                let ink_hov = look.ink;
                sec_key = sec_key.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "gen-key")))
                        .role(Role::Button)
                        .aria_label("Generate a new API key")
                        .test_support()
                        .w_full()
                        .h(px(42.))
                        .px(px(14.))
                        .rounded(look.field_radius)
                        .bg(look.well)
                        .hover(move |s| s.bg(well_hov).text_color(ink_hov))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(14.))
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            let new_key = gen_cb
                                .as_ref()
                                .map(|f| f())
                                .unwrap_or_else(default_demo_key);
                            st_gen.update(cx, |s, cx| {
                                s.draft.api_key = Some(new_key);
                                s.revealed = true;
                                s.copied = false;
                                cx.notify();
                            });
                        })
                        .child("Generate a new API key")
                        .child(key_glyph(look.muted)),
                );
            }

            // Section 2: Site address
            let site_field = div()
                .w_full()
                .h(px(42.))
                .px(px(14.))
                .rounded(look.field_radius)
                .bg(look.field)
                .shadow(if url_valid {
                    look.field_shadow.clone()
                } else {
                    look.field_invalid_shadow
                })
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(14.))
                        .text_color(look.placeholder)
                        .child("https://"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .font_family(theme.font_family.clone())
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child(Input::new(&site_input)),
                )
                .when(!cleaned_url.is_empty() && url_valid, |d| {
                    d.child(check_glyph(px(14.), look.ok))
                });

            let sec_site = div()
                .pt(px(16.))
                .px(px(18.))
                .pb(px(18.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child("Site address"),
                )
                .child(site_field)
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(if url_valid { look.muted } else { look.danger })
                        .child(if url_valid {
                            self.site_hint
                        } else {
                            SharedString::from(
                                "That doesn't look like a domain – try something like yourstore.com",
                            )
                        }),
                );

            // Section 3: Time zone picker
            let st_zbtn = state.clone();
            let search_clear = search_input.clone();
            let f_hov = look.field_hover_shadow.clone();
            let zone_btn = div()
                .id(ElementId::from((self.id.clone(), "zone-btn")))
                .role(Role::Button)
                .aria_label(SharedString::from(format!(
                    "Time zone: {}",
                    draft.time_zone
                )))
                .test_support()
                .w_full()
                .h(px(42.))
                .px(px(14.))
                .rounded(look.field_radius)
                .bg(look.field)
                .shadow(look.field_shadow)
                .hover(move |s| s.shadow(f_hov.clone()))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .text_size(px(14.))
                .text_color(look.ink)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let opening = st_zbtn.update(cx, |s, cx| {
                        s.zone_open = !s.zone_open;
                        cx.notify();
                        s.zone_open
                    });
                    if opening {
                        search_clear.update(cx, |inp, cx| inp.set_value("", window, cx));
                    }
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(draft.time_zone.clone()),
                )
                .child(clock_glyph(look.muted, look.field));

            let mut zone_wrap = div().relative().w_full().child(zone_btn);
            if zone_open {
                let q = search_input.read(cx).value().trim().to_lowercase();
                let filtered: Vec<&SharedString> = self
                    .time_zones
                    .iter()
                    .filter(|z| q.is_empty() || z.to_lowercase().contains(&q))
                    .collect();

                let mut list = div()
                    .id(ElementId::from((self.id.clone(), "zone-list")))
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.));

                if filtered.is_empty() {
                    list = list.child(
                        div()
                            .py(px(12.))
                            .px(px(10.))
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child("No time zone matches."),
                    );
                } else {
                    for (idx, z) in filtered.into_iter().enumerate() {
                        let sel = z.as_ref() == draft.time_zone.as_str();
                        let st_pick = state.clone();
                        let zv = z.to_string();
                        let mh = look.menu_hover;
                        list = list.child(
                            div()
                                .id(ElementId::from((self.id.clone(), format!("tz-{idx}"))))
                                .role(Role::MenuItem)
                                .aria_label(z.clone())
                                .test_support()
                                .min_h(px(32.))
                                .px(px(10.))
                                .rounded(look.mini_radius)
                                .hover(move |s| s.bg(mh))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(13.))
                                .when(sel, |d| {
                                    d.font_weight(FontWeight::MEDIUM)
                                        .text_color(look.accent_text)
                                })
                                .when(!sel, |d| d.text_color(look.ink))
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    st_pick.update(cx, |s, cx| {
                                        s.draft.time_zone = zv.clone();
                                        s.zone_open = false;
                                        cx.notify();
                                    });
                                })
                                .child(z.clone())
                                .when(sel, |d| d.child(check_glyph(px(14.), look.accent_text))),
                        );
                    }
                }

                let st_out = state.clone();
                let menu = div()
                    .id(ElementId::from((self.id.clone(), "zone-menu")))
                    .w_full()
                    .p(px(6.))
                    .rounded(look.menu_radius)
                    .bg(look.menu)
                    .shadow(look.menu_shadow)
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(move |_, _, cx| {
                        st_out.update(cx, |s, cx| {
                            if s.zone_open {
                                s.zone_open = false;
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        div()
                            .w_full()
                            .h(px(34.))
                            .mb(px(4.))
                            .px(px(10.))
                            .rounded((theme.radius - px(1.)).max(px(0.)))
                            .bg(look.menu_search)
                            .flex()
                            .items_center()
                            .font_family(theme.font_family.clone())
                            .text_size(px(13.))
                            .text_color(look.ink)
                            .child(Input::new(&search_input)),
                    )
                    .child(list);

                zone_wrap = zone_wrap.child(
                    deferred(div().absolute().top(px(48.)).left_0().right_0().child(menu))
                        .with_priority(3),
                );
            }

            let sec_zone = div()
                .pt(px(16.))
                .px(px(18.))
                .pb(px(18.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child("Time zone"),
                )
                .child(zone_wrap);

            let card = div()
                .w_full()
                .bg(look.card)
                .border_1()
                .border_color(look.border)
                .rounded(look.card_radius)
                .shadow(look.card_shadow)
                .flex()
                .flex_col()
                .child(sec_key)
                .child(sec_site)
                .child(sec_zone);

            root = root.child(card);

            if dirty {
                let st_disc = state.clone();
                let inp_disc = site_input.clone();
                let st_save = state.clone();
                let inp_save = site_input.clone();
                let on_save = self.on_save.clone();
                let r_hov = look.raised_hover;
                let p_hov_t = look.primary_hover_top;
                let p_hov_b = look.primary_hover_bot;

                let mut save_btn = div()
                    .id(ElementId::from((self.id.clone(), "save")))
                    .role(Role::Button)
                    .aria_label("Save")
                    .test_support()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(look.btn_radius)
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(look.primary_top, 0.),
                        linear_color_stop(look.primary_bot, 1.),
                    ))
                    .shadow(look.primary_shadow)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.primary_fg)
                    .child("Save");

                if url_valid {
                    save_btn = save_btn
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| {
                            s.bg(linear_gradient(
                                180.,
                                linear_color_stop(p_hov_t, 0.),
                                linear_color_stop(p_hov_b, 1.),
                            ))
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let committed = st_save.update(cx, |s, cx| {
                                let cleaned = clean_site_url(&s.draft.site_url);
                                s.draft.site_url = cleaned.clone();
                                s.saved = s.draft.clone();
                                cx.notify();
                                s.saved.clone()
                            });
                            inp_save.update(cx, |inp, cx| {
                                inp.set_value(committed.site_url.clone(), window, cx);
                            });
                            if let Some(cb) = &on_save {
                                cb(&committed, window, cx);
                            }
                        });
                } else {
                    save_btn = save_btn.opacity(0.5);
                }

                let save_bar = div()
                    .w_full()
                    .pt(px(8.))
                    .pb(px(8.))
                    .pl(px(18.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .text_size(px(13.))
                    .text_color(look.text)
                    .child("Unsaved changes")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "discard")))
                                    .role(Role::Button)
                                    .aria_label("Discard")
                                    .test_support()
                                    .h(px(32.))
                                    .px(px(12.))
                                    .rounded(look.btn_radius)
                                    .bg(look.raised)
                                    .shadow(look.btn_shadow)
                                    .hover(move |s| s.bg(r_hov))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        let restored = st_disc.update(cx, |s, cx| {
                                            s.draft = s.saved.clone();
                                            s.revealed = false;
                                            s.copied = false;
                                            cx.notify();
                                            s.saved.site_url.clone()
                                        });
                                        inp_disc.update(cx, |inp, cx| {
                                            inp.set_value(restored, window, cx);
                                        });
                                    })
                                    .child("Discard"),
                            )
                            .child(save_btn),
                    );
                root = root.child(save_bar);
            }
        }

        root
    }
}
