//! riff-uiux `EmailDraft`: agent-written email card waiting for review —
//! switch recipient and tone, edit inline, remove/reattach attachment, send or
//! discard with undo receipt.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::input::{InputEditorStyle, InputEvent, Textarea, TextareaState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, TestSupportExt as _,
    UnderlineStyle, Window, canvas, deferred, div, font, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::tabular_figures;
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

const SEND_DELAY_MS: u64 = 900;

/// Contact entry selectable in [`EmailDraft`]'s recipient menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftContact {
    pub name: SharedString,
    pub email: SharedString,
}

impl DraftContact {
    pub fn new(name: impl Into<SharedString>, email: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
        }
    }

    fn first_name(&self) -> &str {
        self.name.split_whitespace().next().unwrap_or("")
    }
}

/// Text variant generated from the currently chosen recipient.
#[derive(Clone)]
pub struct DraftTone {
    pub id: SharedString,
    pub label: SharedString,
    body: Rc<dyn Fn(&DraftContact) -> String + 'static>,
}

impl DraftTone {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        body: impl Fn(&DraftContact) -> String + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            body: Rc::new(body),
        }
    }

    pub fn format_body(&self, contact: &DraftContact) -> String {
        (self.body)(contact)
    }
}

/// Link appended to the end of the email body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftLink {
    pub label: SharedString,
    pub href: SharedString,
}

impl DraftLink {
    pub fn new(label: impl Into<SharedString>, href: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
        }
    }
}

/// Final email payload delivered to `on_send`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentEmail {
    pub to: DraftContact,
    pub body: SharedString,
    pub attachment: Option<SharedString>,
}

pub type SendHandler = Rc<dyn Fn(&SentEmail, &mut Window, &mut App) + 'static>;
pub type DiscardHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Draft,
    Sending,
    Sent,
    Discarded,
}

#[derive(Clone, PartialEq, Eq)]
enum HoverTarget {
    Recipient,
    MenuOption(usize),
    RemoveFile,
    Reattach,
    Body,
    Tone(SharedString),
    EditBtn,
    Discard,
    Send,
    Undo,
}

pub(crate) fn contact_initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    out
}

pub(crate) fn default_contacts() -> Vec<DraftContact> {
    vec![
        DraftContact::new("Jonas Weber", "jonas@northwind.io"),
        DraftContact::new("Lena Hart", "lena@northwind.io"),
        DraftContact::new("Finance team", "billing@northwind.io"),
    ]
}

pub(crate) fn default_tones() -> Vec<DraftTone> {
    vec![
        DraftTone::new("friendly", "Friendly", |c| {
            format!(
                "Hi {}, a heads-up that your Growth plan renews on October 9 for $8,900 a year. If you'd like to add seats or switch to monthly billing, you can review the quote here:",
                c.first_name()
            )
        }),
        DraftTone::new("short", "Short", |c| {
            format!(
                "Hi {}, your Growth plan renews on October 9 ($8,900/year). Quote for changes:",
                c.first_name()
            )
        }),
        DraftTone::new("formal", "Formal", |c| {
            format!(
                "Dear {}, this is a reminder that your Growth subscription is scheduled to renew on October 9 at $8,900 per year. Should you wish to adjust seats or billing, please review the attached quote:",
                c.name
            )
        }),
    ]
}

struct DraftState {
    to: DraftContact,
    file: Option<SharedString>,
    tone: SharedString,
    edited: Option<String>,
    editing: bool,
    menu: bool,
    phase: Phase,
    hovered: Option<HoverTarget>,
    editor: Entity<TextareaState>,
    _sub: Subscription,
}

impl DraftState {
    fn new(
        contacts: &[DraftContact],
        attachment: Option<SharedString>,
        tones: &[DraftTone],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let to = contacts
            .first()
            .cloned()
            .unwrap_or_else(|| DraftContact::new("", ""));
        let tone = tones.first().map(|t| t.id.clone()).unwrap_or_default();
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(2, 12)
        });
        let sub = cx.subscribe_in(
            &editor,
            window,
            |this, ed, event, _window, cx| match event {
                InputEvent::Change => {
                    if this.editing {
                        this.edited = Some(ed.read(cx).value().to_string());
                        cx.notify();
                    }
                }
                InputEvent::Blur => {
                    if this.editing {
                        this.editing = false;
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } | InputEvent::Focus => {}
            },
        );

        Self {
            to,
            file: attachment,
            tone,
            edited: None,
            editing: false,
            menu: false,
            phase: Phase::Draft,
            hovered: None,
            editor,
            _sub: sub,
        }
    }

    fn pick_contact(&mut self, next: DraftContact, cx: &mut Context<Self>) {
        let prev_full = self.to.name.trim().to_owned();
        let prev_first = self.to.first_name().to_owned();
        if let Some(text) = &mut self.edited {
            if !prev_full.is_empty() {
                *text = text.replace(&prev_full, next.name.trim());
            }
            if !prev_first.is_empty() && prev_first != prev_full {
                *text = text.replace(&prev_first, next.first_name());
            }
        }
        self.to = next;
        self.menu = false;
        cx.notify();
    }

    fn start_editing(&mut self, current_body: String, window: &mut Window, cx: &mut Context<Self>) {
        self.edited = Some(current_body.clone());
        self.editing = true;
        self.editor.update(cx, |s, cx| {
            s.set_value(SharedString::from(current_body), window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }
}

/// Agent-written email draft review card with recipient picker, attachment toggle,
/// tone switcher, inline editing, and Send / Discard + Undo receipt.
#[derive(IntoElement)]
pub struct EmailDraft {
    id: ElementId,
    reference: SharedString,
    account: SharedString,
    amount: SharedString,
    status: Option<SharedString>,
    agent: SharedString,
    contacts: Vec<DraftContact>,
    attachment: Option<SharedString>,
    tones: Vec<DraftTone>,
    link: DraftLink,
    on_send: Option<SendHandler>,
    on_discard: Option<DiscardHandler>,
    immediate_send: bool,
}

impl EmailDraft {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            reference: "SUB-1182".into(),
            account: "Northwind Logistics".into(),
            amount: "$8,900".into(),
            status: Some("Renews in 5 days".into()),
            agent: "Renewal agent".into(),
            contacts: default_contacts(),
            attachment: Some("Renewal-quote.pdf".into()),
            tones: default_tones(),
            link: DraftLink::new("Review quote", "#"),
            on_send: None,
            on_discard: None,
            immediate_send: false,
        }
    }

    pub fn reference(mut self, reference: impl Into<SharedString>) -> Self {
        self.reference = reference.into();
        self
    }

    pub fn account(mut self, account: impl Into<SharedString>) -> Self {
        self.account = account.into();
        self
    }

    pub fn amount(mut self, amount: impl Into<SharedString>) -> Self {
        self.amount = amount.into();
        self
    }

    pub fn status(mut self, status: Option<impl Into<SharedString>>) -> Self {
        self.status = status.map(Into::into);
        self
    }

    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = agent.into();
        self
    }

    pub fn contacts(mut self, contacts: impl IntoIterator<Item = DraftContact>) -> Self {
        self.contacts = contacts.into_iter().collect();
        self
    }

    pub fn attachment(mut self, attachment: Option<impl Into<SharedString>>) -> Self {
        self.attachment = attachment.map(Into::into);
        self
    }

    pub fn tones(mut self, tones: impl IntoIterator<Item = DraftTone>) -> Self {
        self.tones = tones.into_iter().collect();
        self
    }

    pub fn link(mut self, link: DraftLink) -> Self {
        self.link = link;
        self
    }

    pub fn on_send(
        mut self,
        handler: impl Fn(&SentEmail, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    pub fn on_discard(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_discard = Some(Rc::new(handler));
        self
    }

    /// Skip the 900ms sending transition delay (useful in tests).
    pub fn immediate_send(mut self, immediate: bool) -> Self {
        self.immediate_send = immediate;
        self
    }
}

impl RenderOnce for EmailDraft {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_contacts = self.contacts.clone();
        let init_att = self.attachment.clone();
        let init_tones = self.tones.clone();

        let state: Entity<DraftState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| DraftState::new(&init_contacts, init_att, &init_tones, window, cx),
        );

        let snap = state.read(cx);
        let to = snap.to.clone();
        let file = snap.file.clone();
        let tone_id = snap.tone.clone();
        let edited = snap.edited.clone();
        let editing = snap.editing;
        let menu_open = snap.menu;
        let phase = snap.phase;
        let hovered = snap.hovered.clone();
        let editor_entity = snap.editor.clone();

        // Sync inline editor styling
        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };
        editor_entity.update(cx, |s, _| {
            s.set_editor_paddings(Edges {
                top: px(4.),
                right: px(6.),
                bottom: px(4.),
                left: px(6.),
            });
            s.set_editor_style(editor_style);
        });

        let generated = self
            .tones
            .iter()
            .find(|t| t.id == tone_id)
            .map(|t| t.format_body(&to))
            .unwrap_or_default();
        let body = edited.clone().unwrap_or(generated);

        let is_open = matches!(phase, Phase::Draft | Phase::Sending);
        let (badge_text, badge_ok) = match phase {
            Phase::Sent => ("Sent", true),
            Phase::Discarded => ("Discarded", false),
            Phase::Draft | Phase::Sending => ("Ready for review", true),
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.weight = FontWeight::MEDIUM;
        tnum_font.features = tabular_figures();

        // Top record summary on the tray
        let mut ref_row = div().flex().items_center().gap(px(8.)).min_w_0().child(
            div()
                .flex_shrink(1.0)
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .text_color(look.ink)
                .child(self.reference.clone()),
        );

        if let Some(status) = &self.status {
            ref_row = ref_row.child(
                div()
                    .flex_shrink(100.0)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .py(px(2.))
                    .px(px(8.))
                    .rounded(look.chip_radius)
                    .bg(look.warn_bg)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(15.))
                    .text_color(look.warn)
                    .child(status.clone()),
            );
        }

        ref_row = ref_row.child(
            div()
                .flex_none()
                .ml_auto()
                .whitespace_nowrap()
                .font(tnum_font)
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .text_color(look.ink)
                .child(self.amount.clone()),
        );

        let record = div()
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(ref_row)
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(self.account.clone()),
            );

        // Card OR Receipt
        let main_card: AnyElement = if is_open {
            // Meta row: to + recipient picker + attachment
            let mut to_wrap = div()
                .relative()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .child(div().text_size(px(13.)).text_color(look.muted).child("to"));

            if !to.email.is_empty() {
                let st_rh = state.clone();
                let st_rc = state.clone();
                let r_hov = hovered == Some(HoverTarget::Recipient);
                to_wrap = to_wrap.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "recipient")))
                        .role(Role::Button)
                        .aria_label(format!("Recipient {}", to.name))
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .min_w_0()
                        .h(px(26.))
                        .pl(px(8.))
                        .pr(px(6.))
                        .rounded(look.chip_radius)
                        .bg(if r_hov { look.chip_hover } else { look.chip })
                        .shadow(look.chip_shadow.clone())
                        .text_size(px(13.))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_rh.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Recipient)
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_rc.update(cx, |s, cx| {
                                s.menu = !s.menu;
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_color(look.ink)
                                .child(to.name.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_color(look.muted)
                                .child(format!("({})", to.email)),
                        )
                        .child(icon_chevron14(look.muted, menu_open)),
                );

                if menu_open {
                    let mut menu_box = div()
                        .absolute()
                        .top(px(32.))
                        .left(px(18.))
                        .min_w(px(250.))
                        .p(px(5.))
                        .rounded(look.menu_radius)
                        .bg(look.overlay)
                        .shadow(look.menu_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(2.));

                    for (idx, c) in self.contacts.iter().enumerate() {
                        let selected = c.email == to.email;
                        let is_hov = hovered == Some(HoverTarget::MenuOption(idx));
                        let st_oh = state.clone();
                        let st_oc = state.clone();
                        let contact_c = c.clone();

                        menu_box = menu_box.child(
                            div()
                                .id(ElementId::from((self.id.clone(), format!("contact-{idx}"))))
                                .role(Role::Button)
                                .aria_label(c.name.clone())
                                .test_support()
                                .w_full()
                                .py(px(7.))
                                .px(px(8.))
                                .rounded(look.chip_radius)
                                .when(is_hov, |d| d.bg(look.hover))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .text_size(px(13.))
                                .cursor(CursorStyle::PointingHand)
                                .on_hover(move |h, _, cx| {
                                    st_oh.update(cx, |s, cx| {
                                        s.hovered = if *h {
                                            Some(HoverTarget::MenuOption(idx))
                                        } else {
                                            None
                                        };
                                        cx.notify();
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    st_oc.update(cx, |s, cx| s.pick_contact(contact_c.clone(), cx));
                                })
                                .child(
                                    div()
                                        .w(px(26.))
                                        .h(px(26.))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(look.chip)
                                        .shadow(look.chip_shadow.clone())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.text)
                                        .child(contact_initials(&c.name)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(div().text_color(look.ink).child(c.name.clone()))
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(look.muted)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(c.email.clone()),
                                        ),
                                )
                                .when(selected, |d| d.child(icon_tick(look.ink))),
                        );
                    }
                    to_wrap = to_wrap.child(deferred(menu_box).with_priority(1));
                }
            } else {
                to_wrap = to_wrap.child(
                    div()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child("No recipient"),
                );
            }

            let file_el: Option<AnyElement> = if let Some(fname) = file.clone() {
                let st_fh = state.clone();
                let st_fc = state.clone();
                let f_hov = hovered == Some(HoverTarget::RemoveFile);
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .min_w_0()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(icon_clip(look.muted))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(fname.clone()),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "rm-file")))
                                .role(Role::Button)
                                .aria_label(format!("Remove {fname}"))
                                .test_support()
                                .flex_none()
                                .w(px(20.))
                                .h(px(20.))
                                .rounded(look.file_btn_radius)
                                .when(f_hov, |d| d.bg(look.hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .on_hover(move |h, _, cx| {
                                    st_fh.update(cx, |s, cx| {
                                        s.hovered = if *h {
                                            Some(HoverTarget::RemoveFile)
                                        } else {
                                            None
                                        };
                                        cx.notify();
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    st_fc.update(cx, |s, cx| {
                                        s.file = None;
                                        cx.notify();
                                    });
                                })
                                .child(icon_x(if f_hov { look.ink } else { look.muted }, px(13.))),
                        )
                        .into_any_element(),
                )
            } else if let Some(orig) = self.attachment.clone() {
                let st_ah = state.clone();
                let st_ac = state.clone();
                let a_hov = hovered == Some(HoverTarget::Reattach);
                let orig_c = orig.clone();
                Some(
                    div()
                        .id(ElementId::from((self.id.clone(), "reattach")))
                        .role(Role::Button)
                        .aria_label(format!("Attach {orig}"))
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .min_w_0()
                        .py(px(3.))
                        .px(px(6.))
                        .rounded(look.chip_radius)
                        .when(a_hov, |d| d.bg(look.hover))
                        .text_size(px(13.))
                        .whitespace_nowrap()
                        .text_color(if a_hov { look.ink } else { look.muted })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_ah.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Reattach)
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_ac.update(cx, |s, cx| {
                                s.file = Some(orig_c.clone());
                                cx.notify();
                            });
                        })
                        .child(icon_plus(if a_hov { look.ink } else { look.muted }))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(format!("Attach {orig}")),
                        )
                        .into_any_element(),
                )
            } else {
                None
            };

            let meta = div()
                .mx(px(14.))
                .pt(px(12.))
                .pb(px(11.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .min_w_0()
                .child(to_wrap)
                .when_some(file_el, |d, f| d.child(f));

            // Body (inline editable or paragraph with underlined link)
            let body_el: AnyElement = if editing {
                div()
                    .mx(px(-6.))
                    .my(px(-4.))
                    .rounded(look.body_radius)
                    .bg(look.hover)
                    .shadow(look.chip_shadow.clone())
                    .text_size(px(15.))
                    .line_height(px(24.))
                    .text_color(look.ink)
                    .child(Textarea::new(&editor_entity))
                    .into_any_element()
            } else {
                let st_bh = state.clone();
                let st_bc = state.clone();
                let body_hov = hovered == Some(HoverTarget::Body);
                let body_for_edit = body.clone();
                let full_text = format!("{body} {}", self.link.label);
                let link_start = body.len() + 1;
                let link_end = full_text.len();
                let styled = StyledText::new(full_text).with_highlights([(
                    link_start..link_end,
                    HighlightStyle {
                        underline: Some(UnderlineStyle {
                            thickness: px(1.5),
                            color: Some(look.link_underline),
                            wavy: false,
                        }),
                        ..Default::default()
                    },
                )]);
                div()
                    .id(ElementId::from((self.id.clone(), "body")))
                    .mx(px(-6.))
                    .my(px(-4.))
                    .py(px(4.))
                    .px(px(6.))
                    .rounded(look.body_radius)
                    .when(body_hov, |d| d.bg(look.hover))
                    .text_size(px(15.))
                    .line_height(px(24.))
                    .text_color(look.text)
                    .cursor(CursorStyle::IBeam)
                    .on_hover(move |h, _, cx| {
                        st_bh.update(cx, |s, cx| {
                            s.hovered = if *h { Some(HoverTarget::Body) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_bc.update(cx, |s, cx| {
                            s.start_editing(body_for_edit.clone(), window, cx);
                        });
                    })
                    .child(styled)
                    .into_any_element()
            };

            let body_wrap = div().pt(px(12.)).px(px(14.)).pb(px(4.)).child(body_el);

            // Actions row: tones + edit button + Discard / Send email
            let mut tones_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(2.))
                .min_w_0();

            for t in &self.tones {
                let active = tone_id == t.id && edited.is_none();
                let is_hov = hovered == Some(HoverTarget::Tone(t.id.clone()));
                let st_th = state.clone();
                let st_tc = state.clone();
                let tid_h = t.id.clone();
                let tid_c = t.id.clone();

                tones_row = tones_row.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("tone-{}", t.id))))
                        .role(Role::Button)
                        .aria_label(t.label.clone())
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.chip_radius)
                        .when(active, |d| {
                            d.bg(look.hover).shadow(look.tone_active_shadow.clone())
                        })
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .text_color(if active || is_hov {
                            look.ink
                        } else {
                            look.muted
                        })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_th.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Tone(tid_h.clone()))
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_tc.update(cx, |s, cx| {
                                s.tone = tid_c.clone();
                                s.edited = None;
                                s.editing = false;
                                cx.notify();
                            });
                        })
                        .child(t.label.clone()),
                );
            }

            // Pencil edit button
            {
                let st_eh = state.clone();
                let st_ec = state.clone();
                let is_hov = hovered == Some(HoverTarget::EditBtn);
                let body_edit = body.clone();
                tones_row = tones_row.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "edit-btn")))
                        .role(Role::Button)
                        .aria_label("Edit text")
                        .test_support()
                        .ml(px(4.))
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(look.chip_radius)
                        .when(editing, |d| {
                            d.bg(look.hover).shadow(look.tone_active_shadow.clone())
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_eh.update(cx, |s, cx| {
                                s.hovered = if *h { Some(HoverTarget::EditBtn) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_ec.update(cx, |s, cx| {
                                s.start_editing(body_edit.clone(), window, cx);
                            });
                        })
                        .child(icon_pencil(if editing || is_hov {
                            look.ink
                        } else {
                            look.muted
                        })),
                );
            }

            // Discard & Send buttons
            let st_dh = state.clone();
            let st_dc = state.clone();
            let d_hov = hovered == Some(HoverTarget::Discard);
            let on_discard = self.on_discard.clone();
            let is_sending = phase == Phase::Sending;

            let discard_btn = div()
                .id(ElementId::from((self.id.clone(), "discard")))
                .role(Role::Button)
                .aria_label("Discard")
                .test_support()
                .h(px(36.))
                .px(px(14.))
                .rounded(look.btn_radius)
                .bg(if d_hov { look.hover } else { look.card })
                .shadow(look.secondary_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .when(!is_sending, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_dh.update(cx, |s, cx| {
                                s.hovered = if *h { Some(HoverTarget::Discard) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_dc.update(cx, |s, cx| {
                                s.editing = false;
                                s.phase = Phase::Discarded;
                                cx.notify();
                            });
                            if let Some(cb) = &on_discard {
                                cb(window, cx);
                            }
                        })
                })
                .child("Discard");

            let st_sh = state.clone();
            let st_sc = state.clone();
            let s_hov = hovered == Some(HoverTarget::Send);
            let can_send = !is_sending && !to.email.is_empty();
            let on_send = self.on_send.clone();
            let imm = self.immediate_send;
            let sent_payload = SentEmail {
                to: to.clone(),
                body: format!("{body} {}: {}", self.link.label, self.link.href).into(),
                attachment: file.clone(),
            };
            let send_bg = linear_gradient(
                180.,
                linear_color_stop(
                    if s_hov {
                        look.btn_hover_top
                    } else {
                        look.btn_top
                    },
                    0.,
                ),
                linear_color_stop(
                    if s_hov {
                        look.btn_hover_bot
                    } else {
                        look.btn_bot
                    },
                    1.,
                ),
            );

            let send_btn = div()
                .id(ElementId::from((self.id.clone(), "send")))
                .role(Role::Button)
                .aria_label(if is_sending { "Sending" } else { "Send email" })
                .test_support()
                .h(px(36.))
                .px(px(14.))
                .rounded(look.btn_radius)
                .bg(send_bg)
                .shadow(look.primary_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.btn_fg)
                .when(can_send, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_sh.update(cx, |s, cx| {
                                s.hovered = if *h { Some(HoverTarget::Send) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if imm {
                                st_sc.update(cx, |s, cx| {
                                    s.editing = false;
                                    s.phase = Phase::Sent;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_send {
                                    cb(&sent_payload, window, cx);
                                }
                            } else {
                                let payload = sent_payload.clone();
                                let cb = on_send.clone();
                                let win_handle = window.window_handle();
                                st_sc.update(cx, |s, cx| {
                                    s.editing = false;
                                    s.phase = Phase::Sending;
                                    cx.notify();
                                    cx.spawn(async move |this, cx| {
                                        cx.background_executor()
                                            .timer(Duration::from_millis(SEND_DELAY_MS))
                                            .await;
                                        let _ = this.update(cx, |s, cx| {
                                            if s.phase == Phase::Sending {
                                                s.phase = Phase::Sent;
                                                cx.notify();
                                            }
                                        });
                                        if let Some(cb) = cb {
                                            let _ = win_handle.update(cx, |_, window, cx| {
                                                cb(&payload, window, cx);
                                            });
                                        }
                                    })
                                    .detach();
                                });
                            }
                        })
                })
                .child(if is_sending { "Sending" } else { "Send email" });

            let actions = div()
                .pt(px(10.))
                .pr(px(10.))
                .pb(px(10.))
                .pl(px(14.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(tones_row)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .ml_auto()
                        .child(discard_btn)
                        .child(send_btn),
                );

            div()
                .border_1()
                .border_color(look.card_line)
                .rounded(look.card_radius)
                .bg(look.card)
                .shadow(look.card_shadow)
                .when(is_sending, |d| d.opacity(0.7))
                .child(meta)
                .child(body_wrap)
                .child(actions)
                .into_any_element()
        } else {
            // Sent or Discarded receipt
            let is_sent = phase == Phase::Sent;
            let st_uh = state.clone();
            let st_uc = state.clone();
            let u_hov = hovered == Some(HoverTarget::Undo);

            let receipt_text: AnyElement = if is_sent {
                let suffix = file
                    .as_ref()
                    .map(|f| format!(" with {f}"))
                    .unwrap_or_default();
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .flex()
                    .items_center()
                    .child("Sent to ")
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(to.name.clone()),
                    )
                    .when(!suffix.is_empty(), |d| d.child(suffix))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child("Draft discarded")
                    .into_any_element()
            };

            div()
                .py(px(12.))
                .pr(px(10.))
                .pl(px(12.))
                .border_1()
                .border_color(look.card_line)
                .rounded(look.card_radius)
                .bg(look.card)
                .shadow(look.card_shadow)
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(14.))
                .text_color(look.text)
                .child(
                    div()
                        .w(px(26.))
                        .h(px(26.))
                        .flex_none()
                        .rounded_full()
                        .bg(if is_sent { look.ok_bg } else { look.chip })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if is_sent {
                            icon_tick_bold(look.ok)
                        } else {
                            icon_x(look.muted, px(14.))
                        }),
                )
                .child(receipt_text)
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "undo")))
                        .role(Role::Button)
                        .aria_label("Undo")
                        .test_support()
                        .py(px(4.))
                        .px(px(8.))
                        .rounded(look.chip_radius)
                        .when(u_hov, |d| d.bg(look.hover))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_uh.update(cx, |s, cx| {
                                s.hovered = if *h { Some(HoverTarget::Undo) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_uc.update(cx, |s, cx| {
                                s.phase = Phase::Draft;
                                cx.notify();
                            });
                        })
                        .child("Undo"),
                )
                .into_any_element()
        };

        // Footer on tray
        let foot = div()
            .pt(px(10.))
            .px(px(10.))
            .pb(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(17.))
                    .text_color(look.ink)
                    .child(self.agent),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .py(px(2.))
                    .px(px(8.))
                    .rounded(look.chip_radius)
                    .bg(if badge_ok { look.ok_bg } else { look.chip })
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(15.))
                    .text_color(if badge_ok { look.ok } else { look.muted })
                    .child(badge_text),
            )
            .when(is_open, |d| {
                d.child(
                    div()
                        .ml_auto()
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child("⌘ Enter to send"),
                )
            });

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(record)
            .child(main_card)
            .child(foot)
    }
}

fn p24(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 24.0),
        b.origin.y + b.size.height * (y / 24.0),
    )
}

fn svg_box(sz: Pixels, paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> AnyElement {
    div()
        .w(sz)
        .h(sz)
        .flex_none()
        .child(canvas(|_, _, _| (), move |b, _, window, _| paint(b, window)).size_full())
        .into_any_element()
}

fn icon_chevron14(color: Hsla, rotated: bool) -> AnyElement {
    svg_box(px(14.), move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 24.0));
        if rotated {
            pb.move_to(p24(b, 7.0, 14.0));
            pb.line_to(p24(b, 12.0, 9.0));
            pb.line_to(p24(b, 17.0, 14.0));
        } else {
            pb.move_to(p24(b, 7.0, 10.0));
            pb.line_to(p24(b, 12.0, 15.0));
            pb.line_to(p24(b, 17.0, 10.0));
        }
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_clip(color: Hsla) -> AnyElement {
    svg_box(px(15.), move |b, window| {
        let sw = b.size.width * (1.7 / 24.0);
        let r1 = b.size.width * (1.8 / 24.0);
        let r2 = b.size.width * (3.5 / 24.0);
        let r3 = b.size.width * (5.2 / 24.0);
        let mut pb = PathBuilder::stroke(sw);
        pb.move_to(p24(b, 15.5, 7.5));
        pb.line_to(p24(b, 9.1, 13.9));
        pb.arc_to(point(r1, r1), px(0.), false, false, p24(b, 11.6, 16.4));
        pb.line_to(p24(b, 18.3, 9.7));
        pb.arc_to(point(r2, r2), px(0.), false, false, p24(b, 13.3, 4.7));
        pb.line_to(p24(b, 6.4, 11.6));
        pb.arc_to(point(r3, r3), px(0.), false, false, p24(b, 13.8, 19.0));
        pb.line_to(p24(b, 19.8, 13.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_x(color: Hsla, sz: Pixels) -> AnyElement {
    svg_box(sz, move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 24.0));
        pb.move_to(p24(b, 7.0, 7.0));
        pb.line_to(p24(b, 17.0, 17.0));
        pb.move_to(p24(b, 17.0, 7.0));
        pb.line_to(p24(b, 7.0, 17.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_plus(color: Hsla) -> AnyElement {
    svg_box(px(15.), move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 24.0));
        pb.move_to(p24(b, 12.0, 6.0));
        pb.line_to(p24(b, 12.0, 18.0));
        pb.move_to(p24(b, 6.0, 12.0));
        pb.line_to(p24(b, 18.0, 12.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_pencil(color: Hsla) -> AnyElement {
    svg_box(px(15.), move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 24.0));
        pb.move_to(p24(b, 14.5, 5.5));
        pb.line_to(p24(b, 18.5, 9.5));
        pb.move_to(p24(b, 5.0, 19.0));
        pb.line_to(p24(b, 6.0, 15.0));
        pb.line_to(p24(b, 15.5, 5.5));
        pb.line_to(p24(b, 19.5, 9.5));
        pb.line_to(p24(b, 10.0, 19.0));
        pb.line_to(p24(b, 5.0, 19.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_tick(color: Hsla) -> AnyElement {
    svg_box(px(15.), move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 24.0));
        pb.move_to(p24(b, 6.0, 12.5));
        pb.line_to(p24(b, 10.0, 16.5));
        pb.line_to(p24(b, 18.0, 7.5));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}

fn icon_tick_bold(color: Hsla) -> AnyElement {
    svg_box(px(14.), move |b, window| {
        let mut pb = PathBuilder::stroke(b.size.width * (2.2 / 24.0));
        pb.move_to(p24(b, 6.0, 12.5));
        pb.line_to(p24(b, 10.0, 16.5));
        pb.line_to(p24(b, 18.0, 7.5));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
    })
}
