//! The action rules, pure: keys, the ask-first rule (D4), plan checks,
//! the words of a dialog and the editors' parsers.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hekma_engine::{BreachAction, RunLimitField};

use super::*;
use crate::cli::fanout::PlanRow;

fn plan_of(run_id: &str, verb: &str, from: &str, to: &str, affected: &[&str]) -> VerbPlan {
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

fn run(id: &str, name: &str, agent: Option<&str>) -> RunRef {
    RunRef {
        run_id: id.into(),
        name: name.into(),
        agent: agent.map(str::to_string),
    }
}

fn one(verb: Verb, payload: Payload) -> Action {
    Action {
        id: 1,
        verb,
        target: Target::Runs(vec![run("run_01PAY", "pay-triage", Some("pay-triage"))]),
        payload,
    }
}

#[test]
fn every_action_key_is_lower_case_and_unique() {
    let mut seen = Vec::new();
    for verb in Verb::ALL {
        let key = verb.key();
        assert!(key.is_ascii_lowercase(), "{verb:?}");
        assert_eq!(Verb::of_key(key), Some(verb));
        assert_eq!(Verb::of_key(key.to_ascii_uppercase()), None);
        assert!(!seen.contains(&key), "{key} twice");
        seen.push(key);
    }
    // None takes a key that moves or views.
    for taken in ['j', 'k', 'g', 'f', 's', 'x', 'm', 'q'] {
        assert_eq!(Verb::of_key(taken), None, "{taken}");
    }
}

#[test]
fn only_resume_release_and_labels_may_act_without_asking() {
    for verb in Verb::ALL {
        let at_once = matches!(verb, Verb::Resume | Verb::Release | Verb::Labels);
        assert_eq!(verb.may_act_at_once(), at_once, "{verb:?}");
    }
}

#[test]
fn a_resume_acts_at_once_only_when_it_reaches_one_run() {
    let alone = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", Some("pay-triage")),
        plan: Ok(plan_of(
            "run_01PAY",
            "resume",
            "held",
            "active",
            &["run_01PAY"],
        )),
    }]);
    assert!(alone.acts_at_once(Verb::Resume));
    assert!(!alone.acts_at_once(Verb::Pause));
    // The agent owns three Runs: resuming it reaches all three, so it asks.
    let wide = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", Some("pay-triage")),
        plan: Ok(plan_of(
            "run_01PAY",
            "resume",
            "held",
            "active",
            &["run_01PAY", "run_02", "run_03"],
        )),
    }]);
    assert_eq!(wide.reach(), 3);
    assert!(!wide.acts_at_once(Verb::Resume));
    // A refused plan never acts at once.
    let refused = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", None),
        plan: Err(Refused::new("verb-unavailable", "not paused")),
    }]);
    assert!(refused.nothing_acts());
    assert!(!refused.acts_at_once(Verb::Resume));
}

#[test]
fn a_set_token_is_minted_again_before_its_ten_minutes_run_out() {
    let set = |age: u64| Plan::Set {
        token: "set_x".into(),
        rows: Vec::new(),
        minted: Instant::now()
            .checked_sub(Duration::from_secs(age))
            .unwrap(),
    };
    let now = Instant::now();
    assert!(!set(0).token_expired(now));
    assert!(!set(500).token_expired(now));
    // Within the 30 s margin of the 600 s TTL: minted again first.
    assert!(set(575).token_expired(now));
    assert!(set(900).token_expired(now));
    assert!(!Plan::Runs(Vec::new()).token_expired(now));
}

#[test]
fn the_recheck_on_y_sees_a_run_that_moved() {
    let shown = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", None),
        plan: Ok(plan_of(
            "run_01PAY",
            "stop",
            "active",
            "ended",
            &["run_01PAY"],
        )),
    }]);
    assert!(shown.same_as(&shown.clone()));
    let moved = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", None),
        plan: Ok(plan_of(
            "run_01PAY",
            "stop",
            "held",
            "ended",
            &["run_01PAY"],
        )),
    }]);
    assert!(!shown.same_as(&moved));
    let grew = Plan::Runs(vec![RunPlan {
        run: run("run_01PAY", "pay-triage", None),
        plan: Ok(plan_of(
            "run_01PAY",
            "stop",
            "active",
            "ended",
            &["run_01PAY", "run_child"],
        )),
    }]);
    assert!(!shown.same_as(&grew));
    // A set: the token and its mint time do not count, the Runs do.
    let row = |id: &str| PlanRow {
        run_id: id.into(),
        control: "supervised".into(),
        status: "active".into(),
        agent: "a".into(),
    };
    let a = Plan::Set {
        token: "set_a".into(),
        rows: vec![row("run_1")],
        minted: Instant::now(),
    };
    let b = Plan::Set {
        token: "set_b".into(),
        rows: vec![row("run_1")],
        minted: Instant::now(),
    };
    let c = Plan::Set {
        token: "set_c".into(),
        rows: vec![row("run_1"), row("run_2")],
        minted: Instant::now(),
    };
    assert!(a.same_as(&b));
    assert!(!a.same_as(&c));
}

#[test]
fn the_blast_radius_names_the_agent_and_its_runs() {
    let plan = plan_of(
        "run_01PAY",
        "pause",
        "active",
        "held",
        &["run_01PAY", "run_2", "run_3"],
    );
    assert_eq!(
        blast_line(Verb::Pause, &plan),
        "pauses agent pay-triage: 3 Runs"
    );
    let stop = plan_of("run_01PAY", "stop", "active", "ended", &["run_01PAY"]);
    assert_eq!(
        blast_line(Verb::Stop, &stop),
        "stops agent pay-triage: 1 Run"
    );
}

#[test]
fn every_dialog_names_the_cli_command_that_does_the_same() {
    assert_eq!(
        one(Verb::Stop, Payload::Stop { window_secs: 30 }).same_as(),
        "hekma agent stop pay-triage --timeout 30"
    );
    assert_eq!(
        one(Verb::Hold, Payload::Plain).same_as(),
        "hekma hold run_01PAY"
    );
    assert_eq!(
        one(
            Verb::Reroute,
            Payload::Reroute {
                route: Some("openai/cheap".into())
            }
        )
        .same_as(),
        "hekma reroute run_01PAY --via openai/cheap"
    );
    let mut set = BTreeMap::new();
    set.insert("env".to_string(), "prod".to_string());
    assert_eq!(
        one(
            Verb::Labels,
            Payload::Labels {
                set,
                remove: vec!["team".into()]
            }
        )
        .same_as(),
        "hekma label set run_01PAY env=prod; hekma label remove run_01PAY team"
    );
    let marked = Action {
        id: 2,
        verb: Verb::Pause,
        target: Target::Runs(vec![
            run("run_1", "a", None),
            run("run_2", "b", None),
            run("run_3", "c", None),
        ]),
        payload: Payload::Plain,
    };
    assert!(marked.same_as().ends_with("once for each of the 3 Runs"));
    let selector = Action {
        target: Target::Selector("env=prod".into()),
        ..marked
    };
    assert_eq!(selector.same_as(), "hekma agent pause --selector env=prod");
}

#[test]
fn the_stop_window_steps_through_its_ladder() {
    assert_eq!(step_window(30, true), 60);
    assert_eq!(step_window(30, false), 10);
    assert_eq!(step_window(5, false), 5);
    assert_eq!(step_window(600, true), 600);
}

#[test]
fn a_label_edit_knows_what_undoes_it() {
    let mut prior = BTreeMap::new();
    prior.insert("env".to_string(), "staging".to_string());
    prior.insert("team".to_string(), "pay".to_string());
    let (set, remove) = parse_labels("env=prod owner=ana -team").unwrap();
    let undo = LabelUndo::of(&prior, &set, &remove);
    assert_eq!(undo.typed().as_deref(), Some("env=staging team=pay -owner"));
    // An edit that changes nothing has no undo.
    let (same, none) = parse_labels("env=staging").unwrap();
    assert_eq!(LabelUndo::of(&prior, &same, &none).typed(), None);
}

#[test]
fn label_edits_are_checked_before_they_are_sent() {
    let (set, remove) = parse_labels("a=1, b=2 -c").unwrap();
    assert_eq!(set.len(), 2);
    assert_eq!(remove, ["c"]);
    assert!(parse_labels("").is_err());
    assert!(parse_labels("justaword").is_err());
    assert!(parse_labels("-k=v").is_err());
    assert!(parse_labels("Bad Key=v").is_err());
}

#[test]
fn the_budget_editor_reads_whole_tokens_and_engine_dollars() {
    let fields = |a: &str, b: &str, c: &str, d: &str| {
        [a.to_string(), b.to_string(), c.to_string(), d.to_string()]
    };
    let change = parse_budget(&fields("150000000", "", "12.50", "-"), None).unwrap();
    assert_eq!(change.set.token_per_run, Some(150_000_000));
    assert_eq!(change.set.token_cumulative, None);
    assert!(change.set.dollar_per_run_micros.is_some());
    assert_eq!(change.clear, [RunLimitField::DollarsCumulative]);
    // No `150M`: tokens are whole numbers only.
    let err = parse_budget(&fields("150M", "", "", ""), None).unwrap_err();
    assert!(err.contains("whole number"), "{err}");
    // Nothing typed is nothing to change.
    assert!(parse_budget(&fields("", "", "", ""), None).is_err());
    // The breach action alone is a change.
    let action = parse_budget(&fields("", "", "", ""), Some(BreachAction::Stop)).unwrap();
    assert_eq!(action.set.breach_action, Some(BreachAction::Stop));
    // Dollars the engine refuses are refused here too.
    assert!(parse_budget(&fields("", "", "twelve", ""), None).is_err());
}
