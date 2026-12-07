//! riff-uiux `WorldMapContinental`: 540 × 242 world map illustration with one
//! highlighted continent, soft drop shadow, animated outside-masked pastel
//! coastline glow + 3 crisp dashed bands, and an optional top-left continent
//! switcher dropdown.

mod data;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, div, img, px,
};

use crate::map_render::{
    CachedMapBase, MapBaseSpec, SwitcherProps, build_map_base, compose_map_frame, first_subpath,
    render_map_switcher,
};
use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const VIEW_W: f32 = 540.0;
pub(crate) const VIEW_H: f32 = 242.0;

/// Highlightable continent in [`WorldMapContinental`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Continent {
    NorthAmerica,
    SouthAmerica,
    #[default]
    Europe,
    Africa,
    Asia,
    Oceania,
}

impl Continent {
    pub const ALL: [Self; 6] = [
        Self::NorthAmerica,
        Self::SouthAmerica,
        Self::Europe,
        Self::Africa,
        Self::Asia,
        Self::Oceania,
    ];

    pub const NAMES: [&'static str; 6] = [
        "North America",
        "South America",
        "Europe",
        "Africa",
        "Asia",
        "Oceania",
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES[self.index()]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::NorthAmerica => "north-america",
            Self::SouthAmerica => "south-america",
            Self::Europe => "europe",
            Self::Africa => "africa",
            Self::Asia => "asia",
            Self::Oceania => "oceania",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "north-america" => Some(Self::NorthAmerica),
            "south-america" => Some(Self::SouthAmerica),
            "europe" => Some(Self::Europe),
            "africa" => Some(Self::Africa),
            "asia" => Some(Self::Asia),
            "oceania" => Some(Self::Oceania),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::NorthAmerica => 0,
            Self::SouthAmerica => 1,
            Self::Europe => 2,
            Self::Africa => 3,
            Self::Asia => 4,
            Self::Oceania => 5,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::NorthAmerica => data::NORTH_AMERICA,
            Self::SouthAmerica => data::SOUTH_AMERICA,
            Self::Europe => data::EUROPE,
            Self::Africa => data::AFRICA,
            Self::Asia => data::ASIA,
            Self::Oceania => data::OCEANIA,
        }
    }

    fn all_paths() -> [&'static str; 6] {
        [
            data::NORTH_AMERICA,
            data::SOUTH_AMERICA,
            data::EUROPE,
            data::AFRICA,
            data::ASIA,
            data::OCEANIA,
        ]
    }
}

pub type ContinentChangeHandler = Rc<dyn Fn(Continent, &mut Window, &mut App) + 'static>;

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct WorldMapPin {
    pub freeze: Option<Duration>,
    pub menu_open: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BaseKey {
    continent: Continent,
    w: u32,
    h: u32,
    dark: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    base: BaseKey,
    phase_ms_bucket: u32,
}

struct MapState {
    own: Continent,
    open: bool,
    started: Instant,
    root_width: Cell<Pixels>,
    bases: HashMap<BaseKey, CachedMapBase>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// World map illustration highlighting one continent with an animated pastel
/// coastline band and an optional switcher menu.
#[derive(IntoElement)]
pub struct WorldMapContinental {
    id: ElementId,
    continent: Option<Continent>,
    default_continent: Continent,
    show_switcher: bool,
    label: Option<SharedString>,
    on_continent_change: Option<ContinentChangeHandler>,
    pin: Option<WorldMapPin>,
}

impl WorldMapContinental {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            continent: None,
            default_continent: Continent::Europe,
            show_switcher: true,
            label: None,
            on_continent_change: None,
            pin: None,
        }
    }

    pub fn continent(mut self, continent: Continent) -> Self {
        self.continent = Some(continent);
        self
    }

    pub fn default_continent(mut self, continent: Continent) -> Self {
        self.default_continent = continent;
        self
    }

    pub fn show_switcher(mut self, show: bool) -> Self {
        self.show_switcher = show;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_continent_change(
        mut self,
        f: impl Fn(Continent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_continent_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: WorldMapPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for WorldMapContinental {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_c = self.default_continent;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                MapState {
                    own: init_c,
                    open: false,
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    bases: HashMap::new(),
                    last_frame: None,
                }
            });

        let (own, open, root_w, started) = {
            let s = state.read(cx);
            (
                s.own,
                pin.as_ref().and_then(|p| p.menu_open).unwrap_or(s.open),
                s.root_width.get().as_f32(),
                s.started,
            )
        };

        let current = self.continent.unwrap_or(own);
        let disp_w = if root_w > 1.0 { root_w } else { VIEW_W };
        let disp_h = disp_w * (VIEW_H / VIEW_W);
        let switcher_scale = (disp_w / 540.0).min(disp_h / 260.0).clamp(0.62, 1.0);

        // Rasterize at up to 2x logical pixel density, capped cleanly at 1080×484
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_w = ((disp_w * scale).round() as u32).clamp(270, 1080);
        let rast_h = ((rast_w as f32 * (VIEW_H / VIEW_W)).round() as u32).max(120);

        let phase_secs = match frozen {
            Some(d) => d.as_secs_f32(),
            None => started.elapsed().as_secs_f32(),
        };

        if frozen.is_none() {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let base_key = BaseKey {
            continent: current,
            w: rast_w,
            h: rast_h,
            dark,
        };
        // Quantize live animation frames to ~30fps (~33ms) for smooth motion & light CPU
        let phase_bucket = if frozen.is_some() {
            (phase_secs * 1000.0).round() as u32
        } else {
            ((phase_secs * 30.0).floor() as u32) * 33
        };
        let frame_key = FrameKey {
            base: base_key,
            phase_ms_bucket: phase_bucket,
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref img)) = s.last_frame
                && k == frame_key
            {
                return Some(img.clone());
            }
            let focus_path = current.path();
            let perim = first_subpath(focus_path);
            let all = Continent::all_paths();
            let base = s.bases.entry(base_key).or_insert_with(|| {
                build_map_base(&MapBaseSpec {
                    w: rast_w,
                    h: rast_h,
                    view_w: VIEW_W,
                    view_h: VIEW_H,
                    shine_x2: VIEW_W,
                    shine_y2: VIEW_H,
                    bg_fill_paths: &all,
                    bg_fill_color: if dark { hex(0x2a2a2d) } else { hex(0xe8e8e8) },
                    bg_stroke_width: 0.5,
                    neighbor_paths: &[],
                    neighbor_stroke_color: hex(0x000000),
                    neighbor_stroke_width: 0.0,
                    neighbor_fade: None,
                    focus_paths: &[focus_path],
                    focus_fill_color: if dark { hex(0x46464c) } else { hex(0xffffff) },
                    focus_stroke_color: if dark {
                        rgba(255, 255, 255, 0.12)
                    } else {
                        hex(0xe2e2e2)
                    },
                    focus_stroke_width: 0.5,
                    drop_dy: 2.0,
                    drop_sigma: 2.5,
                    drop_color: if dark {
                        rgba(0, 0, 0, 0.45)
                    } else {
                        rgba(31, 33, 40, 0.10)
                    },
                    perimeter_path: perim,
                })
            });
            let built = compose_map_frame(base, perim, phase_secs);
            if let Some(ref im) = built {
                s.last_frame = Some((frame_key, im.clone()));
            }
            built
        });

        let aria_label = self.label.unwrap_or_else(|| {
            SharedString::from(format!("World map with {} highlighted", current.name()))
        });

        let st_w = state.clone();
        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .w_full()
            .h(px(disp_h))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );

        if let Some(im) = frame_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }

        if self.show_switcher {
            let st_tog = state.clone();
            let st_cls = state.clone();
            let st_pick = state.clone();
            let controlled = self.continent.is_some();
            let on_cb = self.on_continent_change.clone();

            let switcher = render_map_switcher(
                SwitcherProps {
                    id: ElementId::from((self.id.clone(), "sw")),
                    trigger_aria: SharedString::from(format!("Continent: {}", current.name())),
                    listbox_aria: "Select a continent".into(),
                    current_name: current.name(),
                    options: &Continent::NAMES,
                    selected_idx: current.index(),
                    open,
                    scale: switcher_scale,
                },
                &theme,
                move |_, cx| {
                    st_tog.update(cx, |s, cx| {
                        s.open = !s.open;
                        cx.notify();
                    });
                },
                move |_, cx| {
                    st_cls.update(cx, |s, cx| {
                        if s.open {
                            s.open = false;
                            cx.notify();
                        }
                    });
                },
                move |idx, window, cx| {
                    let next = Continent::ALL[idx];
                    let changed = next != current;
                    st_pick.update(cx, |s, cx| {
                        if !controlled {
                            s.own = next;
                        }
                        s.open = false;
                        cx.notify();
                    });
                    if changed && let Some(cb) = &on_cb {
                        cb(next, window, cx);
                    }
                },
            );
            root = root.child(switcher);
        }

        root
    }
}
