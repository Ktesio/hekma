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
fn a_read_only_frame_advertises_no_action_key() {
    // --read-only: no footer, help or detail line offers pause, hold,
    // stop, budget, labels or the like.
    let mut model = Model::new(true, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    let theme = Theme::monochrome();
    let mut frames = vec![
        frame(&model, &theme, 120, 32),
        frame(&model, &theme, 80, 24),
    ];
    act(&mut model, Action::Help);
    frames.push(frame(&model, &theme, 120, 32));
    act(&mut model, Action::Help);
    act(&mut model, Action::Open);
    let mut detail = fixtures::detail(0, false);
    if let crate::top::data::DetailData::Open(open) = &mut detail.data {
        open.verbs = Some(verbs());
    }
    feed(&mut model, Feed::Detail(Box::new(detail)));
    frames.push(frame(&model, &theme, 120, 32));
    for text in frames {
        for offer in [
            "p pause",
            "h hold",
            "t stop",
            "b budget",
            "e labels",
            "space mark",
            "c  close",
            "d drain",
            "p  pause",
            "t  stop",
            "keys here",
            "? keys, actions",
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

// ---- actions (C6) ------------------------------------------------------

use crate::top::action::{ActionFeed, ActionRequest, Plan, Refused, RunPlan, RunResult, Verb};

const PAY_TRIAGE: &str = "run_01M9NG78Z7HVPA9WH9DNQFHXN9";

/// The host's verbs for the detail's `keys here` lines.
fn verbs() -> hekma_engine::RunVerbs {
    serde_json::from_value(serde_json::json!({
        "pause": {"available": true},
        "resume": {"available": false, "code": "verb-unavailable", "reason": "not paused"},
        "hold": {"available": true},
        "release": {"available": false, "code": "verb-unavailable", "reason": "not held"},
        "drain": {"available": true},
        "stop": {"available": true},
        "reject": {"available": true},
        "close": {"available": false, "code": "owns-process", "reason": "owns a process"},
        "reroute": {"available": true},
    }))
    .unwrap()
}

/// Snapshot `model` at the table and card sizes (dialogs are the same
/// box at every size, cut to the screen).
fn two_sizes(name: &str, model: &Model) {
    for (width, height) in [(120, 32), (80, 24)] {
        insta::assert_snapshot!(
            format!("{name}_{width}x{height}"),
            frame(model, &Theme::monochrome(), width, height)
        );
    }
}

fn select(model: &mut Model, run_id: &str) {
    act(model, Action::First);
    for _ in 0..10 {
        if model.selected.as_deref() == Some(run_id) {
            return;
        }
        act(model, Action::Down);
    }
    panic!("{run_id} not on the board");
}

fn planned(requests: &[Request]) -> crate::top::action::Action {
    for request in requests {
        if let Request::Action(action) = request {
            if let ActionRequest::Plan { action, .. } = action.as_ref() {
                return action.clone();
            }
        }
    }
    panic!("no plan request in {requests:?}");
}

fn verb_plan(
    run_id: &str,
    verb: &str,
    from: &str,
    to: &str,
    affected: &[&str],
) -> hekma_engine::VerbPlan {
    serde_json::from_value(serde_json::json!({
        "run_id": run_id,
        "verb": verb,
        "would": verb,
        "acts_on": "process",
        "agent": "pay-triage",
        "from": from,
        "to": to,
        "reasons": [],
        "affected_runs": affected,
    }))
    .unwrap()
}

/// Pin the in-flight clock, so the frames do not move with the wall
/// clock.
fn pin_clock(model: &mut Model) {
    for inflight in &mut model.inflight {
        inflight.since = "14:02:09Z".into();
    }
}

fn action_feed(model: &mut Model, feed: ActionFeed) {
    let _ = model.update(Msg::Feed(Feed::Action(Box::new(feed))));
}

/// pay-triage's stop dialog with the host's plan.
fn stop_confirm() -> Model {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    let action = planned(&act(&mut model, Action::Verb(Verb::Stop)));
    let crate::top::action::Target::Runs(runs) = &action.target else {
        panic!()
    };
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Runs(vec![RunPlan {
                run: runs[0].clone(),
                plan: Ok(verb_plan(
                    PAY_TRIAGE,
                    "stop",
                    "active",
                    "ended",
                    &[
                        PAY_TRIAGE,
                        "run_01M9NG78CHILD000000000001",
                        "run_01M9NG78CHILD000000000002",
                    ],
                )),
            }]),
        },
    );
    model
}

#[test]
fn dialog_stop_confirm() {
    two_sizes("dialog_stop", &stop_confirm());
}

#[test]
fn dialog_enter_does_not_confirm() {
    let mut model = stop_confirm();
    act(&mut model, Action::Submit);
    two_sizes("dialog_enter_hint", &model);
}

#[test]
fn dialog_planning_and_start_host() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Pause));
    two_sizes("dialog_planning", &model);
    let mut model = Model::new(false, false, None).with_state_dir("<state>");
    feed(
        &mut model,
        Feed::Source(SourceState::ReadOnly { problem: None }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Pause));
    two_sizes("dialog_start_host", &model);
}

#[test]
fn dialog_changed_plan() {
    let mut model = stop_confirm();
    let Some(crate::top::model::Dialog::Confirm { action, plan, .. }) = model.dialog.clone() else {
        panic!()
    };
    act(&mut model, Action::Yes);
    action_feed(
        &mut model,
        ActionFeed::Replanned {
            id: action.id,
            plan,
            why: "the Run changed since this plan was shown".into(),
        },
    );
    two_sizes("dialog_changed", &model);
}

#[test]
fn dialog_marked_runs() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Mark);
    select(&mut model, "run_01M9NG5S1DOCSWRITER0000001");
    act(&mut model, Action::Mark);
    two_sizes("marks_board", &model);
    let action = planned(&act(&mut model, Action::Verb(Verb::Pause)));
    let crate::top::action::Target::Runs(runs) = &action.target else {
        panic!()
    };
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Runs(vec![
                RunPlan {
                    run: runs[0].clone(),
                    plan: Ok(verb_plan(
                        PAY_TRIAGE,
                        "pause",
                        "active",
                        "held",
                        &[PAY_TRIAGE],
                    )),
                },
                RunPlan {
                    run: runs[1].clone(),
                    plan: Err(Refused::new(
                        "verb-unavailable",
                        "docs-writer is held, not running",
                    )),
                },
            ]),
        },
    );
    two_sizes("dialog_marked", &model);
}

#[test]
fn dialog_selector_set_and_too_many() {
    let mut model = Model::new(false, false, Some("team=pay".into()));
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::WholeSelector);
    two_sizes("selector_armed", &model);
    let action = planned(&act(&mut model, Action::Verb(Verb::Drain)));
    let row = |id: &str, agent: &str| crate::cli::fanout::PlanRow {
        run_id: id.into(),
        control: "supervised".into(),
        status: "active".into(),
        agent: agent.into(),
    };
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Set {
                token: "set_x".into(),
                rows: vec![
                    row(PAY_TRIAGE, "pay-triage"),
                    row("run_01M9NG79PAYB0000000000001", "pay-b"),
                ],
                minted: std::time::Instant::now(),
            },
        },
    );
    two_sizes("dialog_set", &model);
    act(&mut model, Action::No);
    let action = planned(&act(&mut model, Action::Verb(Verb::Stop)));
    action_feed(
        &mut model,
        ActionFeed::Failed {
            id: action.id,
            refused: Refused::new(
                "too-many-runs",
                "the Selector matches 1204 Runs; a set holds at most 1000",
            ),
        },
    );
    two_sizes("dialog_too_many", &model);
}

fn outcome(fired: bool) -> hekma_engine::RunLimitsOutcome {
    use hekma_engine::{BreachAction, LimitSource, RunLimits};
    hekma_engine::RunLimitsOutcome {
        run_id: hekma_engine::RunId::from_wire(PAY_TRIAGE),
        direction: hekma_engine::LimitsDirection::Lowered,
        prior_limits: RunLimits::default(),
        limits: RunLimits {
            token_per_run: Some(100_000_000),
            ..RunLimits::default()
        },
        resolution: hekma_engine::PolicyResolution {
            tokens: hekma_engine::TokenBudget::none(),
            dollars: hekma_engine::CostCap::none(),
            action: BreachAction::Pause,
            effective_action: BreachAction::Pause,
            scent_check: hekma_engine::ScentCheckMode::Off,
            rate: None,
            sources: hekma_engine::LimitSources {
                tokens_per_run: LimitSource::Run,
                tokens_cumulative: LimitSource::Unset,
                dollars_per_run: LimitSource::Unset,
                dollars_cumulative: LimitSource::Unset,
                breach_action: LimitSource::Default,
                scent_check: LimitSource::Default,
                rate: LimitSource::Unset,
            },
            fallback: None,
            unpriced: None,
            fail_closed: None,
        },
        fired: if fired {
            vec![hekma_engine::GovernanceDecision {
                dimension: hekma_engine::BreachDimension::Tokens,
                scope: hekma_engine::BreachScope::PerRun,
                action: BreachAction::Pause,
                limit: 100_000_000,
                observed: 112_000_000,
            }]
        } else {
            Vec::new()
        },
        re_armed: Vec::new(),
        fence_cleared: Vec::new(),
        notes: Vec::new(),
        dry_run: true,
        run_scoped: true,
    }
}

#[test]
fn dialog_budget_editor_and_its_breach() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Budget));
    two_sizes("budget_editor", &model);
    for c in "100000000".chars() {
        act(&mut model, Action::Type(c));
    }
    two_sizes("budget_breach", &model);
    let action = planned(&act(&mut model, Action::Submit));
    let crate::top::action::Target::Runs(runs) = &action.target else {
        panic!()
    };
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Budget {
                run: runs[0].clone(),
                outcome: Box::new(Ok(outcome(true))),
            },
        },
    );
    two_sizes("budget_confirm", &model);
}

#[test]
fn dialog_budget_refuses_a_shorthand() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Budget));
    for c in "150M".chars() {
        act(&mut model, Action::Type(c));
    }
    act(&mut model, Action::Submit);
    two_sizes("budget_error", &model);
}

#[test]
fn dialog_labels_and_reroute() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Labels));
    for c in "env=prod -team".chars() {
        act(&mut model, Action::Type(c));
    }
    two_sizes("labels_box", &model);
    act(&mut model, Action::Back);
    act(&mut model, Action::Verb(Verb::Labels));
    for c in "oops".chars() {
        act(&mut model, Action::Type(c));
    }
    act(&mut model, Action::Submit);
    two_sizes("labels_error", &model);
    act(&mut model, Action::Back);
    act(&mut model, Action::Verb(Verb::Reroute));
    for c in "openai/cheap".chars() {
        act(&mut model, Action::Type(c));
    }
    two_sizes("reroute_box", &model);
}

#[test]
fn undo_lines_and_the_in_flight_queue() {
    let mut model = stop_confirm();
    act(&mut model, Action::Yes);
    pin_clock(&mut model);
    two_sizes("inflight_one", &model);
    // A resume acts at once and leaves its undo line.
    select(&mut model, "run_01M9NG5S1DOCSWRITER0000001");
    let resume = planned(&act(&mut model, Action::Verb(Verb::Resume)));
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: resume.id,
            results: vec![RunResult {
                run_id: "run_01M9NG5S1DOCSWRITER0000001".into(),
                result: Ok("resumed".into()),
            }],
            notes: Vec::new(),
            undo: None,
        },
    );
    two_sizes("undo_resume", &model);
    // A label edit's undo.
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Labels));
    for c in "env=prod".chars() {
        act(&mut model, Action::Type(c));
    }
    let labels = planned(&act(&mut model, Action::Submit));
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: labels.id,
            results: vec![RunResult {
                run_id: PAY_TRIAGE.into(),
                result: Ok("labels set".into()),
            }],
            notes: Vec::new(),
            undo: Some("env=staging".into()),
        },
    );
    two_sizes("undo_labels", &model);
    // q with the stop still in flight asks.
    act(&mut model, Action::Quit);
    two_sizes("dialog_quit", &model);
}

#[test]
fn the_remote_header() {
    let mut model = Model::new(false, false, None).with_remote("https://fleet.example:7420");
    feed(
        &mut model,
        Feed::Source(SourceState::Live {
            addr: "https://fleet.example:7420".into(),
            version: "0.13.0".into(),
            streaming: true,
        }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    two_sizes("remote", &model);
    // The log pane says why it is empty.
    act(&mut model, Action::Open);
    let mut detail = fixtures::detail(0, true);
    if let crate::top::data::DetailData::Open(open) = &mut detail.data {
        open.log = Some(crate::top::data::LogPane::Unreadable(
            crate::top::source::REMOTE_LOG.to_string(),
        ));
    }
    feed(&mut model, Feed::Detail(Box::new(detail)));
    two_sizes("remote_detail", &model);
}

#[test]
fn the_detail_says_which_keys_work_here() {
    let mut model = live_board();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Open);
    let mut detail = fixtures::detail(2, false);
    if let crate::top::data::DetailData::Open(open) = &mut detail.data {
        open.verbs = Some(verbs());
    }
    feed(&mut model, Feed::Detail(Box::new(detail)));
    two_sizes("detail_verbs", &model);
}

#[test]
fn the_help_lists_the_actions_unless_read_only() {
    let mut model = Model::new(true, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::Help);
    two_sizes("help_read_only", &model);
}

/// Quitting with a marked-Runs action in flight says that the Runs not yet
/// sent are not acted on (they go one request at a time).
#[test]
fn quitting_with_marked_runs_in_flight_says_the_rest_are_not_sent() {
    use crate::top::action::{Action as Act, Payload, RunRef, Target, Verb};
    use crate::top::model::{Dialog, InFlight};
    let mut model = live_board();
    let run = |id: &str| RunRef {
        run_id: id.into(),
        name: id.into(),
        agent: None,
    };
    model.inflight.push(InFlight {
        action: Act {
            id: 1,
            verb: Verb::Hold,
            target: Target::Runs(vec![run("run_a"), run("run_b")]),
            payload: Payload::Plain,
        },
        since: "14:02:09Z".into(),
    });
    model.dialog = Some(Dialog::Quit);
    let text = frame(&model, &Theme::monochrome(), 120, 32);
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("one at a time"), "{text}");
    assert!(flat.contains("not acted on"), "{text}");
}
