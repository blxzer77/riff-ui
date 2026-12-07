use std::collections::HashMap;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, Hsla, IntoElement, ParentElement as _,
    Render, Rgba, SharedString, Styled as _, Window, div, px,
};
use riff_ui::agent_cursors::{
    AgentCursor, AgentCursors, AgentCursorsPin, CursorAgent, CursorAgentIcon, CursorAvatar,
    CursorPoint, DocBlock, DocBlockKind, DocComment, DocFloat, DocSuggestion, DocTab, DocTableCell,
    TableCellTone, accept_suggestion, sample_diagram_image,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "width",
    "height",
    "agents",
    "blocks",
    "suggestions",
    "comments",
    "cursors",
    "following",
    "tabs",
    "tab",
    "can_accept_all",
    "can_comment_actions",
    "open_suggestion",
];

const AGENT_PROPS: &[&str] = &["id", "name", "color", "icon", "monogram", "tint", "cost"];
const BLOCK_PROPS: &[&str] = &[
    "id", "kind", "text", "width", "ratio", "float", "loading", "src", "alt", "rows", "addRow",
];
const ROW_PROPS: &[&str] = &["cells"];
const CELL_PROPS: &[&str] = &["id", "text", "tone"];
const SUGGESTION_PROPS: &[&str] = &["id", "agent", "block", "at", "remove", "insert", "note"];
const COMMENT_PROPS: &[&str] = &["id", "agent", "block", "at", "x", "y", "text", "open"];
const CURSOR_PROPS: &[&str] = &["block", "at", "in", "point", "doing", "typing", "press"];
const TAB_PROPS: &[&str] = &["id", "label"];

fn parse_hex_color(value: &str) -> Result<Hsla, String> {
    Rgba::try_from(value)
        .map(Into::into)
        .map_err(|_| format!("invalid hex color {value:?}"))
}

fn parse_icon(name: &str) -> Result<CursorAgentIcon, String> {
    match name {
        "spark" => Ok(CursorAgentIcon::Spark),
        "pen" => Ok(CursorAgentIcon::Pen),
        "code" => Ok(CursorAgentIcon::Code),
        "image" => Ok(CursorAgentIcon::Image),
        "table" => Ok(CursorAgentIcon::Table),
        "comment" => Ok(CursorAgentIcon::Comment),
        other => Err(format!("unknown agent icon {other:?}")),
    }
}

fn parse_agent(p: &Props) -> Result<CursorAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut agent = CursorAgent::new(id.to_owned(), name.to_owned());
    if let Some(col) = p.str("color") {
        agent = agent.color(parse_hex_color(col)?);
    }
    if let Some(tint) = p.str("tint") {
        agent = agent.tint(parse_hex_color(tint)?);
    }
    if let Some(icon) = p.str("icon") {
        agent = agent.icon(parse_icon(icon)?);
    } else if let Some(mono) = p.str("monogram") {
        agent = agent.avatar(CursorAvatar::Monogram(mono.to_owned().into()));
    }
    if let Some(cost) = p.f32("cost") {
        agent = agent.cost(f64::from(cost));
    }
    Ok(agent)
}

fn parse_cell(p: &Props) -> Result<DocTableCell, String> {
    if let Some(unknown) = p.keys().find(|k| !CELL_PROPS.contains(k)) {
        return Err(format!("unknown table cell prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("table cell.id must be a string")?;
    let text = p.str("text").ok_or("table cell.text must be a string")?;
    let mut cell = DocTableCell::new(id.to_owned(), text.to_owned());
    if let Some(tone) = p.str("tone") {
        let parsed = match tone {
            "gray" => TableCellTone::Gray,
            "blue" => TableCellTone::Blue,
            "green" => TableCellTone::Green,
            "amber" => TableCellTone::Amber,
            other => return Err(format!("unknown table cell tone {other:?}")),
        };
        cell = cell.tone(parsed);
    }
    Ok(cell)
}

fn parse_block(p: &Props) -> Result<DocBlock, String> {
    if let Some(unknown) = p.keys().find(|k| !BLOCK_PROPS.contains(k)) {
        return Err(format!("unknown block prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("block.id must be a string")?;
    let kind = match p.str("kind").unwrap_or("paragraph") {
        "title" => DocBlockKind::Title,
        "heading" => DocBlockKind::Heading,
        "paragraph" => DocBlockKind::Paragraph,
        "item" => DocBlockKind::Item,
        "code" => DocBlockKind::Code,
        "image" => DocBlockKind::Image,
        "table" => DocBlockKind::Table,
        other => return Err(format!("unknown block.kind {other:?}")),
    };
    let mut block = DocBlock::new(id.to_owned(), kind);
    if let Some(text) = p.str("text") {
        block = block.text(text.to_owned());
    }
    if let Some(w) = p.f32("width") {
        block = block.width(w);
    }
    if let Some(ratio) = p.f32("ratio") {
        block = block.ratio(ratio);
    }
    if let Some(fl) = p.str("float") {
        let dir = match fl {
            "left" => DocFloat::Left,
            "right" => DocFloat::Right,
            other => return Err(format!("unknown block.float {other:?}")),
        };
        block = block.float(dir);
    }
    if p.bool("loading") {
        block = block.loading(true);
    }
    if let Some(src) = p.str("src") {
        if src == "preset:diagram" {
            block = block.src(sample_diagram_image());
        } else {
            return Err(format!("unknown block.src preset {src:?}"));
        }
    }
    if let Some(alt) = p.str("alt") {
        block = block.alt(alt.to_owned());
    }
    if p.bool("addRow") {
        block = block.add_row(true);
    }
    if let Some(rows) = p.objects("rows") {
        let mut parsed_rows = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(unknown) = row.keys().find(|k| !ROW_PROPS.contains(k)) {
                return Err(format!("unknown table row prop {unknown:?}"));
            }
            let cells = row
                .objects("cells")
                .ok_or("table row.cells must be an array of cell objects")?;
            let parsed_cells = cells
                .iter()
                .map(parse_cell)
                .collect::<Result<Vec<_>, _>>()?;
            parsed_rows.push(parsed_cells);
        }
        block = block.rows(parsed_rows);
    }
    Ok(block)
}

fn parse_suggestion(p: &Props) -> Result<DocSuggestion, String> {
    if let Some(unknown) = p.keys().find(|k| !SUGGESTION_PROPS.contains(k)) {
        return Err(format!("unknown suggestion prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("suggestion.id must be a string")?;
    let agent = p.str("agent").ok_or("suggestion.agent must be a string")?;
    let block = p.str("block").ok_or("suggestion.block must be a string")?;
    let at = p
        .i64("at")
        .ok_or("suggestion.at must be an integer")?
        .max(0) as usize;
    let mut sug = DocSuggestion::new(id.to_owned(), agent.to_owned(), block.to_owned(), at);
    if let Some(rm) = p.i64("remove") {
        sug = sug.remove(rm.max(0) as usize);
    }
    if let Some(ins) = p.str("insert") {
        sug = sug.insert(ins.to_owned());
    }
    if let Some(note) = p.str("note") {
        sug = sug.note(note.to_owned());
    }
    Ok(sug)
}

fn parse_comment(p: &Props) -> Result<DocComment, String> {
    if let Some(unknown) = p.keys().find(|k| !COMMENT_PROPS.contains(k)) {
        return Err(format!("unknown comment prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("comment.id must be a string")?;
    let agent = p.str("agent").ok_or("comment.agent must be a string")?;
    let block = p.str("block").ok_or("comment.block must be a string")?;
    let text = p.str("text").ok_or("comment.text must be a string")?;
    let mut comment = DocComment::new(
        id.to_owned(),
        agent.to_owned(),
        block.to_owned(),
        text.to_owned(),
    )
    .open(p.bool("open"));
    if let Some(at) = p.i64("at") {
        comment = comment.at(at.max(0) as usize);
    }
    if let Some(x) = p.f32("x") {
        comment = comment.x(x);
    }
    if let Some(y) = p.f32("y") {
        comment = comment.y(y);
    }
    Ok(comment)
}

fn parse_cursor(p: &Props) -> Result<AgentCursor, String> {
    if let Some(unknown) = p.keys().find(|k| !CURSOR_PROPS.contains(k)) {
        return Err(format!("unknown cursor prop {unknown:?}"));
    }
    let block = p.str("block").ok_or("cursor.block must be a string")?;
    let mut cur = AgentCursor::new(block.to_owned())
        .typing(p.bool("typing"))
        .press(p.bool("press"));
    if let Some(at) = p.i64("at") {
        cur = cur.at(at.max(0) as usize);
    }
    if let Some(in_t) = p.str("in") {
        cur = cur.in_target(in_t.to_owned());
    }
    if let Some(pt) = p.str("point") {
        let parsed = match pt {
            "corner" => CursorPoint::Corner,
            "middle" => CursorPoint::Middle,
            other => return Err(format!("unknown cursor.point {other:?}")),
        };
        cur = cur.point(parsed);
    }
    if let Some(doing) = p.str("doing") {
        cur = cur.doing(doing.to_owned());
    }
    Ok(cur)
}

fn parse_tab(p: &Props) -> Result<DocTab, String> {
    if let Some(unknown) = p.keys().find(|k| !TAB_PROPS.contains(k)) {
        return Err(format!("unknown tab prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("tab.id must be a string")?;
    let label = p.str("label").ok_or("tab.label must be a string")?;
    Ok(DocTab::new(id.to_owned(), label.to_owned()))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-cursors prop {unknown:?}"));
    }

    let agents = props
        .objects("agents")
        .map(|arr| arr.iter().map(parse_agent).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let blocks = props
        .objects("blocks")
        .map(|arr| arr.iter().map(parse_block).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let suggestions = props
        .objects("suggestions")
        .map(|arr| {
            arr.iter()
                .map(parse_suggestion)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();

    let comments = props
        .objects("comments")
        .map(|arr| arr.iter().map(parse_comment).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut cursors: HashMap<SharedString, Option<AgentCursor>> = HashMap::new();
    if let Some(cur_map) = props.object("cursors") {
        let keys: Vec<String> = cur_map.keys().map(ToOwned::to_owned).collect();
        for k in keys {
            if let Some(cp) = cur_map.object(&k) {
                cursors.insert(k.into(), Some(parse_cursor(&cp)?));
            } else {
                cursors.insert(k.into(), None);
            }
        }
    }

    let tabs = props
        .objects("tabs")
        .map(|arr| arr.iter().map(parse_tab).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut acu_pin = AgentCursorsPin {
        freeze: pin.freeze,
        ..Default::default()
    };
    if let Some(open_sug) = props.str("open_suggestion") {
        acu_pin.open_suggestion = Some(open_sug.to_owned().into());
    }

    let mut el = AgentCursors::new(format!("story-acu-{id}"), agents, blocks)
        .suggestions(suggestions)
        .comments(comments)
        .cursors(cursors)
        .tabs(tabs)
        .on_accept(|_, _, _| {})
        .on_reject(|_, _, _| {})
        .on_following_change(|_, _, _| {})
        .pin(acu_pin);

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if let Some(h) = props.f32("height") {
        el = el.height(px(h));
    }
    if let Some(following) = props.str("following") {
        el = el.following(Some(following.to_owned()));
    }
    if let Some(tab) = props.str("tab") {
        el = el.tab(tab.to_owned());
    }
    if props.bool("can_accept_all") {
        el = el.on_accept_all(|_, _| {});
    }
    if props.bool("can_comment_actions") {
        el = el
            .on_resolve_comment(|_, _, _| {})
            .on_reply(|_, _, _, _| {});
    }

    Ok(el.into_any_element())
}

struct CursorsDemoView {
    active_tab: SharedString,
    following: Option<SharedString>,
    blocks: Vec<DocBlock>,
    suggestions: Vec<DocSuggestion>,
    comments: Vec<DocComment>,
    next_row: usize,
    log: String,
}

impl Render for CursorsDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_acc = cx.entity().clone();
        let this_rej = cx.entity().clone();
        let this_all = cx.entity().clone();
        let this_fol = cx.entity().clone();
        let this_tab = cx.entity().clone();
        let this_res = cx.entity().clone();
        let this_rep = cx.entity().clone();
        let this_row = cx.entity().clone();

        let agents = vec![
            CursorAgent::new("writer", "Copywriter")
                .color(Rgba::try_from("#4fb0fe").unwrap().into())
                .icon(CursorAgentIcon::Pen)
                .cost(0.04),
            CursorAgent::new("analyst", "Analyst")
                .color(Rgba::try_from("#a651f0").unwrap().into())
                .icon(CursorAgentIcon::Spark)
                .cost(0.02),
            CursorAgent::new("reviewer", "Reviewer")
                .color(Rgba::try_from("#13b3a0").unwrap().into())
                .icon(CursorAgentIcon::Comment)
                .cost(0.01),
        ];

        let tabs = vec![
            DocTab::new("brief", "Launch brief"),
            DocTab::new("metrics", "Rollout"),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentCursors::new("agent-cursors-demo", agents, self.blocks.clone())
                    .title("Q4 Launch Brief")
                    .tabs(tabs)
                    .tab(self.active_tab.clone())
                    .following(self.following.clone())
                    .suggestions(self.suggestions.clone())
                    .comments(self.comments.clone())
                    .cursor(
                        "writer",
                        AgentCursor::new("p1")
                            .at(32)
                            .select(0, 14)
                            .doing("Tightening intro…")
                            .typing(true),
                    )
                    .cursor(
                        "analyst",
                        AgentCursor::new("img1")
                            .point(CursorPoint::Corner)
                            .doing("Resizing diagram…"),
                    )
                    .w(px(680.))
                    .on_following_change(move |id, _, cx| {
                        let owned: Option<SharedString> = id.map(|s| s.to_owned().into());
                        this_fol.update(cx, |v, cx| {
                            v.following = owned.clone();
                            v.log = match owned {
                                Some(ref a) => format!("Following {a}"),
                                None => "Following everyone".into(),
                            };
                            cx.notify();
                        });
                    })
                    .on_tab_change(move |tab, _, cx| {
                        let owned: SharedString = tab.to_owned().into();
                        this_tab.update(cx, |v, cx| {
                            v.active_tab = owned.clone();
                            v.log = format!("Switched to tab {owned}");
                            cx.notify();
                        });
                    })
                    .on_accept(move |sug, _, cx| {
                        let sid = sug.id.to_string();
                        this_acc.update(cx, |v, cx| {
                            let (nb, ns) = accept_suggestion(&v.blocks, &v.suggestions, &sid);
                            v.blocks = nb;
                            v.suggestions = ns;
                            v.log = format!("Accepted suggestion {sid}");
                            cx.notify();
                        });
                    })
                    .on_reject(move |sug, _, cx| {
                        let sid = sug.id.to_string();
                        this_rej.update(cx, |v, cx| {
                            v.suggestions.retain(|s| s.id.as_ref() != sid.as_str());
                            v.log = format!("Rejected suggestion {sid}");
                            cx.notify();
                        });
                    })
                    .on_accept_all(move |_, cx| {
                        this_all.update(cx, |v, cx| {
                            while let Some(first) = v.suggestions.first().cloned() {
                                let (nb, ns) =
                                    accept_suggestion(&v.blocks, &v.suggestions, first.id.as_ref());
                                v.blocks = nb;
                                v.suggestions = ns;
                            }
                            v.log = "Accepted all suggestions".into();
                            cx.notify();
                        });
                    })
                    .on_resolve_comment(move |comment, _, cx| {
                        let cid = comment.id.to_string();
                        this_res.update(cx, |v, cx| {
                            v.comments.retain(|c| c.id.as_ref() != cid.as_str());
                            v.log = format!("Resolved comment {cid}");
                            cx.notify();
                        });
                    })
                    .on_reply(move |comment, text, _, cx| {
                        let cid = comment.id.to_string();
                        let reply = text.to_owned();
                        this_rep.update(cx, |v, cx| {
                            v.log = format!("Replied to {cid}: {reply}");
                            cx.notify();
                        });
                    })
                    .on_add_row(move |table_id, _, cx| {
                        let tid = table_id.to_owned();
                        this_row.update(cx, |v, cx| {
                            v.next_row += 1;
                            let n = v.next_row;
                            if let Some(tbl) =
                                v.blocks.iter_mut().find(|b| b.id.as_ref() == tid.as_str())
                            {
                                tbl.rows.push(vec![
                                    DocTableCell::new(format!("r{n}c1"), format!("Task #{n}")),
                                    DocTableCell::new(format!("r{n}c2"), "Platform"),
                                    DocTableCell::new(format!("r{n}c3"), "Queued")
                                        .tone(TableCellTone::Gray),
                                ]);
                            }
                            v.log = format!("Added row #{n}");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| CursorsDemoView {
        active_tab: "brief".into(),
        following: None,
        blocks: vec![
            DocBlock::title("t1", "Q4 Self-Serve Onboarding Launch"),
            DocBlock::paragraph(
                "p1",
                "New workspaces now finish setup fast without leaving the editor, cutting first-value time across every tier.",
            ),
            DocBlock::image("img1")
                .src(sample_diagram_image())
                .width(0.55)
                .ratio(1.6)
                .float(DocFloat::Right)
                .alt("Pipeline topology — v2"),
            DocBlock::paragraph(
                "p2",
                "Each stage validates workspace readiness, provisions starter templates, and streams live status back to the team.",
            ),
            DocBlock::table(
                "tbl1",
                vec![
                    vec![
                        DocTableCell::new("th1", "Milestone"),
                        DocTableCell::new("th2", "Owner"),
                        DocTableCell::new("th3", "Status"),
                    ],
                    vec![
                        DocTableCell::new("r1c1", "Guided checklist"),
                        DocTableCell::new("r1c2", "Growth"),
                        DocTableCell::new("r1c3", "Verified").tone(TableCellTone::Green),
                    ],
                    vec![
                        DocTableCell::new("r2c1", "Template prefills"),
                        DocTableCell::new("r2c2", "Platform"),
                        DocTableCell::new("r2c3", "In progress").tone(TableCellTone::Blue),
                    ],
                ],
            )
            .add_row(true),
        ],
        suggestions: vec![
            DocSuggestion::new("s1", "writer", "p1", 32)
                .remove(4)
                .insert("in under two minutes")
                .note("Lead with the measured beta benchmark."),
            DocSuggestion::new("s2", "analyst", "p2", 31)
                .insert(" and quota limits")
                .note("Mention billing guardrails."),
        ],
        comments: vec![
            DocComment::new(
                "c1",
                "reviewer",
                "p1",
                "Should enterprise accounts keep manual approval?",
            )
            .pos(0.95, 0.3)
            .open(false),
        ],
        next_row: 2,
        log: "Click an agent face to follow, click highlighted suggestions to Accept/Reject, or expand the comment pin."
            .into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
