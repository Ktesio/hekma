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
