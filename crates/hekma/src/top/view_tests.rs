//! Every state at the four sizes the design draws (120x32, 80x24, 60x20,
//! 40x12), as text frames. Insta keeps them under `snapshots/`.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

use hekma_engine::{BreachAction, ControlDepth, Micros};

use super::*;
use crate::top::data::{Detail, Feed, Request, SourceState, Tab};
use crate::top::fixtures;
use crate::top::input::Action;
use crate::top::model::Msg;

const SIZES: [(u16, u16); 4] = [(120, 32), (80, 24), (60, 20), (40, 12)];

/// Draw `model` at `width` x `height` through a real ratatui terminal.
fn frame(model: &Model, theme: &Theme, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            draw(frame, model, theme);
        })
        .unwrap();
    text_of(terminal.backend().buffer())
}

/// Snapshot `model` at every size, telling it each size's page first as
/// the run loop does.
fn every_size(name: &str, model: &Model) {
    for (width, height) in SIZES {
        let mut model = model.clone();
        let theme = Theme::monochrome();
        let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
        let geometry = draw_on(&mut buf, Rect::new(0, 0, width, height), &model, &theme);
        if geometry.board_rows > 0 {
            let _ = model.update(Msg::Page(geometry.board_rows));
        }
        insta::assert_snapshot!(
            format!("{name}_{width}x{height}"),
            frame(&model, &theme, width, height)
        );
    }
}

fn feed(model: &mut Model, feed: Feed) {
    let _ = model.update(Msg::Feed(feed));
}

fn act(model: &mut Model, action: Action) -> Vec<Request> {
    model.update(Msg::Action(action))
}

/// A live model with the design's board and events.
fn live_board() -> Model {
    let mut model = Model::new(false, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    for line in fixtures::events().into_iter().rev() {
        feed(&mut model, Feed::Event(line));
    }
    model
}

#[test]
fn board() {
    every_size("board", &live_board());
}

#[test]
fn board_scrolled_with_many_runs() {
    let mut model = live_board();
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::many(40))));
    for _ in 0..6 {
        act(&mut model, Action::Down);
    }
    every_size("many", &model);
}

#[test]
fn board_in_ascii() {
    let model = live_board();
    let theme = Theme {
        glyphs: Glyphs::Ascii,
        ..Theme::monochrome()
    };
    insta::assert_snapshot!("ascii_80x24", frame(&model, &theme, 80, 24));
}

#[test]
fn empty() {
    let mut model = Model::new(false, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(
        &mut model,
        Feed::Snapshot(Box::new(fixtures::empty_snapshot())),
    );
    every_size("empty", &model);
}

#[test]
fn starting_and_loading() {
    every_size("starting", &Model::new(false, false, None));
}

#[test]
fn no_host() {
    let mut model = Model::new(false, false, None);
    feed(
        &mut model,
        Feed::Source(SourceState::ReadOnly { problem: None }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    every_size("no_host", &model);
}

#[test]
fn state_needs_a_migration() {
    let mut model = Model::new(false, false, None);
    feed(
        &mut model,
        Feed::Source(SourceState::ReadOnly {
            problem: Some(
                "the state database is at schema v41 and this build reads v42; a Service Host \
                 migrates it (hekma serve, or any agent command), and top never starts one"
                    .into(),
            ),
        }),
    );
    every_size("migration", &model);
}

#[test]
fn connecting() {
    let mut model = Model::new(false, false, None);
    feed(
        &mut model,
        Feed::Source(SourceState::Connecting {
            addr: "127.0.0.1:59607".into(),
            pid: 4812,
        }),
    );
    every_size("connecting", &model);
}

#[test]
fn host_lost() {
    let mut model = live_board();
    feed(
        &mut model,
        Feed::Source(SourceState::Lost {
            since: "14:02:07Z".into(),
            data_age_secs: 12,
            attempt: 3,
            retry_in_secs: 4,
            reason: "connection refused".into(),
        }),
    );
    every_size("lost", &model);
}

#[test]
fn a_host_without_features_shows_the_rate_unavailable() {
    let mut model = live_board();
    let mut snapshot = fixtures::snapshot();
    snapshot.rate = RateSupport::Unavailable("0.12.0".into());
    for row in &mut snapshot.runs {
        row.rate = None;
    }
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    act(&mut model, Action::Open);
    let mut detail = fixtures::detail(0, false);
    if let DetailData::Open(open) = &mut detail.data {
        open.rate = None;
        open.latched_since = None;
    }
    feed(&mut model, Feed::Detail(Box::new(detail)));
    let theme = Theme::monochrome();
    insta::assert_snapshot!("old_host_detail_120x32", frame(&model, &theme, 120, 32));
    act(&mut model, Action::Back);
    insta::assert_snapshot!("old_host_board_120x32", frame(&model, &theme, 120, 32));
}

#[test]
fn run_detail_with_its_log() {
    let mut model = live_board();
    // pay-triage, the supervised Run (third on the attention-first board).
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    assert_eq!(act(&mut model, Action::Open).len(), 1);
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(2, true))),
    );
    every_size("detail", &model);
}

#[test]
fn run_detail_over_its_ceiling() {
    let mut model = live_board();
    act(&mut model, Action::Open);
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(0, false))),
    );
    every_size("detail_breach", &model);
}

#[test]
fn read_only_hides_the_log() {
    let mut model = live_board();
    model.read_only = true;
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    act(&mut model, Action::Open);
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(2, true))),
    );
    let text = frame(&model, &Theme::monochrome(), 120, 32);
    assert!(!text.contains("read from this machine's disk"), "{text}");
    insta::assert_snapshot!("detail_read_only_120x32", text);
}

#[test]
fn run_detail_loading_compacted_gone_and_failed() {
    let mut model = live_board();
    act(&mut model, Action::Open);
    let theme = Theme::monochrome();
    insta::assert_snapshot!("detail_loading_80x24", frame(&model, &theme, 80, 24));
    let id = model.detail.clone().unwrap();
    let compacted = hekma_engine::CompactedRun {
        run_id: id.clone(),
        input_tokens: 182_000_000,
        output_tokens: 26_000_000,
        cached_tokens: 0,
        cost_micros: None,
        pricing_known: false,
        labels: Vec::new(),
        end_cause: "completed".into(),
        control_depth: "announced".into(),
        created_at: "2026-12-01T13:41:10Z".into(),
        ended_at: "2026-12-01T15:02:00Z".into(),
        compacted_at: "2026-12-09T03:00:00Z".into(),
    };
    for (name, data) in [
        (
            "detail_compacted",
            DetailData::Compacted(Box::new(compacted)),
        ),
        ("detail_gone", DetailData::Gone),
        (
            "detail_failed",
            DetailData::Failed("the host answered 500: the store is busy".into()),
        ),
    ] {
        feed(
            &mut model,
            Feed::Detail(Box::new(Detail {
                run_id: id.clone(),
                data,
            })),
        );
        every_size(name, &model);
    }
}

#[test]
fn a_run_that_ended_while_open_says_so() {
    let mut model = live_board();
    act(&mut model, Action::Open);
    let mut detail = fixtures::detail(0, false);
    if let DetailData::Open(open) = &mut detail.data {
        open.view.record.status = RunStatus::Ended;
        open.view.record.ended_at = Some("2026-12-13T14:03:00Z".into());
        open.view.record.end_cause = Some("closed".into());
    }
    feed(&mut model, Feed::Detail(Box::new(detail)));
    let text = frame(&model, &Theme::monochrome(), 80, 24);
    assert!(
        text.contains("This Run ended at 2026-12-13T14:03:00Z (closed)"),
        "{text}"
    );
    insta::assert_snapshot!("detail_ended_80x24", text);
}

#[test]
fn fleet_tab() {
    let mut model = live_board();
    act(&mut model, Action::Tab(Tab::Fleet));
    every_size("fleet", &model);
}

#[test]
fn policies_tab() {
    let mut model = live_board();
    act(&mut model, Action::Tab(Tab::Policies));
    let theme = Theme::monochrome();
    insta::assert_snapshot!("policies_loading_80x24", frame(&model, &theme, 80, 24));
    let mut snapshot = fixtures::snapshot();
    snapshot.policies = Some(fixtures::policies());
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    every_size("policies", &model);
}

#[test]
fn calls_tab() {
    let mut model = live_board();
    act(&mut model, Action::Tab(Tab::Calls));
    let mut snapshot = fixtures::snapshot();
    snapshot.calls = Some(fixtures::calls());
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    every_size("calls", &model);
}

#[test]
fn host_tab() {
    let mut model = live_board();
    act(&mut model, Action::Tab(Tab::Host));
    let mut snapshot = fixtures::snapshot();
    snapshot.host = Some(fixtures::host_view());
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    every_size("host", &model);
    let text = frame(&model, &Theme::monochrome(), 120, 32);
    assert!(text.contains("7 h 59 min more"), "{text}");
}

#[test]
fn host_tab_without_a_host() {
    let mut model = Model::new(false, false, None);
    feed(
        &mut model,
        Feed::Source(SourceState::ReadOnly { problem: None }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::Tab(Tab::Host));
    insta::assert_snapshot!(
        "host_none_80x24",
        frame(&model, &Theme::monochrome(), 80, 24)
    );
}

#[test]
fn help_overlay() {
    let mut model = live_board();
    act(&mut model, Action::Help);
    every_size("help", &model);
}

#[test]
fn typing_find_and_selector_and_a_notice() {
    let theme = Theme::monochrome();
    let mut model = live_board();
    act(&mut model, Action::Find);
    for c in "pay".chars() {
        act(&mut model, Action::Type(c));
    }
    insta::assert_snapshot!("find_80x24", frame(&model, &theme, 80, 24));
    act(&mut model, Action::Back);
    act(&mut model, Action::Selector);
    for c in "env=".chars() {
        act(&mut model, Action::Type(c));
    }
    insta::assert_snapshot!("selector_80x24", frame(&model, &theme, 80, 24));
    act(&mut model, Action::Submit);
    insta::assert_snapshot!("notice_80x24", frame(&model, &theme, 80, 24));
}

#[test]
fn no_frame_advertises_an_action_key() {
    // C5 is read-only: no footer or help line offers pause, hold, stop,
    // budget, labels or the like.
    let mut model = live_board();
    let theme = Theme::monochrome();
    let mut frames = vec![
        frame(&model, &theme, 120, 32),
        frame(&model, &theme, 80, 24),
    ];
    act(&mut model, Action::Help);
    frames.push(frame(&model, &theme, 120, 32));
    act(&mut model, Action::Help);
    act(&mut model, Action::Open);
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(0, false))),
    );
    frames.push(frame(&model, &theme, 120, 32));
    for text in frames {
        for offer in [
            "p pause",
            "h hold",
            "S stop",
            "b budget",
            "e labels",
            "space mark",
            "C close",
            "d drain",
        ] {
            assert!(!text.contains(offer), "{offer} in\n{text}");
        }
    }
}

#[test]
fn every_limit_name_keeps_a_space_before_its_meter() {
    let mut summary = fixtures::budgeted(
        fixtures::summary(
            "run_01M9NG78Z7HVPA9WH9DNQFHXN9",
            Some("pay-triage"),
            true,
            RunStatus::Active,
            ControlDepth::Supervised,
        ),
        112_000,
        200_000,
        BreachAction::Warn,
    );
    let budget = summary.budget.as_mut().unwrap();
    budget.view.cumulative_limit = Some(400_000);
    budget.view.cumulative_remaining = Some(288_000);
    budget.view.cumulative_cost_cap = Some(Micros(5_000_000));
    budget.view.cumulative_dollars_remaining = Some(Micros(5_000_000));
    let lines: Vec<String> = budget_lines(&summary, &Theme::monochrome(), 60)
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    for name in ["tokens per run", "tokens cumulative", "dollars cumulative"] {
        let line = lines
            .iter()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("no {name} line in {lines:#?}"));
        let meter = line.chars().nth(LABEL_W).unwrap();
        assert!(
            line.chars().nth(LABEL_W - 1) == Some(' ') && meter != ' ',
            "{name}: the meter starts after a space at column {LABEL_W}: {line:?}"
        );
    }
}

#[test]
fn an_empty_events_pane_wraps_its_words_to_the_pane() {
    let model = live_board();
    let lines = event_lines(&model, &[], false, &Theme::monochrome(), 30);
    let text: Vec<String> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    assert!(text.len() > 1, "{text:#?}");
    assert!(text.iter().all(|line| width_of(line) <= 30), "{text:#?}");
    assert!(text.concat().contains("as they happen."), "{text:#?}");
}

#[test]
fn a_run_event_too_wide_for_its_pane_puts_its_detail_on_its_own_line() {
    let model = live_board();
    let events: Vec<&EventLine> = model.events.iter().collect();
    let theme = Theme::monochrome();
    let text = |width: u16| -> Vec<String> {
        event_lines(&model, &events[..1], false, &theme, width)
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect()
            })
            .collect()
    };
    let wide = text(80);
    assert_eq!(wide.len(), 1, "{wide:#?}");
    assert!(wide[0].ends_with(&events[0].detail), "{wide:#?}");
    let narrow = text(38);
    assert_eq!(narrow.len(), 2, "{narrow:#?}");
    assert_eq!(narrow[1].trim_start(), events[0].detail, "{narrow:#?}");
}

#[test]
fn a_status_word_before_more_words_is_not_padded() {
    let theme = Theme::monochrome();
    assert_eq!(status_word("held", &theme).content, "‖ held");
    assert_eq!(status_spans("held", 9, &theme).content, "‖ held   ");
}

#[test]
fn numbers_read_short() {
    assert_eq!(short_count(840), "840");
    assert_eq!(short_count(1_240), "1.2k");
    assert_eq!(short_count(88_400), "88.4k");
    assert_eq!(short_count(124_000_000), "124M");
    assert_eq!(short_count(8_000_000), "8.0M");
    assert_eq!(per_sec(1_240_000), "1.2k");
    assert_eq!(per_sec(400), "0.4");
    assert_eq!(per_sec(3_000), "3");
    assert_eq!(duration_words(104_000), "28 h");
    assert_eq!(duration_words(600), "10 min");
    assert_eq!(duration_words(40), "40 s");
    assert_eq!(hold_words(28_740), "7 h 59 min");
    assert_eq!(hold_words(28_800), "8 h");
    assert_eq!(hold_words(30), "30 s");
}

#[test]
fn too_small_says_so_and_points_at_ps() {
    let model = live_board();
    let text = frame(&model, &Theme::monochrome(), 59, 30);
    assert!(text.contains("terminal too small (60×12 needed)"), "{text}");
    let text = frame(&model, &Theme::monochrome(), 100, 11);
    assert!(text.contains("use hekma ps"), "{text}");
}
