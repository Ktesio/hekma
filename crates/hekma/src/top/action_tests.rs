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

#[test]
fn every_verb_has_its_words_its_route_and_its_cli_command() {
    for verb in Verb::ALL {
        assert!(!verb.word().is_empty());
        assert!(verb.gerund().ends_with("ing") || verb.gerund().ends_with(" of"));
        assert!(!verb.past().is_empty());
        let (yes, no) = verb.answers();
        assert!(!yes.is_empty() && !no.is_empty());
        assert!(verb.cli().starts_with("hekma "), "{verb:?}");
        // The verbs a Run plans have a route for one Run and for a set;
        // the editors have neither and act on the selected Run only.
        assert_eq!(verb.kind().is_some(), verb.set_path().is_some());
        assert_eq!(verb.takes_a_set(), verb.kind().is_some());
        if let Some(path) = verb.set_path() {
            assert!(path.starts_with("/v0/runs/"), "{path}");
        }
        assert_eq!(
            verb.undo_hint().is_some(),
            matches!(verb, Verb::Resume | Verb::Release)
        );
    }
    let expected = [
        (Verb::Pause, "hekma agent pause pay-triage"),
        (Verb::Resume, "hekma agent resume pay-triage"),
        (Verb::Drain, "hekma agent drain pay-triage"),
        (Verb::Release, "hekma release run_01PAY"),
        (Verb::Reject, "hekma reject run_01PAY"),
        (Verb::Close, "hekma run close run_01PAY"),
    ];
    for (verb, command) in expected {
        assert_eq!(one(verb, Payload::Plain).same_as(), command);
    }
    // A Run that owns no process is named by its id, also for agent verbs.
    let wire = Action {
        target: Target::Runs(vec![run("run_01WIRE", "wire", None)]),
        ..one(Verb::Stop, Payload::Stop { window_secs: 10 })
    };
    assert_eq!(wire.same_as(), "hekma agent stop run_01WIRE --timeout 10");
    assert_eq!(
        one(Verb::Reroute, Payload::Reroute { route: None }).same_as(),
        "hekma reroute run_01PAY --off"
    );
    // A label edit with no Run to name says so.
    let unbound = Action {
        target: Target::Runs(Vec::new()),
        ..one(
            Verb::Labels,
            Payload::Labels {
                set: BTreeMap::new(),
                remove: vec!["team".into()],
            },
        )
    };
    assert_eq!(unbound.same_as(), "hekma label remove <run> team");
}

#[test]
fn a_budget_change_names_every_flag_it_sets_and_clears() {
    let change = RunLimitChange {
        set: hekma_engine::RunLimits {
            token_per_run: Some(100),
            token_cumulative: Some(500),
            dollar_per_run_micros: Some(hekma_engine::Micros(2_500_000)),
            dollar_cumulative_micros: Some(hekma_engine::Micros(10_000_001)),
            breach_action: Some(BreachAction::Pause),
            ..Default::default()
        },
        clear: vec![RunLimitField::TokensPerRun, RunLimitField::DollarsPerRun],
    };
    assert_eq!(
        budget_flags(&change),
        " --tokens-per-run 100 --tokens-cumulative 500 --dollars-per-run 2.500000 \
         --dollars-cumulative 10.000001 --breach-action pause --clear tokens-per-run,dollars-per-run"
    );
    let flags = budget_flags(&change);
    assert_eq!(
        one(Verb::Budget, Payload::Budget { change }).same_as(),
        format!("hekma budget set run_01PAY{flags}")
    );
}

#[test]
fn the_blast_radius_reads_for_calls_runs_and_unowned_processes() {
    let with = |acts_on: &str, agent: Option<&str>, would: &str, affected: &[&str]| -> VerbPlan {
        serde_json::from_value(serde_json::json!({
            "run_id": "run_1",
            "verb": "hold",
            "would": would,
            "acts_on": acts_on,
            "agent": agent,
            "from": "active",
            "to": "held",
            "reasons": [],
            "affected_runs": affected,
        }))
        .unwrap()
    };
    assert_eq!(
        blast_line(Verb::Hold, &with("calls", None, "hold", &["run_1"])),
        "holds this Run's calls: 1 Run"
    );
    assert_eq!(
        blast_line(
            Verb::Hold,
            &with("calls", None, "hold", &["run_1", "run_2"])
        ),
        "holds the calls of 2 Runs (this one and every open Run beneath it)"
    );
    assert_eq!(
        blast_line(Verb::Close, &with("run", None, "close", &["run_1"])),
        "closes this Run: 1 Run"
    );
    assert_eq!(
        blast_line(Verb::Pause, &with("process", None, "pause", &["run_1"])),
        "pauses 1 Run"
    );
    assert_eq!(
        blast_line(Verb::Reroute, &with("calls", None, "reroute", &["run_1"])),
        "reroutes this Run's calls: 1 Run"
    );
    assert_eq!(
        blast_line(Verb::Pause, &with("process", Some("a"), "", &["run_1"])),
        "acts on agent a: 1 Run"
    );
    assert_eq!(
        status_move(RunStatus::Active, RunStatus::Held),
        Some(("active".to_string(), "held".to_string()))
    );
    assert_eq!(status_move(RunStatus::Held, RunStatus::Held), None);
}

#[test]
fn sets_and_budget_plans_count_reach_and_compare() {
    let row = |id: &str, status: &str| PlanRow {
        run_id: id.into(),
        control: "supervised".into(),
        status: status.into(),
        agent: "a".into(),
    };
    let set = |rows: Vec<PlanRow>| Plan::Set {
        token: "t".into(),
        rows,
        minted: Instant::now(),
    };
    let two = set(vec![row("run_1", "active"), row("run_2", "active")]);
    assert_eq!(two.reach(), 2);
    assert!(!two.nothing_acts());
    assert!(set(Vec::new()).nothing_acts());
    assert!(!two.acts_at_once(Verb::Resume), "a set always asks");
    assert!(two.same_as(&set(vec![row("run_1", "active"), row("run_2", "active")])));
    assert!(!two.same_as(&set(vec![row("run_1", "active"), row("run_2", "held")])));
    let refused = |code: &str| Plan::Budget {
        run: run("run_1", "a", None),
        outcome: Box::new(Err(Refused::new(code, "no"))),
    };
    assert_eq!(refused("run-ended").reach(), 0);
    assert!(refused("run-ended").nothing_acts());
    assert!(!refused("run-ended").token_expired(Instant::now()));
    assert!(refused("run-ended").same_as(&refused("run-ended")));
    assert!(!refused("run-ended").same_as(&refused("run-not-found")));
    // Plans of different kinds are never the same.
    assert!(!two.same_as(&refused("run-ended")));
    // A refusal that turns into a plan is a change.
    let planned = Plan::Runs(vec![RunPlan {
        run: run("run_1", "a", None),
        plan: Ok(plan_of("run_1", "pause", "active", "held", &["run_1"])),
    }]);
    let now_refused = Plan::Runs(vec![RunPlan {
        run: run("run_1", "a", None),
        plan: Err(Refused::new("run-ended", "ended")),
    }]);
    assert!(!planned.same_as(&now_refused));
    assert!(now_refused.same_as(&now_refused.clone()));
    assert_eq!(now_refused.reach(), 0);
}

#[test]
fn the_budget_editor_reads_cumulative_limits_and_refuses_huge_numbers() {
    let fields = |a: &str, b: &str, c: &str, d: &str| {
        [a.to_string(), b.to_string(), c.to_string(), d.to_string()]
    };
    let change = parse_budget(&fields("", "900", "", "40"), None).unwrap();
    assert_eq!(change.set.token_cumulative, Some(900));
    assert!(change.set.dollar_cumulative_micros.is_some());
    let err = parse_budget(&fields("99999999999999999999999", "", "", ""), None).unwrap_err();
    assert!(err.contains("too large"), "{err}");
}

#[test]
fn a_lookup_feed_belongs_to_no_action() {
    let feed = ActionFeed::Resolved {
        suffix: "abc123".into(),
        found: Ok((Vec::new(), false)),
    };
    assert_eq!(feed.id(), None);
    let failed = ActionFeed::Failed {
        id: 3,
        refused: Refused::new("x", "y"),
    };
    assert_eq!(failed.id(), Some(3));
    assert_eq!(
        Target::Selector("env=prod".into()).words(),
        "every Run matching env=prod"
    );
}
