//! The model against recorded sequences of keys and data: the selection
//! follows its Run through re-sorts, paging asks for more only once, and
//! every request is the one the data thread needs.

use hekma_engine::{BreachAction, ControlDepth, RunStatus};

use super::*;
use crate::top::data::{EventLine, Feed, Request, SourceState, Tab};
use crate::top::fixtures;
use crate::top::input::Action;

fn act(model: &mut Model, action: Action) -> Vec<Request> {
    model.update(Msg::Action(action))
}

fn feed(model: &mut Model, feed: Feed) -> Vec<Request> {
    model.update(Msg::Feed(feed))
}

fn board_names(model: &Model) -> Vec<String> {
    model
        .board()
        .iter()
        .map(|row| run_name(&row.summary))
        .collect()
}

fn live_model() -> Model {
    let mut model = Model::new(false, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    model
}

#[test]
fn the_board_sorts_attention_first_and_ended_last() {
    let model = live_model();
    assert_eq!(
        board_names(&model),
        [
            "…H105YY37YCD",
            "docs-writer",
            "…NGB2Q4R710NP5MW",
            "pay-triage",
            "claims-b"
        ]
        .map(|name| {
            // The name cell is `…` and the id's last 8 characters.
            if let Some(rest) = name.strip_prefix('…') {
                format!("…{}", &rest[rest.len() - 8..])
            } else {
                name.to_string()
            }
        })
    );
    // The first Run is selected.
    assert_eq!(
        model.selected.as_deref(),
        Some("run_01M9NGAVZGGNTH8H105YY37YCD")
    );
}

#[test]
fn the_selection_stays_on_its_run_when_the_board_re_sorts() {
    let mut model = live_model();
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    assert_eq!(
        model.selected.as_deref(),
        Some("run_01M9NG78Z7HVPA9WH9DNQFHXN9")
    );
    // pay-triage breaches: it moves up among the anomalies (behind the
    // fuller over-ceiling Run), and the selection goes with it.
    let mut snapshot = fixtures::snapshot();
    snapshot.runs[2].summary =
        fixtures::breached(snapshot.runs[2].summary.clone(), BreachAction::Pause);
    snapshot.runs[2].summary.record.status = RunStatus::Held;
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    assert_eq!(
        model.selected.as_deref(),
        Some("run_01M9NG78Z7HVPA9WH9DNQFHXN9")
    );
    assert_eq!(board_names(&model)[1], "pay-triage");
}

#[test]
fn a_run_that_vanishes_leaves_the_cursor_on_its_neighbour() {
    let mut model = live_model();
    act(&mut model, Action::Down);
    let gone = model.selected.clone().unwrap();
    let mut snapshot = fixtures::snapshot();
    snapshot.runs.retain(|row| row.run_id() != gone);
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    let selected = model.selected.clone().unwrap();
    assert_ne!(selected, gone);
    assert_eq!(model.board()[1].run_id(), selected);
}

#[test]
fn sort_cycles_through_every_order() {
    let mut model = live_model();
    let mut seen = vec![model.sort];
    for _ in 0..5 {
        act(&mut model, Action::Sort);
        seen.push(model.sort);
    }
    assert_eq!(
        seen,
        [
            SortKey::Attention,
            SortKey::Percent,
            SortKey::Rate,
            SortKey::Newest,
            SortKey::Name,
            SortKey::Attention
        ]
    );
    act(&mut model, Action::Sort);
    // Fullest budget first: the over-ceiling Run, then pay-triage (56%),
    // then docs-writer (38%), then the Runs with no limit.
    assert_eq!(board_names(&model)[1], "pay-triage");
    act(&mut model, Action::Sort);
    // Fastest burn first.
    assert_eq!(board_names(&model)[1], "pay-triage");
    act(&mut model, Action::Sort);
    act(&mut model, Action::Sort);
    // By name.
    assert_eq!(board_names(&model)[0], "claims-b");
}

#[test]
fn exceptions_only_and_clearing_ended_runs() {
    let mut model = live_model();
    act(&mut model, Action::Exceptions);
    assert_eq!(model.board().len(), 3);
    act(&mut model, Action::Exceptions);
    assert_eq!(model.board().len(), 5);
    act(&mut model, Action::ClearEnded);
    assert_eq!(model.board().len(), 4);
    assert!(!board_names(&model).contains(&"claims-b".to_string()));
    // A fresh read keeps it cleared: rows never come back on their own.
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    assert_eq!(model.board().len(), 4);
}

#[test]
fn find_filters_the_loaded_rows_and_esc_clears_it() {
    let mut model = live_model();
    act(&mut model, Action::Find);
    assert_eq!(model.typing, Typing::Find);
    for c in "PAY".chars() {
        act(&mut model, Action::Type(c));
    }
    assert_eq!(board_names(&model), ["pay-triage"]);
    assert_eq!(
        model.selected.as_deref(),
        Some("run_01M9NG78Z7HVPA9WH9DNQFHXN9")
    );
    // enter keeps the find; esc then clears it.
    act(&mut model, Action::Submit);
    assert_eq!(model.typing, Typing::Nothing);
    assert_eq!(model.board().len(), 1);
    act(&mut model, Action::Back);
    assert_eq!(model.board().len(), 5);
    // An id fragment finds too.
    act(&mut model, Action::Find);
    for c in "r710n".chars() {
        act(&mut model, Action::Type(c));
    }
    assert_eq!(model.board().len(), 1);
    act(&mut model, Action::Erase);
    act(&mut model, Action::Back);
    assert!(model.find.is_empty());
}

#[test]
fn a_selector_is_parsed_before_it_is_sent() {
    let mut model = live_model();
    act(&mut model, Action::Selector);
    for c in "env=".chars() {
        act(&mut model, Action::Type(c));
    }
    assert!(act(&mut model, Action::Submit).is_empty());
    assert!(model.notice.as_deref().unwrap().starts_with("selector:"));
    assert_eq!(model.selector, None);
    act(&mut model, Action::Selector);
    for c in "env=prod".chars() {
        act(&mut model, Action::Type(c));
    }
    let requests = act(&mut model, Action::Submit);
    assert_eq!(requests, [Request::Selector(Some("env=prod".into()))]);
    assert_eq!(model.selector.as_deref(), Some("env=prod"));
    // The same Selector again asks for nothing; an empty one clears it.
    act(&mut model, Action::Selector);
    assert!(act(&mut model, Action::Submit).is_empty());
    act(&mut model, Action::Selector);
    for _ in 0..8 {
        act(&mut model, Action::Erase);
    }
    assert_eq!(act(&mut model, Action::Submit), [Request::Selector(None)]);
}

#[test]
fn opening_and_closing_a_run_asks_for_its_detail() {
    let mut model = live_model();
    let id = model.selected.clone().unwrap();
    assert_eq!(
        act(&mut model, Action::Open),
        [Request::Detail(Some(id.clone()))]
    );
    // Moving does nothing while the detail is open.
    act(&mut model, Action::Down);
    assert_eq!(model.selected.as_deref(), Some(id.as_str()));
    // A detail for another Run (a late reply) is dropped.
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(2, false))),
    );
    assert!(model.detail_data.is_none());
    feed(
        &mut model,
        Feed::Detail(Box::new(fixtures::detail(0, false))),
    );
    assert!(model.detail_data.is_some());
    assert_eq!(act(&mut model, Action::Back), [Request::Detail(None)]);
    assert!(model.detail.is_none() && model.detail_data.is_none());
    // A tab switch closes the detail and names the tab.
    act(&mut model, Action::Open);
    assert_eq!(
        act(&mut model, Action::Tab(Tab::Fleet)),
        [Request::Detail(None), Request::Tab(Tab::Fleet)]
    );
    // enter opens Runs only.
    assert!(act(&mut model, Action::Open).is_empty());
}

#[test]
fn scrolling_near_the_end_pages_in_more_once() {
    let mut model = live_model();
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::many(20))));
    model.update(Msg::Page(10));
    let mut asked = 0;
    for _ in 0..30 {
        asked += act(&mut model, Action::Down)
            .iter()
            .filter(|request| **request == Request::More)
            .count();
    }
    assert_eq!(asked, 1, "More is asked once until the next read lands");
    // The page keeps the selection in view.
    let index = model
        .board()
        .iter()
        .position(|row| Some(row.run_id()) == model.selected.as_deref())
        .unwrap();
    assert!(index >= model.offset && index < model.offset + model.page);
    // The next read lands; scrolling again may ask again.
    let landed = feed(&mut model, Feed::Snapshot(Box::new(fixtures::many(30))));
    let again: usize = landed.len()
        + (0..20)
            .map(|_| act(&mut model, Action::Down).len())
            .sum::<usize>();
    assert_eq!(again, 1);
    act(&mut model, Action::First);
    assert_eq!(model.offset, 0);
    act(&mut model, Action::PageDown);
    assert_eq!(
        model
            .board()
            .iter()
            .position(|row| Some(row.run_id()) == model.selected.as_deref()),
        Some(10)
    );
}

#[test]
fn a_recorded_event_sequence_fills_the_tail_and_the_runs_own_events() {
    let mut model = live_model();
    for line in fixtures::events().into_iter().rev() {
        assert!(feed(&mut model, Feed::Event(line)).is_empty());
    }
    assert_eq!(model.events.len(), 5);
    assert_eq!(model.events[0].seq, Some(9));
    let breached: Vec<u64> = model
        .events_for("run_01M9NGAVZGGNTH8H105YY37YCD", None)
        .filter_map(|line| line.seq)
        .collect();
    assert_eq!(breached, [9, 7]);
    // A process-owning Run also gets its agent's transitions.
    let pay: Vec<u64> = model
        .events_for("run_01M9NG78Z7HVPA9WH9DNQFHXN9", Some("pay-triage"))
        .filter_map(|line| line.seq)
        .collect();
    assert_eq!(pay, [8, 5]);
    // The tail keeps the newest EVENT_TAIL.
    for seq in 0..(EVENT_TAIL as u64 + 20) {
        feed(
            &mut model,
            Feed::Event(EventLine {
                seq: Some(100 + seq),
                time: "14:03:00Z".into(),
                kind: "usage_update".into(),
                run_id: None,
                instance: None,
                subject: "-".into(),
                detail: String::new(),
            }),
        );
    }
    assert_eq!(model.events.len(), EVENT_TAIL);
    assert_eq!(model.events[0].seq, Some(100 + EVENT_TAIL as u64 + 19));
}

#[test]
fn lag_and_notices_show_until_the_next_key() {
    let mut model = live_model();
    feed(&mut model, Feed::Lagged(1));
    assert!(model
        .notice
        .as_deref()
        .unwrap()
        .contains("skipped 1 event;"));
    feed(&mut model, Feed::Lagged(40));
    assert!(model
        .notice
        .as_deref()
        .unwrap()
        .contains("skipped 40 events"));
    act(&mut model, Action::Down);
    assert!(model.notice.is_none());
}

#[test]
fn a_lost_host_keeps_the_rows_and_retry_asks_now() {
    let mut model = live_model();
    feed(
        &mut model,
        Feed::Source(SourceState::Lost {
            since: "14:02:07Z".into(),
            data_age_secs: 3,
            attempt: 1,
            retry_in_secs: 1,
            reason: "connection refused".into(),
        }),
    );
    assert_eq!(model.board().len(), 5);
    assert_eq!(act(&mut model, Action::Retry), [Request::Retry]);
}

#[test]
fn help_swallows_keys_until_it_closes() {
    let mut model = live_model();
    act(&mut model, Action::Help);
    let before = model.selected.clone();
    act(&mut model, Action::Down);
    act(&mut model, Action::Tab(Tab::Host));
    assert_eq!(model.selected, before);
    assert_eq!(model.tab, Tab::Runs);
    act(&mut model, Action::Back);
    assert!(!model.help);
    act(&mut model, Action::Help);
    act(&mut model, Action::Quit);
    assert!(model.quit);
}

#[test]
fn list_tabs_scroll_within_their_rows() {
    let mut model = live_model();
    act(&mut model, Action::Tab(Tab::Fleet));
    act(&mut model, Action::Down);
    act(&mut model, Action::Down);
    assert_eq!(model.list_offset, 2);
    act(&mut model, Action::Last);
    assert_eq!(model.list_offset, 3);
    act(&mut model, Action::Tab(Tab::Policies));
    assert_eq!(model.list_offset, 0);
    act(&mut model, Action::Down);
    assert_eq!(model.list_offset, 0, "no Policies read yet");
}

#[test]
fn the_mouse_toggles_and_a_click_selects() {
    let mut model = live_model();
    act(&mut model, Action::ToggleMouse);
    assert!(model.mouse);
    model.update(Msg::ClickRow(3));
    assert_eq!(model.selected.as_deref(), Some(model.board()[3].run_id()));
    model.update(Msg::ClickRow(40));
    assert_eq!(model.selected.as_deref(), Some(model.board()[3].run_id()));
}

#[test]
fn names_follow_the_design() {
    let owner = fixtures::summary(
        "run_01ABCDEFGHJKMNPQRS",
        Some("pay"),
        true,
        RunStatus::Active,
        ControlDepth::Supervised,
    );
    assert_eq!(run_name(&owner), "pay");
    let child = fixtures::summary(
        "run_01ABCDEFGHJKMNPQRS",
        Some("pay"),
        false,
        RunStatus::Active,
        ControlDepth::Supervised,
    );
    assert_eq!(run_name(&child), "…JKMNPQRS");
    let mut bound = fixtures::summary(
        "run_01ABCDEFGHJKMNPQRS",
        None,
        false,
        RunStatus::Active,
        ControlDepth::Wire,
    );
    bound.identity = Some(("binding".into(), "acme".into()));
    assert_eq!(run_name(&bound), "binding acme");
    assert!(needs_you(&fixtures::summary(
        "r",
        None,
        false,
        RunStatus::Stale,
        ControlDepth::Wire
    )));
    assert!(!needs_you(&fixtures::summary(
        "r",
        None,
        false,
        RunStatus::Active,
        ControlDepth::Wire
    )));
}

// ---- actions (C6) ------------------------------------------------------

use crate::top::action::{
    Action as Act, ActionFeed, ActionRequest, Payload, Plan, Refused, RunPlan, RunResult, Target,
    Verb,
};

const PAY_TRIAGE: &str = "run_01M9NG78Z7HVPA9WH9DNQFHXN9";
const DOCS_WRITER: &str = "run_01M9NG5S1DOCSWRITER0000001";

/// A host's dry-run answer for `verb` on `run_id`.
pub(crate) fn verb_plan(run_id: &str, verb: &str, from: &str, to: &str) -> hekma_engine::VerbPlan {
    serde_json::from_value(serde_json::json!({
        "run_id": run_id,
        "verb": verb,
        "would": verb,
        "acts_on": "process",
        "agent": "pay-triage",
        "from": from,
        "to": to,
        "reasons": [],
        "affected_runs": [run_id],
    }))
    .unwrap()
}

/// Select the Run `run_id` on the board.
fn select(model: &mut Model, run_id: &str) {
    act(model, Action::First);
    for _ in 0..10 {
        if model.selected.as_deref() == Some(run_id) {
            return;
        }
        act(model, Action::Down);
    }
    panic!("{run_id} is not on the board");
}

/// The one action request in `requests`.
fn request_of(requests: &[Request]) -> ActionRequest {
    let actions: Vec<&ActionRequest> = requests
        .iter()
        .filter_map(|request| match request {
            Request::Action(action) => Some(action.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(actions.len(), 1, "{requests:?}");
    actions[0].clone()
}

/// The action a plan request carries.
fn planned_action(requests: &[Request]) -> Act {
    match request_of(requests) {
        ActionRequest::Plan { action, .. } => action,
        other => panic!("not a plan request: {other:?}"),
    }
}

fn plan_for(action: &Act, verb: &str, from: &str, to: &str) -> Plan {
    let Target::Runs(runs) = &action.target else {
        panic!("not Runs");
    };
    Plan::Runs(
        runs.iter()
            .map(|run| RunPlan {
                run: run.clone(),
                plan: Ok(verb_plan(&run.run_id, verb, from, to)),
            })
            .collect(),
    )
}

fn action_feed(model: &mut Model, feed: ActionFeed) -> Vec<Request> {
    model.update(Msg::Feed(Feed::Action(Box::new(feed))))
}

/// A stop on pay-triage, planned and on screen.
fn stop_dialog() -> (Model, Act, Plan) {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Stop)));
    assert!(matches!(model.dialog, Some(Dialog::Planning { .. })));
    let plan = plan_for(&action, "stop", "active", "ended");
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: plan.clone(),
        },
    );
    (model, action, plan)
}

#[test]
fn read_only_turns_every_action_key_off() {
    let mut model = Model::new(true, false, None);
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    for verb in Verb::ALL {
        let requests = act(&mut model, Action::Verb(verb));
        assert!(requests.is_empty(), "{verb:?}");
        assert!(model.dialog.is_none(), "{verb:?}");
        assert!(
            model
                .notice
                .as_deref()
                .unwrap_or_default()
                .contains("--read-only"),
            "{verb:?}"
        );
    }
}

#[test]
fn a_stop_shows_the_host_plan_and_only_y_confirms() {
    let (mut model, action, plan) = stop_dialog();
    assert_eq!(action.verb, Verb::Stop);
    assert_eq!(action.payload, Payload::Stop { window_secs: 30 });
    let Target::Runs(runs) = &action.target else {
        panic!("not Runs")
    };
    assert_eq!(runs[0].run_id, PAY_TRIAGE);
    assert_eq!(runs[0].agent.as_deref(), Some("pay-triage"));
    assert!(matches!(model.dialog, Some(Dialog::Confirm { .. })));
    // enter never confirms: it only says so.
    assert!(act(&mut model, Action::Submit).is_empty());
    assert!(matches!(
        model.dialog,
        Some(Dialog::Confirm {
            enter_hint: true,
            ..
        })
    ));
    assert!(model.inflight.is_empty());
    // + widens the window.
    act(&mut model, Action::Type('+'));
    let requests = act(&mut model, Action::Yes);
    match request_of(&requests) {
        ActionRequest::Act { action, shown } => {
            assert_eq!(action.payload, Payload::Stop { window_secs: 60 });
            assert_eq!(shown, plan);
        }
        other => panic!("not an act: {other:?}"),
    }
    assert!(model.dialog.is_none());
    assert_eq!(model.inflight.len(), 1);
    assert!(model.inflight[0].words().contains("stopping pay-triage"));
    assert!(model.inflight[0].words().contains("(up to 60 s)"));
}

#[test]
fn n_and_esc_cancel_and_nothing_is_sent() {
    for no in [Action::No, Action::Back] {
        let (mut model, _, _) = stop_dialog();
        assert!(act(&mut model, no).is_empty());
        assert!(model.dialog.is_none());
        assert!(model.inflight.is_empty());
        assert!(!model.frozen());
    }
}

#[test]
fn the_board_holds_its_order_while_a_dialog_is_open_and_the_action_keeps_its_run() {
    let (mut model, action, _) = stop_dialog();
    let before = board_names(&model);
    assert!(model.frozen());
    // pay-triage breaches: it would sort to the top, but the order holds
    // and the cursor stays on it.
    let mut snapshot = fixtures::snapshot();
    let at = snapshot
        .runs
        .iter()
        .position(|row| row.run_id() == PAY_TRIAGE)
        .unwrap();
    snapshot.runs[at].summary =
        fixtures::breached(snapshot.runs[at].summary.clone(), BreachAction::Warn);
    feed(&mut model, Feed::Snapshot(Box::new(snapshot)));
    assert_eq!(board_names(&model), before);
    assert_eq!(model.selected.as_deref(), Some(PAY_TRIAGE));
    let Some(Dialog::Confirm { action: shown, .. }) = &model.dialog else {
        panic!("no dialog")
    };
    assert_eq!(shown.target, action.target);
    // Closed, the board re-sorts.
    act(&mut model, Action::No);
    assert!(!model.frozen());
    assert_ne!(board_names(&model), before);
    assert_eq!(model.selected.as_deref(), Some(PAY_TRIAGE));
}

#[test]
fn a_changed_plan_comes_back_as_a_new_dialog_and_nothing_is_done() {
    let (mut model, action, _) = stop_dialog();
    act(&mut model, Action::Yes);
    assert_eq!(model.inflight.len(), 1);
    let fresh = plan_for(&action, "stop", "held", "ended");
    action_feed(
        &mut model,
        ActionFeed::Replanned {
            id: action.id,
            plan: fresh.clone(),
            why: "pay-triage moved from active to paused".into(),
        },
    );
    assert!(model.inflight.is_empty());
    match &model.dialog {
        Some(Dialog::Confirm { plan, changed, .. }) => {
            assert_eq!(plan, &fresh);
            assert!(changed.as_deref().unwrap().contains("moved"));
        }
        other => panic!("no new dialog: {other:?}"),
    }
}

#[test]
fn actions_queue_one_thread_each_and_finish_in_any_order() {
    let (mut model, stop, _) = stop_dialog();
    act(&mut model, Action::Yes);
    select(&mut model, DOCS_WRITER);
    let pause = planned_action(&act(&mut model, Action::Verb(Verb::Pause)));
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: pause.id,
            plan: plan_for(&pause, "pause", "held", "held"),
        },
    );
    act(&mut model, Action::Yes);
    assert_eq!(model.inflight.len(), 2);
    assert_ne!(stop.id, pause.id);
    // The pause ends first: the stop is still in flight.
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: pause.id,
            results: vec![RunResult {
                run_id: DOCS_WRITER.into(),
                result: Ok("paused".into()),
            }],
            notes: Vec::new(),
            undo: None,
        },
    );
    assert_eq!(model.inflight.len(), 1);
    assert_eq!(model.inflight[0].action.id, stop.id);
    assert!(model
        .done
        .as_deref()
        .unwrap()
        .contains("docs-writer paused"));
}

#[test]
fn a_resume_acts_at_once_and_leaves_an_undo_line() {
    let mut model = live_model();
    select(&mut model, DOCS_WRITER);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Resume)));
    // The thread acts at once when the plan reaches only this Run; the
    // screen waits, then shows the result and its undo.
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![RunResult {
                run_id: DOCS_WRITER.into(),
                result: Ok("resumed".into()),
            }],
            notes: Vec::new(),
            undo: None,
        },
    );
    assert!(model.dialog.is_none());
    let done = model.done.clone().unwrap();
    assert!(done.contains("docs-writer resumed"), "{done}");
    assert!(done.contains("p pauses it again"), "{done}");
    // The next key clears it.
    act(&mut model, Action::Down);
    assert!(model.done.is_none());
}

#[test]
fn the_first_action_with_no_host_asks_before_starting_one() {
    let mut model = Model::new(false, false, None).with_state_dir("<state>");
    feed(
        &mut model,
        Feed::Source(SourceState::ReadOnly { problem: None }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    select(&mut model, PAY_TRIAGE);
    assert!(act(&mut model, Action::Verb(Verb::Pause)).is_empty());
    assert!(matches!(model.dialog, Some(Dialog::StartHost { .. })));
    // enter does nothing; n cancels.
    assert!(act(&mut model, Action::Submit).is_empty());
    assert!(matches!(model.dialog, Some(Dialog::StartHost { .. })));
    assert!(act(&mut model, Action::No).is_empty());
    assert!(model.dialog.is_none());
    // y starts it, then plans.
    act(&mut model, Action::Verb(Verb::Pause));
    match request_of(&act(&mut model, Action::Yes)) {
        ActionRequest::Plan { start_host, .. } => assert!(start_host),
        other => panic!("not a plan: {other:?}"),
    }
    assert!(matches!(model.dialog, Some(Dialog::Planning { .. })));
}

#[test]
fn a_remote_host_is_never_started() {
    let mut model = Model::new(false, false, None).with_remote("https://fleet.example:7420");
    assert!(model.state_dir.is_none());
    feed(
        &mut model,
        Feed::Source(SourceState::Lost {
            since: "14:02:07Z".into(),
            data_age_secs: 3,
            attempt: 2,
            retry_in_secs: 2,
            reason: "unreachable".into(),
        }),
    );
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    assert!(act(&mut model, Action::Verb(Verb::Pause)).is_empty());
    assert!(model.dialog.is_none());
    assert!(model.notice.as_deref().unwrap().contains("not answering"));
}

#[test]
fn marks_bind_their_runs_and_esc_clears_them() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Mark);
    select(&mut model, DOCS_WRITER);
    act(&mut model, Action::Mark);
    assert_eq!(model.marks.len(), 2);
    assert!(model.frozen());
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Pause)));
    let Target::Runs(runs) = &action.target else {
        panic!("not Runs")
    };
    let ids: Vec<&str> = runs.iter().map(|run| run.run_id.as_str()).collect();
    assert_eq!(ids, [PAY_TRIAGE, DOCS_WRITER]);
    act(&mut model, Action::No);
    // Marks still hold the order; esc clears them.
    assert!(model.frozen());
    act(&mut model, Action::Back);
    assert!(model.marks.is_empty());
    assert!(!model.frozen());
    // space twice unmarks.
    act(&mut model, Action::Mark);
    act(&mut model, Action::Mark);
    assert!(model.marks.is_empty());
}

#[test]
fn star_takes_every_run_the_selector_matches() {
    let mut model = live_model();
    act(&mut model, Action::WholeSelector);
    assert!(!model.whole_selector);
    assert!(model.notice.as_deref().unwrap().contains("Selector"));
    let mut model = Model::new(false, false, Some("team=pay".into()));
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::WholeSelector);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Stop)));
    assert_eq!(action.target, Target::Selector("team=pay".into()));
    assert!(action.same_as().contains("--selector team=pay"));
    // The budget and label editors stay on the selected Run.
    act(&mut model, Action::No);
    act(&mut model, Action::Verb(Verb::Budget));
    assert!(matches!(model.dialog, Some(Dialog::Budget(_))));
}

#[test]
fn more_than_a_thousand_matches_has_its_own_error() {
    let mut model = Model::new(false, false, Some("team=pay".into()));
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::WholeSelector);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Pause)));
    action_feed(
        &mut model,
        ActionFeed::Failed {
            id: action.id,
            refused: Refused::new("too-many-runs", "1204 Runs match; the cap is 1000"),
        },
    );
    match &model.dialog {
        Some(Dialog::Failed { title, message }) => {
            assert_eq!(title, "TOO MANY RUNS");
            assert!(message.contains("more than 1000"));
            assert!(message.contains("1204"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn quitting_with_actions_in_flight_asks_and_says_it_does_not_cancel() {
    let (mut model, _, _) = stop_dialog();
    act(&mut model, Action::Yes);
    act(&mut model, Action::Quit);
    assert!(!model.quit);
    assert_eq!(model.dialog, Some(Dialog::Quit));
    act(&mut model, Action::No);
    assert!(model.dialog.is_none());
    act(&mut model, Action::Quit);
    act(&mut model, Action::Yes);
    assert!(model.quit);
}

#[test]
fn the_budget_editor_reads_whole_tokens_and_asks_first() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Budget));
    let Some(Dialog::Budget(editor)) = &model.dialog else {
        panic!("no editor")
    };
    assert_eq!(editor.run.run_id, PAY_TRIAGE);
    assert!(!editor.uses.is_empty());
    for c in "150M".chars() {
        act(&mut model, Action::Type(c));
    }
    assert!(act(&mut model, Action::Submit).is_empty());
    let Some(Dialog::Budget(editor)) = &model.dialog else {
        panic!("no editor")
    };
    assert!(editor.error.as_deref().unwrap().contains("whole number"));
    act(&mut model, Action::Erase);
    act(&mut model, Action::Erase);
    act(&mut model, Action::Erase);
    act(&mut model, Action::Erase);
    for c in "100".chars() {
        act(&mut model, Action::Type(c));
    }
    // The breach action field cycles.
    for _ in 0..4 {
        act(&mut model, Action::NextField);
    }
    act(&mut model, Action::Right);
    act(&mut model, Action::Right);
    let action = planned_action(&act(&mut model, Action::Submit));
    match &action.payload {
        Payload::Budget { change } => {
            assert_eq!(change.set.token_per_run, Some(100));
            assert_eq!(change.set.breach_action, Some(BreachAction::Pause));
        }
        other => panic!("{other:?}"),
    }
    assert!(action.same_as().contains("--tokens-per-run 100"));
    assert!(matches!(model.dialog, Some(Dialog::Planning { .. })));
}

#[test]
fn a_label_edit_acts_at_once_and_shows_its_undo() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Labels));
    assert!(matches!(model.dialog, Some(Dialog::Text { .. })));
    for c in "env=prod".chars() {
        act(&mut model, Action::Type(c));
    }
    let action = planned_action(&act(&mut model, Action::Submit));
    assert!(matches!(action.payload, Payload::Labels { .. }));
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![RunResult {
                run_id: PAY_TRIAGE.into(),
                result: Ok("labels set".into()),
            }],
            notes: Vec::new(),
            undo: Some("-env".into()),
        },
    );
    let done = model.done.clone().unwrap();
    assert!(done.contains("undo: e then -env"), "{done}");
    // A bad edit stays in the box with why.
    act(&mut model, Action::Verb(Verb::Labels));
    for c in "nonsense".chars() {
        act(&mut model, Action::Type(c));
    }
    assert!(act(&mut model, Action::Submit).is_empty());
    assert!(matches!(
        model.dialog,
        Some(Dialog::Text { error: Some(_), .. })
    ));
}

#[test]
fn reroute_takes_a_route_or_nothing() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Reroute));
    for c in "openai".chars() {
        act(&mut model, Action::Type(c));
    }
    assert!(act(&mut model, Action::Submit).is_empty());
    for c in "/cheap".chars() {
        act(&mut model, Action::Type(c));
    }
    let action = planned_action(&act(&mut model, Action::Submit));
    assert_eq!(
        action.payload,
        Payload::Reroute {
            route: Some("openai/cheap".into())
        }
    );
    assert!(action.same_as().ends_with("--via openai/cheap"));
}

#[test]
fn find_looks_up_the_end_of_an_id_nothing_on_the_board_matches() {
    let mut model = live_model();
    act(&mut model, Action::Find);
    // `claims` matches a loaded name: no lookup.
    for c in "claims".chars() {
        act(&mut model, Action::Type(c));
    }
    assert!(act(&mut model, Action::Submit).is_empty());
    act(&mut model, Action::Back);
    act(&mut model, Action::Find);
    for c in "QQQQQQ7".chars() {
        act(&mut model, Action::Type(c));
    }
    match request_of(&act(&mut model, Action::Submit)) {
        ActionRequest::Resolve { suffix } => assert_eq!(suffix, "QQQQQQ7"),
        other => panic!("{other:?}"),
    }
    let id = "run_01M9NHZZZZZZZZZZZZQQQQQQ7".to_string();
    let requests = action_feed(
        &mut model,
        ActionFeed::Resolved {
            suffix: "QQQQQQ7".into(),
            found: Ok((vec![id.clone()], false)),
        },
    );
    assert_eq!(model.detail.as_deref(), Some(id.as_str()));
    assert!(requests.contains(&Request::Detail(Some(id))));
    // Two matches name both.
    act(&mut model, Action::Back);
    action_feed(
        &mut model,
        ActionFeed::Resolved {
            suffix: "QQQQQQ".into(),
            found: Ok((vec!["run_A".into(), "run_B".into()], false)),
        },
    );
    assert!(model.notice.as_deref().unwrap().contains("run_A, run_B"));
}

#[test]
fn a_plan_for_a_cancelled_dialog_is_dropped() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Hold)));
    act(&mut model, Action::Back);
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: plan_for(&action, "hold", "active", "held"),
        },
    );
    assert!(model.dialog.is_none());
}

#[test]
fn cancelling_a_resume_while_it_plans_still_shows_what_it_did() {
    let mut model = live_model();
    select(&mut model, DOCS_WRITER);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Resume)));
    // esc while the host plans: a resume acts at once on its thread, so it
    // cannot be called back; the screen says so and keeps it in flight.
    act(&mut model, Action::Back);
    assert!(model.dialog.is_none());
    assert!(model
        .notice
        .as_deref()
        .unwrap()
        .contains("may already be done"));
    assert_eq!(model.inflight.len(), 1);
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![RunResult {
                run_id: DOCS_WRITER.into(),
                result: Ok("resumed".into()),
            }],
            notes: Vec::new(),
            undo: None,
        },
    );
    assert!(model.inflight.is_empty());
    let done = model.done.clone().unwrap();
    assert!(done.contains("docs-writer resumed"), "{done}");
    // A resume that reached more than one Run came back as a plan instead:
    // with its dialog gone it is dropped, and nothing was done.
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Resume)));
    act(&mut model, Action::Back);
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: plan_for(&action, "resume", "held", "active"),
        },
    );
    assert!(model.dialog.is_none());
    assert!(model.inflight.is_empty());
}

#[test]
fn reroute_with_the_whole_selector_on_says_why_it_does_nothing() {
    let mut model = Model::new(false, false, Some("team=pay".into()));
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::WholeSelector);
    let requests = act(&mut model, Action::Verb(Verb::Reroute));
    assert!(requests.is_empty());
    assert!(model.dialog.is_none());
    assert!(model
        .notice
        .as_deref()
        .unwrap()
        .contains("press * to turn it off"));
}

#[test]
fn the_budget_editor_moves_between_fields_and_cycles_the_breach_action() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Budget));
    let editor = |model: &Model| match &model.dialog {
        Some(Dialog::Budget(editor)) => editor.clone(),
        other => panic!("{other:?}"),
    };
    act(&mut model, Action::Down);
    assert_eq!(editor(&model).focus, 1);
    act(&mut model, Action::Up);
    act(&mut model, Action::PrevField);
    // Back from the first field wraps to the breach action.
    assert_eq!(editor(&model).focus, 4);
    act(&mut model, Action::Left);
    assert_eq!(editor(&model).breach, BREACH_CHOICES.len() - 1);
    act(&mut model, Action::Type(' '));
    assert_eq!(editor(&model).breach, 0);
    // Typing on the breach field types nothing.
    act(&mut model, Action::Type('9'));
    assert!(editor(&model).fields.iter().all(String::is_empty));
    act(&mut model, Action::Back);
    assert!(model.dialog.is_none());
}

#[test]
fn the_text_box_erases_and_esc_closes_it() {
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Labels));
    act(&mut model, Action::Type('a'));
    act(&mut model, Action::Type('b'));
    act(&mut model, Action::Erase);
    match &model.dialog {
        Some(Dialog::Text { text, .. }) => assert_eq!(text, "a"),
        other => panic!("{other:?}"),
    }
    // Keys the box does not read do nothing.
    act(&mut model, Action::NextField);
    assert!(matches!(model.dialog, Some(Dialog::Text { .. })));
    act(&mut model, Action::Back);
    assert!(model.dialog.is_none());
}

#[test]
fn a_plan_where_nothing_acts_says_why_instead_of_asking() {
    // Every Run refused.
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Close)));
    let Target::Runs(runs) = &action.target else {
        panic!("not Runs")
    };
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Runs(vec![RunPlan {
                run: runs[0].clone(),
                plan: Err(Refused::new("owns-process", "it owns a process")),
            }]),
        },
    );
    match &model.dialog {
        Some(Dialog::Failed { message, .. }) => {
            assert!(message.contains("not available here"), "{message}");
            assert!(message.contains("owns-process"), "{message}");
        }
        other => panic!("{other:?}"),
    }
    act(&mut model, Action::Submit);
    assert!(model.dialog.is_none());
    // An empty set.
    let mut model = Model::new(false, false, Some("team=none".into()));
    feed(&mut model, Feed::Source(fixtures::live()));
    feed(&mut model, Feed::Snapshot(Box::new(fixtures::snapshot())));
    act(&mut model, Action::WholeSelector);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Pause)));
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Set {
                token: "t".into(),
                rows: Vec::new(),
                minted: std::time::Instant::now(),
            },
        },
    );
    match &model.dialog {
        Some(Dialog::Failed { message, .. }) => {
            assert!(message.contains("No open Run matches"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    // A budget change the host refuses.
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Verb(Verb::Budget));
    act(&mut model, Action::Type('5'));
    let action = planned_action(&act(&mut model, Action::Submit));
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan: Plan::Budget {
                run: RunRef {
                    run_id: PAY_TRIAGE.into(),
                    name: "pay-triage".into(),
                    agent: None,
                },
                outcome: Box::new(Err(Refused::new("run-ended", "the Run ended"))),
            },
        },
    );
    match &model.dialog {
        Some(Dialog::Failed { message, .. }) => {
            assert!(message.contains("refused this change"), "{message}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn results_with_refusals_say_so_and_a_replan_behind_a_dialog_is_a_notice() {
    let (mut model, action, _) = stop_dialog();
    act(&mut model, Action::Yes);
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![RunResult {
                run_id: PAY_TRIAGE.into(),
                result: Err(Refused::new("run-ended", "the Run ended")),
            }],
            notes: Vec::new(),
            undo: None,
        },
    );
    let notice = model.notice.clone().unwrap();
    assert!(
        notice.contains("was not stopped: the Run ended"),
        "{notice}"
    );
    // Marked Runs: some refused.
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Mark);
    select(&mut model, DOCS_WRITER);
    act(&mut model, Action::Mark);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Hold)));
    let plan = plan_for(&action, "hold", "active", "held");
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan,
        },
    );
    act(&mut model, Action::Yes);
    // Another dialog is open when the re-plan comes back: it waits as a
    // notice.
    act(&mut model, Action::Verb(Verb::Labels));
    action_feed(
        &mut model,
        ActionFeed::Replanned {
            id: action.id,
            plan: plan_for(&action, "hold", "held", "held"),
            why: "the Run changed".into(),
        },
    );
    let notice = model.notice.clone().unwrap();
    assert!(notice.contains("press h again"), "{notice}");
    act(&mut model, Action::Back);
    // Two marked Runs held, with a note.
    let mut model = live_model();
    select(&mut model, PAY_TRIAGE);
    act(&mut model, Action::Mark);
    select(&mut model, DOCS_WRITER);
    act(&mut model, Action::Mark);
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Hold)));
    let plan = plan_for(&action, "hold", "active", "held");
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan,
        },
    );
    act(&mut model, Action::Yes);
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![
                RunResult {
                    run_id: PAY_TRIAGE.into(),
                    result: Ok("held".into()),
                },
                RunResult {
                    run_id: DOCS_WRITER.into(),
                    result: Err(Refused::new("run-ended", "ended")),
                },
            ],
            notes: Vec::new(),
            undo: None,
        },
    );
    let notice = model.notice.clone().unwrap();
    assert!(notice.contains("1 of 2 Runs were not held"), "{notice}");
    // All held, with a note: one line, and the marks clear.
    let action = planned_action(&act(&mut model, Action::Verb(Verb::Hold)));
    let plan = plan_for(&action, "hold", "active", "held");
    action_feed(
        &mut model,
        ActionFeed::Planned {
            id: action.id,
            plan,
        },
    );
    act(&mut model, Action::Yes);
    action_feed(
        &mut model,
        ActionFeed::Done {
            id: action.id,
            results: vec![
                RunResult {
                    run_id: PAY_TRIAGE.into(),
                    result: Ok("held".into()),
                },
                RunResult {
                    run_id: DOCS_WRITER.into(),
                    result: Ok("held".into()),
                },
            ],
            notes: vec!["a note".into()],
            undo: None,
        },
    );
    let done = model.done.clone().unwrap();
    assert!(done.contains("2 Runs held"), "{done}");
    assert!(done.contains("a note"), "{done}");
    assert!(model.marks.is_empty());
}
