//! riff-uiux `RegionDach`: 540 × 440 regional map illustration of DACH
//! (Germany, Austria, Switzerland) or US, China, India, Brazil, Japan, with
//! radially fading neighbour country outlines, soft drop shadow, animated
//! outside-masked pastel border glow + 3 crisp dashed layers, and a top-left
//! region switcher menu.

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
pub(crate) const VIEW_H: f32 = 440.0;

/// Switchable region in [`RegionDach`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MapRegion {
    #[default]
    Dach,
    Us,
    Cn,
    In,
    Br,
    Jp,
}

impl MapRegion {
    pub const ALL: [Self; 6] = [Self::Dach, Self::Us, Self::Cn, Self::In, Self::Br, Self::Jp];

    pub const NAMES: [&'static str; 6] =
        ["DACH", "United States", "China", "India", "Brazil", "Japan"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self.index()]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Dach => "dach",
            Self::Us => "us",
            Self::Cn => "cn",
            Self::In => "in",
            Self::Br => "br",
            Self::Jp => "jp",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "dach" => Some(Self::Dach),
            "us" => Some(Self::Us),
            "cn" => Some(Self::Cn),
            "in" => Some(Self::In),
            "br" => Some(Self::Br),
            "jp" => Some(Self::Jp),
            _ => None,
        }
    }

    pub fn default_aria_label(self) -> &'static str {
        match self {
            Self::Dach => "Map of the DACH region: Germany, Austria and Switzerland",
            Self::Us => "Map of the United States",
            Self::Cn => "Map of China",
            Self::In => "Map of India",
            Self::Br => "Map of Brazil",
            Self::Jp => "Map of Japan",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Dach => 0,
            Self::Us => 1,
            Self::Cn => 2,
            Self::In => 3,
            Self::Br => 4,
            Self::Jp => 5,
        }
    }

    fn geometry(
        self,
    ) -> (
        &'static [&'static str],
        &'static [&'static str],
        &'static str,
        (f32, f32, f32),
    ) {
        let fade = data::FADES[self.index()];
        match self {
            Self::Dach => (
                data::DACH_LAND,
                data::DACH_NEIGHBORS,
                data::DACH_PERIMETER,
                fade,
            ),
            Self::Us => (
                &[data::US_LAND],
                &[data::US_NEIGHBORS],
                first_subpath(data::US_LAND),
                fade,
            ),
            Self::Cn => (
                &[data::CN_LAND],
                &[data::CN_NEIGHBORS],
                first_subpath(data::CN_LAND),
                fade,
            ),
            Self::In => (
                &[data::IN_LAND],
                &[data::IN_NEIGHBORS],
                first_subpath(data::IN_LAND),
                fade,
            ),
            Self::Br => (
                &[data::BR_LAND],
                &[data::BR_NEIGHBORS],
                first_subpath(data::BR_LAND),
                fade,
            ),
            Self::Jp => (
                &[data::JP_LAND],
                &[data::JP_NEIGHBORS],
                first_subpath(data::JP_LAND),
                fade,
            ),
        }
    }
}

pub type RegionChangeHandler = Rc<dyn Fn(MapRegion, &mut Window, &mut App) + 'static>;

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct RegionDachPin {
    pub freeze: Option<Duration>,
    pub menu_open: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BaseKey {
    region: MapRegion,
    w: u32,
    h: u32,
    dark: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    base: BaseKey,
    phase_ms_bucket: u32,
}

struct RegionState {
    own: MapRegion,
    open: bool,
    started: Instant,
    root_width: Cell<Pixels>,
    bases: HashMap<BaseKey, CachedMapBase>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// DACH / country region map illustration with fading neighbour outlines,
/// animated pastel border band, and optional top-left region switcher menu.
#[derive(IntoElement)]
pub struct RegionDach {
    id: ElementId,
    region: Option<MapRegion>,
    default_region: MapRegion,
    show_switcher: bool,
    label: Option<SharedString>,
    on_region_change: Option<RegionChangeHandler>,
    pin: Option<RegionDachPin>,
}

impl RegionDach {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            region: None,
            default_region: MapRegion::Dach,
            show_switcher: true,
            label: None,
            on_region_change: None,
            pin: None,
        }
    }

    pub fn region(mut self, region: MapRegion) -> Self {
        self.region = Some(region);
        self
    }

    pub fn default_region(mut self, region: MapRegion) -> Self {
        self.default_region = region;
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

    pub fn on_region_change(
        mut self,
        f: impl Fn(MapRegion, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_region_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: RegionDachPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for RegionDach {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_r = self.default_region;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                RegionState {
                    own: init_r,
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

        let current = self.region.unwrap_or(own);
        let disp_w = if root_w > 1.0 { root_w } else { VIEW_W };
        let disp_h = disp_w * (VIEW_H / VIEW_W);
        let switcher_scale = (disp_w / 540.0).clamp(0.62, 1.0);

        let scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_w = ((disp_w * scale).round() as u32).clamp(270, 960);
        let rast_h = ((rast_w as f32 * (VIEW_H / VIEW_W)).round() as u32).max(220);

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
            region: current,
            w: rast_w,
            h: rast_h,
            dark,
        };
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
            let (land, neighbors, perim, fade) = current.geometry();
            let base = s.bases.entry(base_key).or_insert_with(|| {
                build_map_base(&MapBaseSpec {
                    w: rast_w,
                    h: rast_h,
                    view_w: VIEW_W,
                    view_h: VIEW_H,
                    shine_x2: VIEW_W,
                    shine_y2: 220.0,
                    bg_fill_paths: &[],
                    bg_fill_color: hex(0x000000),
                    bg_stroke_width: 0.0,
                    neighbor_paths: neighbors,
                    neighbor_stroke_color: if dark { hex(0x5c5c63) } else { hex(0xa6abb3) },
                    neighbor_stroke_width: 0.7,
                    neighbor_fade: Some(fade),
                    focus_paths: land,
                    focus_fill_color: if dark { hex(0x2c2c30) } else { hex(0xf8f8f8) },
                    focus_stroke_color: if dark { hex(0x4a4a50) } else { hex(0xd6d9de) },
                    focus_stroke_width: 0.9,
                    drop_dy: 3.0,
                    drop_sigma: 3.5,
                    drop_color: if dark {
                        rgba(0, 0, 0, 0.45)
                    } else {
                        rgba(31, 33, 40, 0.07)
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

        let aria_label = self
            .label
            .unwrap_or_else(|| SharedString::from(current.default_aria_label()));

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
            let controlled = self.region.is_some();
            let on_cb = self.on_region_change.clone();

            let switcher = render_map_switcher(
                SwitcherProps {
                    id: ElementId::from((self.id.clone(), "sw")),
                    trigger_aria: SharedString::from(format!("Region: {}", current.name())),
                    listbox_aria: "Select a region".into(),
                    current_name: current.name(),
                    options: &MapRegion::NAMES,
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
                    let next = MapRegion::ALL[idx];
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
