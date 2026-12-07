use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, TestAppContext, Window, div,
    point, px,
};

use super::{
    CellValue, ColumnIcon, ColumnType, ColumnWidth, DataColumn, DataRow, DataTable, TagTone,
    col_letter, compute_column_widths, format_table_number, parse_cell_input, strip_url_scheme,
};
use crate::init;

#[test]
fn number_formatting_and_parsing_match_reference() {
    assert_eq!(format_table_number(12_345_679.), "12,345,679");
    assert_eq!(format_table_number(-4_200.), "\u{2212}4,200");
    assert_eq!(format_table_number(42.5), "42.5");
    assert_eq!(format_table_number(-12.345), "\u{2212}12.35");
    assert_eq!(format_table_number(0.), "0");
    assert_eq!(format_table_number(-0.), "0");

    assert_eq!(
        parse_cell_input("  \u{2212}1,250.5 ", ColumnType::Number),
        CellValue::Number(-1250.5)
    );
    assert_eq!(parse_cell_input("  ", ColumnType::Number), CellValue::Empty);
    assert_eq!(
        parse_cell_input("hello", ColumnType::Text),
        CellValue::Text("hello".into())
    );
    assert_eq!(strip_url_scheme("https://figma.com"), "figma.com");
    assert_eq!(strip_url_scheme("http://example.org"), "example.org");
    assert_eq!(col_letter(0), 'A');
    assert_eq!(col_letter(3), 'D');
}

#[test]
fn column_width_distribution() {
    let cols = vec![
        DataColumn::new("a", "A").width(ColumnWidth::Percent(30.)),
        DataColumn::new("b", "B").width(ColumnWidth::Percent(26.)),
        DataColumn::new("c", "C"),
        DataColumn::new("d", "D").width(ColumnWidth::Percent(18.)),
    ];
    let widths = compute_column_widths(&cols, 700.);
    // 44 + 210 + 182 + auto + 126 = 700 => auto = 138
    assert_eq!(widths, vec![210., 182., 138., 126.]);
}

struct Harness {
    rows_log: Rc<RefCell<Vec<usize>>>,
    selection_log: Rc<RefCell<Vec<Vec<String>>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows_log = self.rows_log.clone();
        let sel_log = self.selection_log.clone();
        let cols = vec![
            DataColumn::new("tool", "Tool")
                .col_type(ColumnType::Title)
                .icon(ColumnIcon::Text)
                .width(ColumnWidth::Percent(30.)),
            DataColumn::new("category", "Category")
                .col_type(ColumnType::Tag)
                .icon(ColumnIcon::Tag)
                .width(ColumnWidth::Percent(26.)),
            DataColumn::new("website", "Website")
                .col_type(ColumnType::Link)
                .icon(ColumnIcon::Link),
            DataColumn::new("seats", "Seats")
                .col_type(ColumnType::Number)
                .width(ColumnWidth::Percent(18.)),
        ];
        let rows = vec![
            DataRow::new("figma")
                .set("tool", "Figma")
                .set("category", "Design")
                .set("website", "https://figma.com")
                .set("seats", 24_i64),
            DataRow::new("linear")
                .set("tool", "Linear")
                .set("category", "Issue tracking")
                .set("website", "https://linear.app")
                .set("seats", -4200_i64),
        ];
        div().child(
            DataTable::new("dt-test", "Design Stack", cols, rows)
                .w(px(720.))
                .tag_tones([
                    ("Design", TagTone::Violet),
                    ("Issue tracking", TagTone::Blue),
                ])
                .on_rows_change(move |updated, _, _| rows_log.borrow_mut().push(updated.len()))
                .on_selection_change(move |ids, _, _| {
                    sel_log
                        .borrow_mut()
                        .push(ids.iter().map(|s| s.to_string()).collect());
                }),
        )
    }
}

#[gpui_kit::test]
fn row_checkbox_and_add_row_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(init);
    let rows_log = Rc::new(RefCell::new(Vec::new()));
    let selection_log = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let rows_log = rows_log.clone();
        let selection_log = selection_log.clone();
        move |_, _| Harness {
            rows_log,
            selection_log,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // Tray pad 6 + head 46 + card border 1 + header row 44 = 97.
    // Body row 0 checkbox center: x = 6 + 1 + 22 = 29, y = 97 + 22 = 119.
    cx.simulate_click(point(px(29.), px(119.)), Modifiers::default());
    assert_eq!(
        selection_log.borrow().last().unwrap(),
        &vec!["figma".to_owned()]
    );

    // Uncheck row 0 so "Add row" returns to footer.
    cx.simulate_click(point(px(29.), px(119.)), Modifiers::default());
    assert!(selection_log.borrow().last().unwrap().is_empty());

    // Footer starts at 97 + 88 + 1 = 186; "Add row" button center: x = 56, y = 208.
    cx.simulate_click(point(px(56.), px(208.)), Modifiers::default());
    assert_eq!(rows_log.borrow().as_slice(), &[3]);

    // Click Undo button in header (top-right: tray right 720 - 6 - 10 = 704, redo 28 + gap 2 + undo 28 => undo center x ≈ 660, y ≈ 29).
    cx.simulate_click(point(px(660.), px(29.)), Modifiers::default());
    assert_eq!(rows_log.borrow().as_slice(), &[3, 2]);
}
