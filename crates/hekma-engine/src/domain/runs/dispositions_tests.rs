//! The disposition verbs' tables (story 23-4): the gate, the status flips,
//! each verb clearing only its own reason, and the reroute rules.

use super::*;
use crate::domain::runs::wire::{ensure_wire_run, Ensured, WireIdentity};
use crate::domain::runs::{ControlDepth, RunEventKind};
use crate::store::proxy_sqlite::{BindingRow, RouteRow};

fn store() -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store
        .put_binding(&BindingRow {
            name: "openai".into(),
            prefix: "/openai".into(),
            upstream: "https://api.openai.com/v1".into(),
            custodied_key: None,
            labels: vec![("team".into(), "core".into())],
            created_at: "t".into(),
            updated_at: "t".into(),
            identity_headers: None,
        })
        .unwrap();
    for (route, upstream, key) in [
        ("backup", "https://backup.example.com/v1", None),
        ("same", "https://api.openai.com", None),
        ("keyed", "https://other.example.com", Some("secret:OTHER")),
    ] {
        store
            .put_binding_route(
                "openai",
                &RouteRow {
                    route: route.into(),
                    upstream: upstream.into(),
                    custodied_key: key.map(str::to_string),
                    created_at: "t".into(),
                },
            )
            .unwrap();
    }
    store
}

fn wire_run(store: &SqliteStore) -> RunId {
    match ensure_wire_run(
        store,
        &WireIdentity::Binding {
            binding: "openai".into(),
            labels: vec![("team".into(), "core".into())],
        },
        RunId::mint(),
        "t",
    )
    .unwrap()
    .0
    {
        Ensured::Run(run) => run,
        other => panic!("{other:?}"),
    }
}

fn act(
    store: &SqliteStore,
    run: &RunId,
    verb: DispositionVerb,
) -> (DispositionOutcome, RunChanges) {
    apply(store, run, &verb, "operator", "2026-11-14T00:00:00Z").unwrap()
}

#[test]
fn hold_and_release_flip_the_status_and_each_verb_clears_only_its_own_reason() {
    let store = store();
    let run = wire_run(&store);
    let (held, changes) = act(&store, &run, DispositionVerb::Hold);
    assert!(held.changed);
    assert_eq!(held.reasons, vec!["hold".to_string()]);
    let kinds: Vec<RunEventKind> = changes.events.iter().map(|e| e.change).collect();
    assert_eq!(
        kinds,
        vec![
            RunEventKind::StatusChanged,
            RunEventKind::DispositionChanged
        ]
    );
    assert_eq!(
        store.run_record(&run).unwrap().unwrap().status,
        RunStatus::Held
    );
    // Holding again changes nothing.
    let (again, quiet) = act(&store, &run, DispositionVerb::Hold);
    assert!(!again.changed && quiet.events.is_empty());
    // Reroute and reject stand beside it; release clears only the hold.
    act(
        &store,
        &run,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    );
    act(&store, &run, DispositionVerb::Reject);
    let (released, _) = act(&store, &run, DispositionVerb::Release);
    assert!(released.changed);
    assert_eq!(
        released.reasons,
        vec!["reject".to_string(), "reroute openai/backup".to_string()]
    );
    assert_eq!(
        store.run_record(&run).unwrap().unwrap().status,
        RunStatus::Active
    );
    let (off, _) = act(&store, &run, DispositionVerb::Reroute(None));
    assert_eq!(off.reasons, vec!["reject".to_string()]);
    // Releasing with no hold changes nothing.
    assert!(!act(&store, &run, DispositionVerb::Release).0.changed);
    // The snapshot entry carries the reasons.
    let extras = store.entry_extras(&run).unwrap();
    assert!(extras.disposition.verb_reject && !extras.disposition.verb_hold);
}

/// A child of `parent` with a wire path, in `status` (a child opened under
/// a held parent starts `held`, with no hold of its own).
fn child_of(store: &SqliteStore, name: &str, parent: &RunId, status: RunStatus) -> RunId {
    let run_id = RunId::from_wire(name);
    store
        .insert_run(&crate::ports::NewRun {
            record: RunRecord {
                run_id: run_id.clone(),
                control_depth: ControlDepth::Announced,
                wire_path: true,
                status,
                anomalies: Vec::new(),
                parent_run_id: Some(parent.clone()),
                instance: None,
                process_owner: false,
                end_cause: None,
                created_at: "t".into(),
                updated_at: "t".into(),
                ended_at: None,
            },
            labels: Vec::new(),
            limits: crate::domain::runs::RunLimits::default(),
            identity: None,
        })
        .unwrap();
    run_id
}

fn status_of(store: &SqliteStore, run: &RunId) -> RunStatus {
    store.run_record(run).unwrap().unwrap().status
}

#[test]
fn releasing_a_wire_child_held_by_a_held_ancestor_is_refused_naming_it_and_the_verb() {
    // A child opened under a held parent is `held` with no `hold` reason of
    // its own: the release has nothing to delete, and used to answer success
    // ("releases its model calls") while the Run stayed held. It is refused
    // as a child with no wire path is, naming the ancestor that holds it and
    // the verb that was asked (`release`, not `resume`).
    let store = store();
    let top = wire_run(&store);
    act(&store, &top, DispositionVerb::Hold);
    assert_eq!(status_of(&store, &top), RunStatus::Held);
    let child = child_of(&store, "run_KID", &top, RunStatus::Held);
    let err = apply(&store, &child, &DispositionVerb::Release, "operator", "t").unwrap_err();
    assert_eq!(err.code(), "verb-unavailable", "{err}");
    let text = err.to_string();
    assert!(
        text.starts_with("`release` on Run `run_KID`")
            && text.contains(&format!(
                "parent Run `{}` is held (parent-paused)",
                top.as_str()
            )),
        "{text}"
    );
    assert_eq!(
        status_of(&store, &child),
        RunStatus::Held,
        "nothing changed"
    );
    // Two levels down, with the middle Run not held, the held ancestor is
    // still named, as an ancestor.
    let middle = child_of(&store, "run_MID", &top, RunStatus::Active);
    let leaf = child_of(&store, "run_LEAF", &middle, RunStatus::Held);
    let text = apply(&store, &leaf, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(
        text.contains(&format!("ancestor Run `{}`", top.as_str())),
        "{text}"
    );
    // The Operator's own hold on the child is released, as before, but the
    // child stays `held`: its parent still holds it. A second release is
    // refused naming the parent; once the parent is released the child is
    // `active`, and a release with nothing to release is the quiet no-op.
    act(&store, &child, DispositionVerb::Hold);
    let (released, _) = act(&store, &child, DispositionVerb::Release);
    assert!(released.changed);
    assert_eq!(status_of(&store, &child), RunStatus::Held, "top holds it");
    let text = apply(&store, &child, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(
        text.contains(&format!("parent Run `{}`", top.as_str())),
        "{text}"
    );
    act(&store, &top, DispositionVerb::Release);
    assert_eq!(status_of(&store, &child), RunStatus::Active);
    assert!(!act(&store, &child, DispositionVerb::Release).0.changed);
}

#[test]
fn releasing_a_held_parent_releases_the_children_opened_under_it() {
    // The Operator holds P, a child is opened under it (so it starts
    // `held`), then P is released: the release cascades as an agent's
    // resume does, so the child is `active` again (`parent-resumed`), not
    // left `held` with nothing above holding it.
    let store = store();
    let top = wire_run(&store);
    act(&store, &top, DispositionVerb::Hold);
    let child = child_of(&store, "run_KID", &top, RunStatus::Held);
    let (_, changes) = act(&store, &top, DispositionVerb::Release);
    assert_eq!(status_of(&store, &top), RunStatus::Active);
    assert_eq!(status_of(&store, &child), RunStatus::Active);
    let freed = changes
        .events
        .iter()
        .find(|event| event.run_id == child)
        .unwrap();
    assert_eq!(freed.change, RunEventKind::StatusChanged);
    assert_eq!(freed.cause.as_deref(), Some("parent-resumed"));
    // Once active, releasing it is the quiet no-op.
    let (again, quiet) = act(&store, &child, DispositionVerb::Release);
    assert!(!again.changed && quiet.events.is_empty());
}

#[test]
fn the_refusal_names_the_ancestor_that_really_holds_not_one_held_by_the_cascade() {
    // A supervised agent G is paused; the cascade holds its hint child P and
    // P's child C (`parent-paused`), none with a hold of its own. Releasing C
    // must name G, the paused process, with the agent's resume as the
    // remedy: P is held only by the cascade and could not be released either.
    let store = store();
    store.execute_batch_for_test(
        "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) \
         VALUES ('coder', 'mock', 'running', '/h', 't', 't')",
    );
    let owner = RunId::from_wire("run_G");
    store
        .insert_run(&crate::ports::NewRun {
            record: RunRecord {
                run_id: owner.clone(),
                control_depth: ControlDepth::Supervised,
                wire_path: true,
                status: RunStatus::Held,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some("coder".into()),
                process_owner: true,
                end_cause: None,
                created_at: "t".into(),
                updated_at: "t".into(),
                ended_at: None,
            },
            labels: Vec::new(),
            limits: crate::domain::runs::RunLimits::default(),
            identity: None,
        })
        .unwrap();
    let middle = child_of(&store, "run_P", &owner, RunStatus::Held);
    let leaf = child_of(&store, "run_C", &middle, RunStatus::Held);
    let text = apply(&store, &leaf, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(
        text.contains("ancestor Run `run_G` is paused")
            && text.contains("hekma agent resume coder")
            && !text.contains("run_P"),
        "{text}"
    );
    assert_eq!(status_of(&store, &leaf), RunStatus::Held, "nothing changed");
    // The middle Run is refused naming the same owner, as its own parent.
    let text = apply(&store, &middle, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(text.contains("parent Run `run_G` is paused"), "{text}");
}

#[test]
fn a_child_under_a_run_held_by_nothing_releases_for_real_whatever_that_run_status() {
    // P was opened under a hold that has since been released: it is still
    // `held`, with no hold of its own and nothing above it holding. C under P
    // is held too, but no ancestor really holds it: the release moves it.
    let store = store();
    let top = wire_run(&store);
    let middle = child_of(&store, "run_P", &top, RunStatus::Held);
    let leaf = child_of(&store, "run_C", &middle, RunStatus::Held);
    let (outcome, changes) = act(&store, &leaf, DispositionVerb::Release);
    assert!(outcome.changed);
    assert_eq!(status_of(&store, &leaf), RunStatus::Active);
    let kinds: Vec<RunEventKind> = changes.events.iter().map(|e| e.change).collect();
    assert_eq!(kinds, vec![RunEventKind::StatusChanged]);
    // An ancestor with a hold of its own is named again: P is held for real.
    let other = child_of(&store, "run_D", &middle, RunStatus::Held);
    act(&store, &middle, DispositionVerb::Hold);
    let text = apply(&store, &other, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(
        text.contains("parent Run `run_P` is held") && text.contains("hekma release run_P"),
        "{text}"
    );
}

// Cites int-n64eqj#ac3
#[test]
fn the_gate_refuses_observed_no_wire_ended_and_unknown_runs() {
    let store = store();
    let run = wire_run(&store);
    let mut record = store.run_record(&run).unwrap().unwrap();
    record.control_depth = ControlDepth::Observed;
    record.wire_path = false;
    store.save_run(&record).unwrap();
    let refused = apply(&store, &run, &DispositionVerb::Hold, "operator", "t").unwrap_err();
    assert!(matches!(refused, RunError::VerbUnavailable { .. }));
    assert!(refused.to_string().contains("hold"));
    record.control_depth = ControlDepth::Supervised;
    store.save_run(&record).unwrap();
    let refused = apply(&store, &run, &DispositionVerb::Reject, "operator", "t").unwrap_err();
    assert!(matches!(
        refused,
        RunError::VerbUnavailable { reason, .. }
            if reason.contains("no wire path") && reason.contains("no active Run Key")
    ));
    record.status = RunStatus::Ended;
    record.ended_at = Some("t".into());
    store.save_run(&record).unwrap();
    assert!(matches!(
        apply(&store, &run, &DispositionVerb::Hold, "operator", "t"),
        Err(RunError::RunEnded { .. })
    ));
    assert!(matches!(
        apply(
            &store,
            &RunId::from_wire("run_NONE"),
            &DispositionVerb::Hold,
            "operator",
            "t"
        ),
        Err(RunError::NotFound { .. })
    ));
    assert_eq!(DispositionVerb::Release.as_str(), "release");
}

#[test]
fn a_reroute_needs_a_route_and_never_takes_a_held_key_off_its_origin() {
    let store = store();
    let run = wire_run(&store);
    // An unknown route, and a malformed reference.
    for bad in ["openai/nope", "nobinding"] {
        assert!(matches!(
            apply(
                &store,
                &run,
                &DispositionVerb::Reroute(Some(bad.into())),
                "operator",
                "t"
            ),
            Err(RunError::Invalid { .. })
        ));
    }
    // With custody pinned to api.openai.com: another origin is refused, the
    // same origin is fine, and a route with its own key is fine.
    store
        .set_run_custody(
            &run,
            Some(crate::ports::RunCustodyRow {
                state: "on".into(),
                reason: "held".into(),
                origin: Some("https://api.openai.com".into()),
                key_ref: Some("secret:OPENAI".into()),
            }),
        )
        .unwrap();
    let refused = apply(
        &store,
        &run,
        &DispositionVerb::Reroute(Some("openai/backup".into())),
        "operator",
        "t",
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("https://api.openai.com"),
        "{refused}"
    );
    for ok in ["openai/same", "openai/keyed"] {
        let (outcome, _) = act(&store, &run, DispositionVerb::Reroute(Some(ok.into())));
        assert!(outcome.reasons.iter().any(|r| r.ends_with(ok)));
    }
    // Re-setting the same route changes nothing; the target resolves.
    assert!(
        !act(
            &store,
            &run,
            DispositionVerb::Reroute(Some("openai/keyed".into()))
        )
        .0
        .changed
    );
    let target = store
        .entry_extras(&run)
        .unwrap()
        .disposition
        .reroute
        .unwrap();
    assert_eq!(target.custodied_key.as_deref(), Some("secret:OTHER"));
}

/// A Run with no wire path (a self-reported agent's own Run or a child of
/// one), in `depth`, holding nothing that reaches the proxy yet.
fn no_wire_run(
    store: &SqliteStore,
    name: &str,
    parent: Option<&RunId>,
    depth: ControlDepth,
) -> RunId {
    let run_id = RunId::from_wire(name);
    store
        .insert_run(&crate::ports::NewRun {
            record: RunRecord {
                run_id: run_id.clone(),
                control_depth: depth,
                wire_path: false,
                status: RunStatus::Active,
                anomalies: Vec::new(),
                parent_run_id: parent.cloned(),
                instance: None,
                process_owner: false,
                end_cause: None,
                created_at: "t".into(),
                updated_at: "t".into(),
                ended_at: None,
            },
            labels: Vec::new(),
            limits: crate::domain::runs::RunLimits::default(),
            identity: None,
        })
        .unwrap();
    run_id
}

/// An active Run Key for `run_id`.
fn run_key_for(store: &SqliteStore, run_id: &RunId) {
    let hash = crate::domain::credential::TokenHash::of(run_id.as_str());
    store
        .insert_token(&crate::ports::TokenRow {
            hash,
            token_id: hash.token_id(),
            class: crate::domain::credential::TokenClass::RunKey,
            run_id: run_id.clone(),
            launch_generation: None,
            paired_hash: None,
            issued_by_hash: None,
            custody_eligible: false,
            state: crate::domain::credential::TokenState::Active,
            issued_at: "t".into(),
            revoked_at: None,
            revoke_cause: None,
        })
        .unwrap();
}

// Cites int-n64eqj#ac1
// Cites int-n64eqj#ac2
// Cites int-n64eqj#ac3
#[test]
fn the_gate_accepts_a_run_whose_calls_reach_the_proxy_by_key_or_lease_only() {
    let store = store();
    let verbs = || {
        [
            DispositionVerb::Hold,
            DispositionVerb::Release,
            DispositionVerb::Reject,
            DispositionVerb::Reroute(Some("openai/backup".into())),
            DispositionVerb::Reroute(None),
        ]
    };
    // Nothing reaches the proxy: every verb is refused, naming why.
    let bare = no_wire_run(&store, "run_BARE", None, ControlDepth::Announced);
    for verb in verbs() {
        let err = apply(&store, &bare, &verb, "operator", "t").unwrap_err();
        let text = err.to_string();
        assert!(
            matches!(err, RunError::VerbUnavailable { .. })
                && text.contains("no wire path")
                && text.contains("no Lease")
                && text.contains("no active Run Key"),
            "{text}"
        );
    }
    // Its Run Key reaches it: every verb is accepted (a child of a
    // self-reported agent, `announced (no wire)`).
    run_key_for(&store, &bare);
    let (held, _) = act(&store, &bare, DispositionVerb::Hold);
    assert!(held.changed && held.reasons == vec!["hold".to_string()]);
    assert_eq!(status_of(&store, &bare), RunStatus::Held);
    let (released, _) = act(&store, &bare, DispositionVerb::Release);
    assert!(released.changed && released.reasons.is_empty());
    assert_eq!(status_of(&store, &bare), RunStatus::Active);
    act(&store, &bare, DispositionVerb::Reject);
    let (rerouted, _) = act(
        &store,
        &bare,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    );
    assert_eq!(
        rerouted.reasons,
        vec!["reject".to_string(), "reroute openai/backup".to_string()]
    );
    // A Lease alone reaches it too (an announced Run between Run Keys).
    let leased = no_wire_run(&store, "run_LEASED", None, ControlDepth::Announced);
    store
        .set_run_lease(&leased, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    assert!(act(&store, &leased, DispositionVerb::Hold).0.changed);
    // The revoked Run Key stops reaching it.
    let revoked = no_wire_run(&store, "run_REVOKED", None, ControlDepth::Supervised);
    run_key_for(&store, &revoked);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(revoked.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let text = apply(&store, &revoked, &DispositionVerb::Hold, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(text.contains("no active Run Key"), "{text}");
}

// Cites int-n64eqj#ac3
#[test]
fn an_observed_run_is_held_only_by_a_run_key_never_by_its_telemetry_lease() {
    let store = store();
    // A telemetry Run: observed, a Lease, no Run Key. Its calls never pass
    // through the proxy, so a hold would park nothing and say nothing.
    let telemetry = no_wire_run(&store, "run_TEL", None, ControlDepth::Observed);
    store
        .set_run_lease(&telemetry, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    let err = apply(&store, &telemetry, &DispositionVerb::Hold, "operator", "t").unwrap_err();
    assert!(
        matches!(&err, RunError::VerbUnavailable { depth, .. } if depth == "observed"),
        "{err}"
    );
    assert!(err.to_string().contains("observed Run"), "{err}");
    // An endpoint-announced Run before its first call: observed, a Lease and
    // a Run Key. Its first call can be the one parked, so it may be held.
    let announced = no_wire_run(&store, "run_ANN", None, ControlDepth::Observed);
    store
        .set_run_lease(&announced, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    run_key_for(&store, &announced);
    assert!(act(&store, &announced, DispositionVerb::Hold).0.changed);
    assert!(act(&store, &announced, DispositionVerb::Release).0.changed);
}

// Cites int-n64eqj#ac4
#[test]
fn a_key_only_child_inside_a_held_parent_is_refused_naming_it_and_its_own_hold_releases() {
    let store = store();
    let top = no_wire_run(&store, "run_TOP", None, ControlDepth::Announced);
    run_key_for(&store, &top);
    act(&store, &top, DispositionVerb::Hold);
    // A key-only child opened under the held parent starts `held` with no
    // hold of its own: release names the parent, not the proxy.
    let child = no_wire_run(&store, "run_KID", Some(&top), ControlDepth::Announced);
    run_key_for(&store, &child);
    store.execute_batch_for_test("UPDATE runs SET status = 'held' WHERE run_id = 'run_KID'");
    let text = apply(&store, &child, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(
        text.contains(&format!("parent Run `{}` is held", top.as_str()))
            && text.contains("hekma release run_TOP"),
        "{text}"
    );
    act(&store, &top, DispositionVerb::Release);
    assert_eq!(status_of(&store, &child), RunStatus::Active);
}

// Cites int-n64eqj#ac3
// Cites int-n64eqj#ac4
#[test]
fn the_plan_answers_what_the_act_would_without_writing() {
    let store = store();
    let missing = plan(
        &store,
        &RunId::from_wire("run_NONE"),
        &DispositionVerb::Hold,
    );
    assert!(matches!(missing, Err(RunError::NotFound { .. })));
    // Nothing reaches the proxy: the act's refusal, and nothing written.
    let bare = no_wire_run(&store, "run_BARE", None, ControlDepth::Announced);
    let refused = plan(&store, &bare, &DispositionVerb::Reject).unwrap_err();
    assert!(
        matches!(&refused, RunError::VerbUnavailable { verb, .. } if verb == "reject"),
        "{refused}"
    );
    // A Run Key reaches it: the plan is the Run's row, and writes nothing.
    run_key_for(&store, &bare);
    assert_eq!(
        plan(&store, &bare, &DispositionVerb::Hold).unwrap().run_id,
        bare
    );
    assert!(store.run_dispositions(&bare).unwrap().is_empty());
    // A child held only by the Run above it: a release is planned refused,
    // naming that Run; its own hold plans as a release.
    let top = no_wire_run(&store, "run_TOP", None, ControlDepth::Announced);
    run_key_for(&store, &top);
    act(&store, &top, DispositionVerb::Hold);
    let kid = no_wire_run(&store, "run_KID", Some(&top), ControlDepth::Announced);
    run_key_for(&store, &kid);
    store.execute_batch_for_test("UPDATE runs SET status = 'held' WHERE run_id = 'run_KID'");
    let refused = plan(&store, &kid, &DispositionVerb::Release).unwrap_err();
    assert!(
        refused.to_string().contains("hekma release run_TOP"),
        "{refused}"
    );
    act(&store, &kid, DispositionVerb::Hold);
    assert!(plan(&store, &kid, &DispositionVerb::Release).is_ok());
}
