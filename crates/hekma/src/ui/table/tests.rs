use super::*;
use crate::ui::marks::Glyphs;
use crate::ui::testing::{self, plain};

// --- Shrink tables -------------------------------------------------------

#[test]
fn structure_is_dim_and_headers_are_no_longer_cyan_or_bold() {
    let colour = testing::look(true, Glyphs::Unicode);
    for text in [
        colour.paint(Role::Quiet, "Name"),
        TableCell::muted("—").styled_text(colour),
    ] {
        assert!(
            !text.contains("38;5;81") && !text.contains("[1m"),
            "{text:?}"
        );
    }
    let table = render_table_on(plain(), "Fleet", &[TableColumn::new("Name", 4, 8)], &[], 40);
    assert_eq!(table[0], "▸ Fleet (0 rows)");
    assert_eq!(table[1], "Name");
    let ascii = render_table_on(
        testing::look(false, Glyphs::Ascii),
        "Fleet",
        &[TableColumn::new("Name", 4, 8)],
        &[],
        40,
    );
    assert_eq!(ascii[0], "> Fleet (0 rows)");
    assert_eq!(ascii[2], "----");
}

#[test]
fn test_render_table_respects_display_width() {
    let columns = [
        TableColumn::new("Name", 16, 30),
        TableColumn::new("Repo", 18, 64),
        TableColumn::new("Status", 12, 14),
    ];
    let rows = vec![vec![
        TableCell::skill("bmad-check-implementation-readiness"),
        TableCell::muted(
            "/Users/alice/dev/project/.agents/skills/bmad-check-implementation-readiness",
        ),
        TableCell::status("running"),
    ]];

    for line in render_table("Skills", &columns, &rows, 60) {
        assert!(measure_text_width(&line) <= 60, "{line}");
    }
}

#[test]
fn test_render_table_handles_missing_cells() {
    let columns = [
        TableColumn::new("Name", 8, 20),
        TableColumn::new("Count", 8, 9),
        TableColumn::new("Detail", 8, 24),
    ];
    let rows = vec![
        vec![
            TableCell::skill("demo"),
            TableCell::muted("42"),
            TableCell::plain("running"),
        ],
        vec![TableCell::plain("local")],
    ];

    let rendered = render_table("Instances", &columns, &rows, 80);

    assert!(rendered[0].contains("Instances"));
    assert!(rendered[0].contains("2 rows"));
    assert!(rendered.iter().any(|line| line.contains("42")));
    assert!(rendered.iter().any(|line| line.contains("local")));
}

#[test]
fn test_table_width_helpers_handle_empty_and_constrained_tables() {
    assert!(table_widths(plain(), &[], &[], 80).is_empty());
    let columns = [
        TableColumn::new("A", 10, 30),
        TableColumn::new("B", 10, 30),
        TableColumn::new("C", 10, 30),
    ];
    assert_eq!(widest_shrinkable_column(&columns, &[4, 4, 4]), None);
    let rows = vec![vec![
        TableCell::plain("a very long first value"),
        TableCell::plain("a very long second value"),
        TableCell::plain("a very long third value"),
    ]];
    let widths = table_widths(plain(), &columns, &rows, 24);

    assert_eq!(widths.len(), columns.len());
    assert!(widths.iter().sum::<usize>() <= 20);
}

#[test]
fn a_whole_column_keeps_its_widest_cell_while_the_others_give_way() {
    let id = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";
    let columns = [
        TableColumn::new("ID", 6, 30).keep_whole(),
        TableColumn::new("MODEL", 5, 28),
        TableColumn::new("NOTE", 5, 28),
    ];
    let rows = vec![vec![
        TableCell::plain(id),
        TableCell::plain("a-model-name-of-some-length"),
        TableCell::plain("a note of some length too"),
    ]];
    let wide = render_table_on(plain(), "T", &columns, &rows, 120);
    assert!(
        wide[3].contains(id) && !wide[3].contains('…'),
        "{}",
        wide[3]
    );
    for width in [60, 48, 40] {
        let lines = render_table_on(plain(), "T", &columns, &rows, width);
        assert!(lines[3].contains(id), "{width}: {}", lines[3]);
        assert!(lines[3].contains('…'), "{width}: {}", lines[3]);
    }
    let short = [vec![
        TableCell::plain("run_X"),
        TableCell::plain("m"),
        TableCell::plain("n"),
    ]];
    assert_eq!(table_widths(plain(), &columns, &short, 120)[0], 6);
}

#[test]
fn test_table_column_cap_never_falls_below_its_header() {
    let header = "Support (current OS)";
    let header_width = measure_text_width(header);
    assert_eq!(TableColumn::new(header, 14, 16).max_width, header_width);
    assert_eq!(TableColumn::new(header, 14, 24).max_width, 24);

    let columns = [
        TableColumn::new("Capability", 12, 24),
        TableColumn::new(header, 14, 16),
    ];
    let rows = vec![vec![
        TableCell::skill("pause"),
        TableCell::status("guaranteed"),
    ]];
    for display_width in [MIN_TABLE_WIDTH, 80, 120, MAX_TABLE_WIDTH] {
        let widths = table_widths(plain(), &columns, &rows, display_width);
        assert!(widths[1] >= header_width, "{display_width}: {widths:?}");
        let rendered = render_table_on(plain(), "Capabilities", &columns, &rows, display_width);
        assert!(rendered[1].contains(header), "{}", rendered[1]);
        assert!(!rendered[1].contains('…'), "{}", rendered[1]);
    }
}

#[test]
fn test_flexible_column_grows_with_the_terminal_up_to_its_longest_cell() {
    let value = "cumulative in 153990 / out 14410; this run: in 153990 / out 14410 / cached 512";
    let rows = vec![
        vec![TableCell::plain("State"), TableCell::status("paused")],
        vec![TableCell::plain("Usage (tokens)"), TableCell::plain(value)],
    ];
    let usage_row = |lines: &[String]| {
        lines
            .iter()
            .find(|line| line.starts_with("Usage (tokens)"))
            .cloned()
            .expect("the Usage row renders")
    };
    let flexible = [
        TableColumn::new("Field", 14, 20),
        TableColumn::flexible("Value", 14),
    ];
    assert_eq!(
        table_widths(plain(), &flexible, &rows, 120)[1],
        measure_text_width(value)
    );
    let wide = render_table_on(plain(), "Runtime status", &flexible, &rows, 120);
    assert!(usage_row(&wide).contains(value), "{wide:#?}");

    let narrow = render_table_on(plain(), "Runtime status", &flexible, &rows, 80);
    let narrow_usage = usage_row(&narrow);
    assert!(narrow_usage.ends_with('…'), "{narrow_usage}");
    assert!(!narrow_usage.contains(value), "{narrow_usage}");
    for line in &narrow {
        assert!(measure_text_width(line) <= 80, "{line}");
    }

    let capped = [
        TableColumn::new("Field", 14, 20),
        TableColumn::new("Value", 14, 48),
    ];
    assert_eq!(table_widths(plain(), &capped, &rows, 120)[1], 48);
    let capped_usage = usage_row(&render_table_on(
        plain(),
        "Runtime status",
        &capped,
        &rows,
        120,
    ));
    assert!(capped_usage.ends_with('…'), "{capped_usage}");
}

#[test]
fn test_flexible_column_still_lays_out_on_a_narrow_terminal() {
    let header = "Support (current OS)";
    let columns = [
        TableColumn::new(header, 14, 16),
        TableColumn::flexible("Value", 14),
    ];
    let rows = vec![vec![
        TableCell::status("guaranteed"),
        TableCell::plain("cumulative in 153990 / out 14410; this run: in 153990 / out 14410"),
    ]];
    for display_width in [MIN_TABLE_WIDTH, 24] {
        let rendered = render_table_on(plain(), "Narrow", &columns, &rows, display_width);
        assert_eq!(rendered.len(), 4, "{rendered:#?}");
        for line in &rendered {
            assert!(
                measure_text_width(line) <= display_width,
                "{display_width}: {line}"
            );
        }
    }
    let floor = render_table_on(plain(), "Narrow", &columns, &rows, MIN_TABLE_WIDTH);
    assert!(floor[1].contains(header), "{}", floor[1]);
}

#[test]
fn test_capped_columns_grow_before_a_flexible_one() {
    let value = "You are a careful payments triage assistant; route refunds to billing \
                 and disputes to the disputes queue";
    assert_eq!(measure_text_width(value), 104);
    let columns = [
        TableColumn::new("Key", 12, 40),
        TableColumn::flexible("Value", 12),
        TableColumn::new("Validated", 9, 12),
        TableColumn::new("Source", 12, 20),
    ];
    let rows = vec![vec![
        TableCell::plain("agent.system_prompt"),
        TableCell::plain(value),
        TableCell::plain("unvalidated"),
        TableCell::plain("instance"),
    ]];
    assert_eq!(
        table_widths(plain(), &columns, &rows, 80)[2],
        measure_text_width("unvalidated")
    );
    for display_width in [80, 120] {
        let widths = table_widths(plain(), &columns, &rows, display_width);
        assert_eq!(
            widths.iter().sum::<usize>() + TABLE_GAP.len() * 3,
            display_width,
            "{widths:?}"
        );
        let rendered = render_table_on(plain(), "Effective config", &columns, &rows, display_width);
        for line in &rendered {
            assert!(
                measure_text_width(line) <= display_width,
                "{display_width}: {line}"
            );
        }
        let row = &rendered[3];
        assert!(
            row.contains("…  unvalidated  instance"),
            "{display_width}: {row}"
        );
        assert!(!row.contains(value), "{display_width}: {row}");
    }
}

#[test]
fn test_row_count_uses_singular_and_plural() {
    assert_eq!(row_count(1), "(1 row)");
    assert_eq!(row_count(2), "(2 rows)");
}

#[test]
fn an_empty_cell_is_the_glyph_sets_dash() {
    assert_eq!(TableCell::plain("—").styled_text(plain()), "—");
    assert_eq!(
        TableCell::plain("—").styled_text(testing::look(false, Glyphs::Ascii)),
        "-"
    );
    // Only a cell that is exactly the dash: a dash inside text stays.
    assert_eq!(TableCell::plain("a — b").styled_text(plain()), "a — b");
}

// --- Priority tables -----------------------------------------------------

fn fleet_columns() -> Vec<TableColumn> {
    vec![
        TableColumn::new("NAME", 4, 32).priority(0),
        TableColumn::new("KIND", 4, 24).priority(5).clip(),
        TableColumn::new("STATE", 5, 16).priority(0),
        TableColumn::new("SUPERVISION", 11, 11).priority(6),
        TableColumn::new("RESTARTS", 8, 8).priority(4).right(),
        TableColumn::new("BUDGET (tok, est. $)", 17, 40).priority(2),
        TableColumn::new("USAGE (tok, est. $)", 19, 40).priority(3),
        TableColumn::new("AGENT HOME", 10, 64).wide_only().clip(),
    ]
}

fn fleet_rows() -> Vec<Vec<TableCell>> {
    vec![
        vec![
            TableCell::skill("echo1"),
            TableCell::plain("echo-loop"),
            TableCell::status("running"),
            TableCell::plain("session"),
            TableCell::plain("0"),
            TableCell::plain("░░░░░░░░░░│    0%  1000 left +3"),
            TableCell::plain("in 0 / out 0 · $0.00"),
            TableCell::muted("/state/agents/echo1"),
        ],
        vec![
            TableCell::skill("demo"),
            TableCell::plain("mock"),
            TableCell::status("registered"),
            TableCell::muted("—"),
            TableCell::plain("12"),
            TableCell::muted("—"),
            TableCell::plain("in 0 / out 0"),
            TableCell::muted("/state/agents/demo"),
        ],
    ]
}

fn fleet<'a>(columns: &'a [TableColumn], rows: &'a [Vec<TableCell>], wide: bool) -> Table<'a> {
    Table {
        title: "Fleet",
        counts: "2 agents · 1 running · 1 registered".to_string(),
        columns,
        rows,
        wide,
    }
}

#[test]
fn a_priority_table_drops_whole_columns_lowest_priority_first() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let table = fleet(&columns, &rows, false);
    let wide = table.render(plain(), 132);
    assert!(wide.hidden.is_empty(), "{:?}", wide.hidden);
    assert_eq!(
        wide.lines[0],
        "▸ Fleet  2 agents · 1 running · 1 registered"
    );
    assert_eq!(wide.lines[1], "");
    assert!(
        wide.lines[2].starts_with("NAME   KIND"),
        "{}",
        wide.lines[2]
    );
    // AGENT HOME is --wide only, and never named as hidden.
    assert!(!wide.lines[2].contains("AGENT HOME"));

    let narrow = table.render(plain(), 80);
    assert_eq!(narrow.hidden, ["kind", "supervision", "restarts"]);
    assert_eq!(
        narrow.lines[2],
        "NAME   STATE         BUDGET (tok, est. $)             USAGE (tok, est. $)"
    );
    for line in &narrow.lines {
        assert!(measure_text_width(line) <= 80, "{line}");
        assert!(!line.contains('…'), "{line}");
    }
}

#[test]
fn ids_headers_numbers_and_meters_are_never_cut_above_the_floor() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let table = fleet(&columns, &rows, false);
    assert!(table.render(plain(), 59).cards);
    for width in [60, 80, 100, 120, 132] {
        let rendered = table.render(plain(), width);
        assert!(!rendered.cards, "{width}");
        let text = rendered.lines.join("\n");
        // The essentials are always there, whole.
        for whole in ["echo1", "● running", "○ registered", "NAME", "STATE"] {
            assert!(text.contains(whole), "{width}: {whole} in\n{text}");
        }
        // A column is shown whole or not at all.
        for (header, cell) in [
            ("BUDGET (tok, est. $)", "░░░░░░░░░░│    0%  1000 left +3"),
            ("USAGE (tok, est. $)", "in 0 / out 0 · $0.00"),
            ("RESTARTS", "12"),
        ] {
            let shown = rendered.lines[2].contains(header);
            assert_eq!(shown, text.contains(cell), "{width}: {header}\n{text}");
            assert_eq!(
                shown,
                !rendered
                    .hidden
                    .contains(&TableColumn::new(header, 1, 1).short_name()),
                "{width}: {header}"
            );
        }
        // Nothing runs past the width, the title included (its counts wrap
        // under it when they do not fit beside it).
        for line in &rendered.lines {
            assert!(measure_text_width(line) <= width, "{width}: {line}");
            assert!(!line.contains('…'), "{width}: {line}");
        }
    }
}

#[test]
fn counts_too_wide_for_the_title_line_wrap_under_it() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let table = Table {
        title: "Fleet",
        counts: "5 agents · 1 failed · 3 running · 1 registered".to_string(),
        columns: &columns,
        rows: &rows,
        wide: false,
    };
    let lines = table.render(plain(), 40).lines;
    assert_eq!(lines[0], "▸ Fleet");
    assert_eq!(lines[1], "  5 agents · 1 failed · 3 running · 1");
    assert_eq!(lines[2], "  registered");
    assert!(lines.iter().all(|line| measure_text_width(line) <= 40));
    let wide = table.render(plain(), 80).lines;
    assert_eq!(
        wide[0],
        "▸ Fleet  5 agents · 1 failed · 3 running · 1 registered"
    );
}

#[test]
fn numbers_are_right_aligned_and_headers_dim() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let table = fleet(&columns, &rows, false);
    let lines = table.render(plain(), 132).lines;
    // Display columns, not bytes: `●` and `○` are three bytes each.
    let chars = |line: &str| line.chars().collect::<Vec<_>>();
    let header = chars(&lines[2]);
    let end = header
        .windows(8)
        .position(|window| window.iter().collect::<String>() == "RESTARTS")
        .unwrap()
        + 8;
    assert_eq!(chars(&lines[3])[end - 1], '0');
    assert_eq!(chars(&lines[4])[end - 2..end], ['1', '2']);
    let colour = table
        .render(testing::look(true, Glyphs::Unicode), 132)
        .lines;
    assert!(
        colour[2].starts_with("\u{1b}[2mNAME\u{1b}[0m"),
        "{:?}",
        colour[2]
    );
}

#[test]
fn wide_shows_every_column_whole_whatever_the_width() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let rendered = fleet(&columns, &rows, true).render(plain(), 40);
    assert!(rendered.hidden.is_empty());
    assert!(!rendered.cards);
    assert!(rendered.lines[2].contains("AGENT HOME"));
    assert!(rendered.lines[3].contains("/state/agents/echo1"));
}

#[test]
fn below_the_floor_each_row_is_a_card() {
    let columns = [
        TableColumn::new("RUN", 4, 32).priority(0),
        TableColumn::new("STATUS", 6, 32).priority(0),
        TableColumn::new("LABELS", 6, 24).priority(6).clip(),
    ];
    let rows = vec![vec![
        TableCell::plain("run_01M9NGAVMFV37N0ZVR710NP5MW"),
        TableCell::status("held (3 calls, oldest 12s)"),
        TableCell::plain("team=payments,env=prod,owner=someone-long"),
    ]];
    let table = Table {
        title: "Runs",
        counts: "1 listed".to_string(),
        columns: &columns,
        rows: &rows,
        wide: false,
    };
    let rendered = table.render(plain(), 40);
    assert!(rendered.cards);
    assert_eq!(
        rendered.lines,
        [
            "▸ Runs  1 listed",
            "",
            "run_01M9NGAVMFV37N0ZVR710NP5MW",
            "  STATUS  ‖ held (3 calls, oldest 12s)",
            "  LABELS",
            "    team=payments,env=prod,owner=someon…",
        ]
    );
    for line in &rendered.lines {
        assert!(measure_text_width(line) <= 40, "{line}");
    }
}

#[test]
fn the_hidden_note_names_dropped_columns_in_column_order() {
    let hidden = vec!["kind".to_string(), "restarts".to_string()];
    assert_eq!(
        hidden_note(&hidden, plain()).unwrap(),
        "hidden at this width: kind, restarts · --wide shows all"
    );
    assert_eq!(hidden_note(&[], plain()), None);
    assert_eq!(
        TableColumn::new("BUDGET (tok, est. $)", 1, 1).short_name(),
        "budget"
    );
}

#[test]
fn priority_table_snapshots() {
    let (columns, rows) = (fleet_columns(), fleet_rows());
    let table = fleet(&columns, &rows, false);
    testing::snapshot_settings().bind(|| {
        insta::assert_snapshot!(
            "fleet_120",
            testing::render(&table, 120, false, Glyphs::Unicode)
        );
        insta::assert_snapshot!(
            "fleet_80",
            testing::render(&table, 80, false, Glyphs::Unicode)
        );
        insta::assert_snapshot!(
            "fleet_40_cards",
            testing::render(&table, 40, false, Glyphs::Unicode)
        );
        insta::assert_snapshot!(
            "fleet_80_ascii",
            testing::render(&table, 80, false, Glyphs::Ascii)
        );
        insta::assert_snapshot!(
            "fleet_80_colour",
            testing::render(&table, 80, true, Glyphs::Unicode)
        );
    });
}
