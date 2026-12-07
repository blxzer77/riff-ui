//! riff-uiux `TreeView`: nested hierarchy of folders and files with rotating
//! chevrons, indent guides (darkened around the selected row), single selection,
//! optional open/closed icons and quiet meta text, and full WAI-ARIA tree
//! keyboard navigation with type-ahead.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, point, prelude::FluentBuilder as _, px, svg,
};

use crate::button::ButtonIcon;
use crate::paint;
use crate::theme::RiffTheme;
use style::{
    CHEV_GLYPH, CHEV_SIZE, DISABLED_OPACITY, EMPTY_FONT_SIZE, FONT_SIZE, ICON_MARGIN_END,
    ICON_SIZE, INDENT_STEP, LINE_HEIGHT, Look, META_FONT_SIZE, META_LINE_HEIGHT, META_MARGIN_START,
    PAD_X, ROW_GAP, ROW_HEIGHT,
};

pub type TreeExpandedHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type TreeSelectHandler = Rc<dyn Fn(&SharedString, &TreeNode, &mut Window, &mut App) + 'static>;

/// One node in a [`TreeView`].
#[derive(Clone)]
pub struct TreeNode {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<ButtonIcon>,
    pub open_icon: Option<ButtonIcon>,
    pub meta: Option<SharedString>,
    pub disabled: bool,
    /// `Some(vec![])` makes an empty branch (with chevron and empty placeholder).
    /// `None` makes a leaf node.
    pub children: Option<Vec<TreeNode>>,
}

impl TreeNode {
    /// Creates a leaf node.
    pub fn leaf(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            open_icon: None,
            meta: None,
            disabled: false,
            children: None,
        }
    }

    /// Creates a branch node (even with an empty `children` list).
    pub fn branch(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        children: impl Into<Vec<TreeNode>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            open_icon: None,
            meta: None,
            disabled: false,
            children: Some(children.into()),
        }
    }

    pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn open_icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.open_icon = Some(icon.into());
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn is_branch(&self) -> bool {
        self.children.is_some()
    }
}

/// Visual state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct TreeViewPin {
    pub hover_id: Option<SharedString>,
    pub focus_id: Option<SharedString>,
    pub focus_all: bool,
}

#[derive(Clone)]
struct Entry {
    node: TreeNode,
    depth: usize,
    parent: Option<SharedString>,
    kids: Option<Vec<Entry>>,
}

fn normalize(items: &[TreeNode]) -> (Vec<Entry>, HashMap<SharedString, Entry>) {
    fn walk(
        list: &[TreeNode],
        depth: usize,
        parent: Option<SharedString>,
        seen: &mut HashSet<SharedString>,
        by_id: &mut HashMap<SharedString, Entry>,
    ) -> Vec<Entry> {
        let mut accepted = Vec::new();
        for node in list {
            if seen.insert(node.id.clone()) {
                accepted.push(node.clone());
            }
        }
        let mut out = Vec::with_capacity(accepted.len());
        for node in accepted {
            let kids = node
                .children
                .as_ref()
                .map(|c| walk(c, depth + 1, Some(node.id.clone()), seen, by_id));
            let entry = Entry {
                node,
                depth,
                parent: parent.clone(),
                kids,
            };
            by_id.insert(entry.node.id.clone(), entry.clone());
            out.push(entry);
        }
        out
    }

    let mut seen = HashSet::new();
    let mut by_id = HashMap::new();
    let roots = walk(items, 0, None, &mut seen, &mut by_id);
    (roots, by_id)
}

fn collect_visible(roots: &[Entry], open: &HashSet<SharedString>) -> Vec<Entry> {
    fn walk(list: &[Entry], open: &HashSet<SharedString>, out: &mut Vec<Entry>) {
        for e in list {
            out.push(e.clone());
            if let Some(kids) = &e.kids
                && open.contains(&e.node.id)
            {
                walk(kids, open, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(roots, open, &mut out);
    out
}

pub(crate) fn compute_indent(depth: usize, width: Option<f32>) -> f32 {
    let raw = depth as f32 * INDENT_STEP;
    match width {
        Some(w) if w > 0. => raw.min(w * 0.45),
        _ => raw,
    }
}

struct TreeState {
    focus_handle: FocusHandle,
    initialized: bool,
    inner_open: Vec<SharedString>,
    inner_selected: Option<SharedString>,
    focused_id: Option<SharedString>,
    hovered_id: Option<SharedString>,
    typed_text: String,
    typed_at: Option<Instant>,
    measured_width: Option<f32>,
}

impl TreeState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            initialized: false,
            inner_open: Vec::new(),
            inner_selected: None,
            focused_id: None,
            hovered_id: None,
            typed_text: String::new(),
            typed_at: None,
            measured_width: None,
        }
    }

    fn init_if_needed(
        &mut self,
        default_expanded: &[SharedString],
        default_selected: &Option<SharedString>,
    ) {
        if !self.initialized {
            self.initialized = true;
            self.inner_open = default_expanded.to_vec();
            self.inner_selected = default_selected.clone();
        }
    }

    fn type_ahead(&mut self, ch: &str, from: usize, nav: &[Entry]) -> Option<SharedString> {
        let now = Instant::now();
        let expired = self
            .typed_at
            .map(|at| now.duration_since(at) > Duration::from_millis(700))
            .unwrap_or(true);
        if expired {
            self.typed_text.clear();
        }
        self.typed_text.push_str(ch);
        self.typed_at = Some(now);

        let q = self.typed_text.to_lowercase();
        let first = q.chars().next()?;
        let same = q.chars().all(|c| c == first);
        let needle: String = if same { first.to_string() } else { q };
        let start = if same { from + 1 } else { from };
        let n = nav.len();
        if n == 0 {
            return None;
        }
        for k in 0..n {
            let e = &nav[(start + k) % n];
            if e.node
                .label
                .trim_start()
                .to_lowercase()
                .starts_with(&needle)
            {
                return Some(e.node.id.clone());
            }
        }
        None
    }
}

/// Nested hierarchical tree view matching riff-uiux's `TreeView`.
#[derive(IntoElement)]
pub struct TreeView {
    id: ElementId,
    items: Vec<TreeNode>,
    expanded: Option<Vec<SharedString>>,
    default_expanded: Vec<SharedString>,
    on_expanded_change: Option<TreeExpandedHandler>,
    selected: Option<Option<SharedString>>,
    default_selected: Option<SharedString>,
    on_select: Option<TreeSelectHandler>,
    guides: bool,
    empty_text: SharedString,
    aria_label: Option<SharedString>,
    width: Option<Pixels>,
    pin: TreeViewPin,
}

impl TreeView {
    pub fn new(id: impl Into<ElementId>, items: impl Into<Vec<TreeNode>>) -> Self {
        Self {
            id: id.into(),
            items: items.into(),
            expanded: None,
            default_expanded: Vec::new(),
            on_expanded_change: None,
            selected: None,
            default_selected: None,
            on_select: None,
            guides: true,
            empty_text: "Empty".into(),
            aria_label: None,
            width: None,
            pin: TreeViewPin::default(),
        }
    }

    /// Controlled list of expanded branch ids.
    pub fn expanded(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.expanded = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    /// Uncontrolled initial expanded branch ids.
    pub fn default_expanded(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_expanded = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_expanded_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expanded_change = Some(Rc::new(handler));
        self
    }

    /// Controlled selected row id (`None` clears selection).
    pub fn selected(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.selected = Some(id.map(Into::into));
        self
    }

    /// Uncontrolled initial selected row id.
    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        self.default_selected = Some(id.into());
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &TreeNode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn guides(mut self, guides: bool) -> Self {
        self.guides = guides;
        self
    }

    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = text.into();
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn pin(mut self, pin: TreeViewPin) -> Self {
        self.pin = pin;
        self
    }
}

struct RenderCtx {
    root_id: ElementId,
    state: Entity<TreeState>,
    focus_handle: FocusHandle,
    look: Look,
    guides: bool,
    empty_text: SharedString,
    open_list: Rc<Vec<SharedString>>,
    open_set: Rc<HashSet<SharedString>>,
    selected: Option<SharedString>,
    focused_id: Option<SharedString>,
    hovered_id: Option<SharedString>,
    tree_focused: bool,
    controlled_expanded: bool,
    controlled_selected: bool,
    on_expanded_change: Option<TreeExpandedHandler>,
    on_select: Option<TreeSelectHandler>,
    width_px: Option<f32>,
    pin: TreeViewPin,
}

impl RenderCtx {
    fn render_level(&self, entries: &[Entry]) -> Vec<AnyElement> {
        entries.iter().map(|e| self.render_entry(e)).collect()
    }

    fn render_entry(&self, entry: &Entry) -> AnyElement {
        let node = &entry.node;
        let is_branch = entry.kids.is_some();
        let is_open = is_branch && self.open_set.contains(&node.id);
        let is_selected = self.selected.as_ref() == Some(&node.id);
        let is_disabled = node.disabled;
        let is_hovered = self.hovered_id.as_ref() == Some(&node.id)
            || self.pin.hover_id.as_ref() == Some(&node.id);
        let is_focused = self.pin.focus_all
            || self.pin.focus_id.as_ref() == Some(&node.id)
            || (self.tree_focused && self.focused_id.as_ref() == Some(&node.id));

        let indent = compute_indent(entry.depth, self.width_px);
        let pad_left = px(PAD_X + indent);
        let pad_right = px(PAD_X);

        let bg = if is_selected {
            self.look.fill
        } else if is_hovered && !is_disabled {
            self.look.wash
        } else {
            Hsla::transparent_black()
        };

        let text_color = if is_selected {
            self.look.ink
        } else {
            self.look.text
        };
        let chev_color = if is_hovered && !is_disabled {
            self.look.meta
        } else {
            self.look.faint
        };
        let icon_color = if is_selected {
            self.look.ink
        } else {
            self.look.icon
        };

        let icon = if is_open {
            node.open_icon.as_ref().or(node.icon.as_ref())
        } else {
            node.icon.as_ref()
        };

        let state_hover = self.state.clone();
        let id_hover = node.id.clone();

        let id_row_click = node.id.clone();
        let node_click = node.clone();
        let open_list_row = self.open_list.clone();
        let open_set_row = self.open_set.clone();
        let state_row = self.state.clone();
        let focus_row = self.focus_handle.clone();
        let ctrl_exp_row = self.controlled_expanded;
        let ctrl_sel_row = self.controlled_selected;
        let on_exp_row = self.on_expanded_change.clone();
        let on_sel_row = self.on_select.clone();

        let chev_slot = {
            let mut slot = div()
                .id((self.root_id.clone(), format!("chev-{}", node.id)))
                .flex_none()
                .size(px(CHEV_SIZE))
                .flex()
                .items_center()
                .justify_center();
            if is_branch {
                let id_chev = node.id.clone();
                let open_list_c = self.open_list.clone();
                let open_set_c = self.open_set.clone();
                let state_c = self.state.clone();
                let ctrl_exp_c = self.controlled_expanded;
                let on_exp_c = self.on_expanded_change.clone();

                slot = slot
                    .child(chevron_el(is_open, chev_color))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if is_disabled {
                            return;
                        }
                        let to = !open_set_c.contains(&id_chev);
                        let mut next = (*open_list_c).clone();
                        if to {
                            next.push(id_chev.clone());
                        } else {
                            next.retain(|x| x != &id_chev);
                        }
                        if !ctrl_exp_c {
                            let next_inner = next.clone();
                            state_c.update(cx, |s, cx| {
                                s.inner_open = next_inner;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_exp_c {
                            cb(&next, window, cx);
                        }
                    });
            }
            slot
        };

        let mut row = div()
            .id((self.root_id.clone(), format!("row-{}", node.id)))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(ROW_GAP)
            .h(ROW_HEIGHT)
            .pl(pad_left)
            .pr(pad_right)
            .rounded(self.look.radius)
            .bg(bg)
            .overflow_hidden()
            .when(is_disabled, |el| {
                el.opacity(DISABLED_OPACITY).cursor_not_allowed()
            })
            .when(!is_disabled, |el| el.cursor_pointer())
            .on_hover(move |hovered, _, cx| {
                state_hover.update(cx, |s, cx| {
                    let next = if *hovered {
                        Some(id_hover.clone())
                    } else if s.hovered_id.as_ref() == Some(&id_hover) {
                        None
                    } else {
                        s.hovered_id.clone()
                    };
                    if s.hovered_id != next {
                        s.hovered_id = next;
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                if is_disabled {
                    return;
                }
                focus_row.focus(window, cx);
                state_row.update(cx, |s, cx| {
                    s.focused_id = Some(id_row_click.clone());
                    if !ctrl_sel_row {
                        s.inner_selected = Some(id_row_click.clone());
                    }
                    cx.notify();
                });
                if let Some(cb) = &on_sel_row {
                    cb(&id_row_click, &node_click, window, cx);
                }
                if is_branch {
                    let to = !open_set_row.contains(&id_row_click);
                    let mut next = (*open_list_row).clone();
                    if to {
                        next.push(id_row_click.clone());
                    } else {
                        next.retain(|x| x != &id_row_click);
                    }
                    if !ctrl_exp_row {
                        let next_inner = next.clone();
                        state_row.update(cx, |s, cx| {
                            s.inner_open = next_inner;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_exp_row {
                        cb(&next, window, cx);
                    }
                }
            })
            .child(chev_slot);

        if let Some(ic) = icon {
            row = row.child(
                div()
                    .flex_none()
                    .size(ICON_SIZE)
                    .mr(ICON_MARGIN_END)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path(ic.0.clone())
                            .size(ICON_SIZE)
                            .text_color(icon_color),
                    ),
            );
        }

        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(FONT_SIZE)
                .line_height(LINE_HEIGHT)
                .font_weight(if is_selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(text_color)
                .child(node.label.clone()),
        );

        if let Some(meta) = &node.meta {
            let mut meta_el = div()
                .flex_none()
                .ml(META_MARGIN_START)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(META_FONT_SIZE)
                .line_height(META_LINE_HEIGHT)
                .text_color(self.look.meta)
                .font_features(paint::tabular_figures())
                .child(meta.clone());
            if let Some(w) = self.width_px {
                meta_el = meta_el.max_w(px(w * 0.45));
            }
            row = row.child(meta_el);
        }

        if is_focused {
            row = row.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(self.look.radius)
                    .border_2()
                    .border_color(self.look.focus),
            );
        }

        let mut item = div()
            .id((self.root_id.clone(), format!("item-{}", node.id)))
            .role(Role::TreeItem)
            .aria_label(node.label.clone())
            .aria_selected(is_selected)
            .when(is_branch, |el| el.aria_expanded(is_open))
            .flex()
            .flex_col()
            .child(row);

        if let Some(kids) = &entry.kids
            && is_open
        {
            let child_depth = entry.depth + 1;
            let parent_indent = compute_indent(entry.depth, self.width_px);
            let direct_child_selected = self
                .selected
                .as_ref()
                .map(|sel| kids.iter().any(|k| &k.node.id == sel))
                .unwrap_or(false);

            let mut group = div()
                .id((self.root_id.clone(), format!("group-{}", node.id)))
                .role(Role::Group)
                .relative()
                .flex()
                .flex_col();

            if self.guides {
                let guide_x = PAD_X + parent_indent + CHEV_SIZE / 2. - 0.5;
                group = group.child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .bottom(px(2.))
                        .left(px(guide_x))
                        .w(px(1.))
                        .bg(if direct_child_selected {
                            self.look.guide_on
                        } else {
                            self.look.guide
                        }),
                );
            }

            if kids.is_empty() {
                let empty_indent = compute_indent(child_depth, self.width_px);
                group = group.child(
                    div()
                        .flex()
                        .items_center()
                        .h(ROW_HEIGHT)
                        .pl(px(PAD_X + empty_indent + CHEV_SIZE + 5.))
                        .pr(px(PAD_X))
                        .text_size(EMPTY_FONT_SIZE)
                        .text_color(self.look.faint)
                        .whitespace_nowrap()
                        .child(self.empty_text.clone()),
                );
            } else {
                group = group.children(self.render_level(kids));
            }

            item = item.child(group);
        }

        item.into_any_element()
    }
}

impl RenderOnce for TreeView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();

        let state: Entity<TreeState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| TreeState::new(cx));

        let (roots, by_id) = normalize(&self.items);

        state.update(cx, |s, _| {
            s.init_if_needed(&self.default_expanded, &self.default_selected);
        });

        let controlled_expanded = self.expanded.is_some();
        let controlled_selected = self.selected.is_some();

        let (focus_handle, open_list, selected, mut focused_id, hovered_id, measured_width) = {
            let s = state.read(cx);
            let open_list = self
                .expanded
                .clone()
                .unwrap_or_else(|| s.inner_open.clone());
            let selected = self
                .selected
                .clone()
                .unwrap_or_else(|| s.inner_selected.clone());
            (
                s.focus_handle.clone(),
                open_list,
                selected,
                s.focused_id.clone(),
                s.hovered_id.clone(),
                s.measured_width,
            )
        };

        let open_set: HashSet<SharedString> = open_list.iter().cloned().collect();
        let visible = collect_visible(&roots, &open_set);
        let nav: Vec<Entry> = visible
            .iter()
            .filter(|e| !e.node.disabled)
            .cloned()
            .collect();

        // If the branch containing the focused row closed, lift focus to nearest visible ancestor.
        if let Some(ref fid) = focused_id {
            let visible_ids: HashSet<&SharedString> = visible.iter().map(|e| &e.node.id).collect();
            if !visible_ids.contains(fid) {
                let mut cur = by_id.get(fid).and_then(|e| e.parent.clone());
                while let Some(ref pid) = cur {
                    if visible_ids.contains(pid) {
                        break;
                    }
                    cur = by_id.get(pid).and_then(|e| e.parent.clone());
                }
                focused_id = cur;
            }
        }

        // Default roving focus target: focused -> selected -> first enabled.
        let active_stop = focused_id
            .clone()
            .filter(|id| nav.iter().any(|e| &e.node.id == id))
            .or_else(|| {
                selected
                    .clone()
                    .filter(|id| nav.iter().any(|e| &e.node.id == id))
            })
            .or_else(|| nav.first().map(|e| e.node.id.clone()));

        let tree_focused = focus_handle.is_focused(window);
        let width_px = self.width.map(f32::from).or(measured_width);

        let open_list_rc = Rc::new(open_list);
        let open_set_rc = Rc::new(open_set);

        let rctx = RenderCtx {
            root_id: self.id.clone(),
            state: state.clone(),
            focus_handle: focus_handle.clone(),
            look,
            guides: self.guides,
            empty_text: self.empty_text.clone(),
            open_list: open_list_rc.clone(),
            open_set: open_set_rc.clone(),
            selected: selected.clone(),
            focused_id: active_stop.clone(),
            hovered_id,
            tree_focused,
            controlled_expanded,
            controlled_selected,
            on_expanded_change: self.on_expanded_change.clone(),
            on_select: self.on_select.clone(),
            width_px,
            pin: self.pin.clone(),
        };

        let children_els = rctx.render_level(&roots);

        // Keyboard handler implementing the full WAI-ARIA tree pattern.
        let state_key = state.clone();
        let nav_key = Rc::new(nav);
        let roots_key = Rc::new(roots);
        let by_id_key = Rc::new(by_id);
        let open_list_key = open_list_rc;
        let open_set_key = open_set_rc;
        let on_exp_key = self.on_expanded_change.clone();
        let on_sel_key = self.on_select.clone();
        let active_stop_key = active_stop;

        let state_measure = state.clone();
        let measure_layer = canvas(
            move |bounds, _, cx| {
                let w = f32::from(bounds.size.width);
                if w > 0. {
                    let prev = state_measure.read(cx).measured_width;
                    if prev.map(|p| (p - w).abs() > 0.5).unwrap_or(true) {
                        let st = state_measure.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.measured_width = Some(w);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let mut root = div()
            .id(self.id)
            .role(Role::Tree)
            .when_some(self.aria_label, |el, l| el.aria_label(l))
            .track_focus(&focus_handle)
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .font_family(font_family)
            .text_size(FONT_SIZE)
            .line_height(LINE_HEIGHT)
            .text_color(look.text)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let m = &ev.keystroke.modifiers;
                if m.control || m.platform || m.alt {
                    return;
                }
                let Some(cur_id) = active_stop_key.clone() else {
                    return;
                };
                let Some(at) = nav_key.iter().position(|e| e.node.id == cur_id) else {
                    return;
                };
                let cur = &nav_key[at];
                let is_branch = cur.kids.is_some();
                let is_open = is_branch && open_set_key.contains(&cur.node.id);
                let key = ev.keystroke.key.as_str();

                let set_focus = |target: SharedString, cx: &mut App| {
                    state_key.update(cx, |s, cx| {
                        s.focused_id = Some(target);
                        cx.notify();
                    });
                };

                let set_open_ids = |next: Vec<SharedString>, window: &mut Window, cx: &mut App| {
                    if !controlled_expanded {
                        let next_c = next.clone();
                        state_key.update(cx, |s, cx| {
                            s.inner_open = next_c;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_exp_key {
                        cb(&next, window, cx);
                    }
                };

                let select_cur = |window: &mut Window, cx: &mut App| {
                    if !controlled_selected {
                        let id = cur.node.id.clone();
                        state_key.update(cx, |s, cx| {
                            s.inner_selected = Some(id);
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_sel_key {
                        cb(&cur.node.id, &cur.node, window, cx);
                    }
                };

                let handled = match key {
                    "down" => {
                        if let Some(next) = nav_key.get(at + 1) {
                            set_focus(next.node.id.clone(), cx);
                        }
                        true
                    }
                    "up" => {
                        if at > 0 {
                            set_focus(nav_key[at - 1].node.id.clone(), cx);
                        }
                        true
                    }
                    "home" => {
                        if let Some(first) = nav_key.first() {
                            set_focus(first.node.id.clone(), cx);
                        }
                        true
                    }
                    "end" => {
                        if let Some(last) = nav_key.last() {
                            set_focus(last.node.id.clone(), cx);
                        }
                        true
                    }
                    "right" => {
                        if let Some(kids) = &cur.kids
                            && !cur.node.disabled
                        {
                            if !is_open {
                                let mut next = (*open_list_key).clone();
                                next.push(cur.node.id.clone());
                                set_open_ids(next, window, cx);
                            } else if let Some(first_kid) = kids.iter().find(|k| !k.node.disabled) {
                                set_focus(first_kid.node.id.clone(), cx);
                            }
                        }
                        true
                    }
                    "left" => {
                        if is_open {
                            let mut next = (*open_list_key).clone();
                            next.retain(|x| x != &cur.node.id);
                            set_open_ids(next, window, cx);
                        } else if let Some(parent) = &cur.parent {
                            set_focus(parent.clone(), cx);
                        }
                        true
                    }
                    "enter" => {
                        select_cur(window, cx);
                        if is_branch && !cur.node.disabled {
                            let mut next = (*open_list_key).clone();
                            if is_open {
                                next.retain(|x| x != &cur.node.id);
                            } else {
                                next.push(cur.node.id.clone());
                            }
                            set_open_ids(next, window, cx);
                        }
                        true
                    }
                    "space" => {
                        select_cur(window, cx);
                        true
                    }
                    _ => {
                        let key_char = ev.keystroke.key_char.as_deref().unwrap_or(key);
                        if key_char == "*" {
                            let siblings: &[Entry] = cur
                                .parent
                                .as_ref()
                                .and_then(|pid| by_id_key.get(pid))
                                .and_then(|p| p.kids.as_deref())
                                .unwrap_or(roots_key.as_slice());
                            let mut next = (*open_list_key).clone();
                            let mut added = false;
                            for s in siblings {
                                if s.kids.is_some()
                                    && !s.node.disabled
                                    && !open_set_key.contains(&s.node.id)
                                {
                                    next.push(s.node.id.clone());
                                    added = true;
                                }
                            }
                            if added {
                                set_open_ids(next, window, cx);
                            }
                            true
                        } else if key_char.chars().count() == 1
                            && key_char.chars().all(|c| !c.is_whitespace())
                        {
                            let target =
                                state_key.update(cx, |s, _| s.type_ahead(key_char, at, &nav_key));
                            if let Some(id) = target {
                                set_focus(id, cx);
                            }
                            true
                        } else {
                            false
                        }
                    }
                };
                if handled {
                    cx.stop_propagation();
                }
            })
            .child(measure_layer)
            .children(children_els);

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full();
        }

        root
    }
}

/// 14×14 chevron (`M9 6c0 0 6 4.42 6 6s-6 6-6 6` on 24×24 viewBox, rotated 90° CW when open).
fn chevron_el(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let (rx, ry) = if open { (24. - y, x) } else { (x, y) };
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            let mut pb = PathBuilder::stroke(px(2.0 * s));
            pb.move_to(p(9., 6.));
            pb.cubic_bezier_to(p(15., 12.), p(9., 6.), p(15., 10.42));
            pb.cubic_bezier_to(p(9., 18.), p(15., 13.58), p(9., 18.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(CHEV_GLYPH)
    .into_any_element()
}
