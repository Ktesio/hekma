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

// Cites int-ryzd95#ac3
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

// Cites int-ryzd95#ac1
// Cites int-ryzd95#ac2
// Cites int-ryzd95#ac3
#[test]
fn the_gate_accepts_a_run_whose_calls_reach_the_proxy_by_key_or_lease_only() {
    let store = store();
    // Nothing reaches the proxy: the verbs that start parking or refusing
    // calls are refused, naming why; a release and a reroute off only clear
    // what is stored, so they are never refused for it.
    let bare = no_wire_run(&store, "run_BARE", None, ControlDepth::Announced);
    for verb in [
        DispositionVerb::Hold,
        DispositionVerb::Reject,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    ] {
        let err = apply(&store, &bare, &verb, "operator", "t").unwrap_err();
        let text = err.to_string();
        assert!(
            matches!(err, RunError::VerbUnavailable { .. })
                && text.contains("no wire path")
                && text.contains("no Lease")
                && text.contains("no active Run Key")
                && text.contains("nor do those of any Run beneath it"),
            "{text}"
        );
    }
    for verb in [DispositionVerb::Release, DispositionVerb::Reroute(None)] {
        assert!(!act(&store, &bare, verb).0.changed);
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
    assert!(
        text.contains("no active Run Key") && text.contains("its Run Key was revoked"),
        "{text}"
    );
}

// Cites int-ryzd95#ac8
#[test]
fn a_hold_is_released_after_the_run_key_that_reached_the_proxy_is_gone() {
    // The key can go away while the Run stays open and held (`run
    // revoke-keys`, a key seen in a URL, an agent that crashed): calls
    // parked before stay parked, so the Operator must still be able to
    // release (and clear a reroute) though nothing reaches the proxy now.
    let store = store();
    let run = no_wire_run(&store, "run_KEYED", None, ControlDepth::Announced);
    run_key_for(&store, &run);
    act(&store, &run, DispositionVerb::Hold);
    act(
        &store,
        &run,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    );
    assert_eq!(status_of(&store, &run), RunStatus::Held);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(run.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    // Starting to park or refuse is refused now ...
    assert!(apply(&store, &run, &DispositionVerb::Reject, "operator", "t").is_err());
    // ... clearing is not.
    let (released, _) = act(&store, &run, DispositionVerb::Release);
    assert!(released.changed);
    assert_eq!(status_of(&store, &run), RunStatus::Active);
    let (off, _) = act(&store, &run, DispositionVerb::Reroute(None));
    assert!(off.changed && off.reasons.is_empty());
    // The plan says the same.
    assert!(plan(&store, &run, &DispositionVerb::Release).is_ok());
    assert!(plan(&store, &run, &DispositionVerb::Hold).is_err());
}

// Cites int-ryzd95#ac9
#[test]
fn a_run_with_no_key_of_its_own_is_held_when_a_run_beneath_it_reaches_the_proxy() {
    // A grouping Run opened without a key: holding it parks the calls of
    // the keyed Runs beneath it, so it is not refused.
    let store = store();
    let group = no_wire_run(&store, "run_GROUP", None, ControlDepth::Announced);
    let lone = no_wire_run(&store, "run_LONE", None, ControlDepth::Announced);
    let keyless = no_wire_run(&store, "run_KEYLESS", Some(&lone), ControlDepth::Announced);
    for verb in [
        DispositionVerb::Hold,
        DispositionVerb::Reject,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    ] {
        let err = apply(&store, &lone, &verb, "operator", "t").unwrap_err();
        assert!(
            err.to_string()
                .contains("nor do those of any Run beneath it"),
            "{err}"
        );
    }
    let keyed = no_wire_run(&store, "run_KEYED", Some(&group), ControlDepth::Announced);
    run_key_for(&store, &keyed);
    // Two levels down counts too.
    let middle = no_wire_run(&store, "run_MIDDLE", Some(&lone), ControlDepth::Announced);
    let deep = no_wire_run(&store, "run_DEEP", Some(&middle), ControlDepth::Announced);
    run_key_for(&store, &deep);
    assert!(act(&store, &lone, DispositionVerb::Hold).0.changed);
    act(&store, &lone, DispositionVerb::Release);
    store.execute_batch_for_test("UPDATE runs SET status = 'ended' WHERE run_id = 'run_DEEP'");
    let (held, _) = act(&store, &group, DispositionVerb::Hold);
    assert!(held.changed);
    assert_eq!(status_of(&store, &keyed), RunStatus::Held);
    act(&store, &group, DispositionVerb::Reject);
    act(
        &store,
        &group,
        DispositionVerb::Reroute(Some("openai/backup".into())),
    );
    // A release of a keyless child inside a held parent names the parent,
    // not the proxy.
    store.execute_batch_for_test("UPDATE runs SET status = 'held' WHERE run_id = 'run_KEYLESS'");
    store.execute_batch_for_test(
        "UPDATE runs SET parent_run_id = 'run_GROUP' WHERE run_id = 'run_KEYLESS'",
    );
    let text = apply(&store, &keyless, &DispositionVerb::Release, "operator", "t")
        .unwrap_err()
        .to_string();
    assert!(text.contains("parent Run `run_GROUP` is held"), "{text}");
    // An ended Run beneath does not count.
    let ended = no_wire_run(&store, "run_ENDED", Some(&lone), ControlDepth::Announced);
    run_key_for(&store, &ended);
    store.execute_batch_for_test("UPDATE runs SET status = 'ended' WHERE run_id = 'run_ENDED'");
    assert!(apply(&store, &lone, &DispositionVerb::Hold, "operator", "t").is_err());
}

// Cites int-ryzd95#ac3
#[test]
fn the_refusal_says_which_of_the_cases_it_is_and_the_way_out() {
    let store = store();
    let text = |run: &RunId| {
        apply(&store, run, &DispositionVerb::Hold, "operator", "t")
            .unwrap_err()
            .to_string()
    };
    let never = no_wire_run(&store, "run_NEVER", None, ControlDepth::Announced);
    let said = text(&never);
    assert!(
        said.contains("opened without a Run Key") && said.contains("--print-key"),
        "{said}"
    );
    assert!(!said.contains("adapter"), "{said}");
    let telemetry = no_wire_run(&store, "run_TEL", None, ControlDepth::Observed);
    let said = text(&telemetry);
    assert!(
        said.contains("known only from its telemetry") && said.contains("observed Run"),
        "{said}"
    );
    // An endpoint announce whose key was revoked is not "telemetry only".
    let announced = no_wire_run(&store, "run_ANN", None, ControlDepth::Observed);
    run_key_for(&store, &announced);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(announced.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let said = text(&announced);
    assert!(
        said.contains("its Run Key was revoked") && !said.contains("telemetry"),
        "{said}"
    );
    assert!(
        said.contains("only a heartbeat") && !said.contains("no Lease"),
        "{said}"
    );
}

// Cites int-ryzd95#ac3
#[test]
fn the_plan_checks_a_reroute_target_as_the_act_does() {
    let store = store();
    let run = wire_run(&store);
    let bad = plan(
        &store,
        &run,
        &DispositionVerb::Reroute(Some("openai/nope".into())),
    );
    assert!(matches!(bad, Err(RunError::Invalid { .. })), "{bad:?}");
    assert!(plan(
        &store,
        &run,
        &DispositionVerb::Reroute(Some("openai/backup".into()))
    )
    .is_ok());
    assert!(plan(&store, &run, &DispositionVerb::Reroute(None)).is_ok());
}

// Cites int-ryzd95#ac1
#[test]
fn a_verb_on_a_run_with_no_wire_path_says_what_it_acts_on() {
    let store = store();
    let run = no_wire_run(&store, "run_KEYED", None, ControlDepth::Supervised);
    run_key_for(&store, &run);
    let (held, _) = act(&store, &run, DispositionVerb::Hold);
    let said = held.qualifier.expect("qualified");
    assert!(
        said.contains("calls made through the metering proxy with its Run Key")
            && said.contains("straight to a provider"),
        "{said}"
    );
    // A Run with a wire path needs none.
    let wired = wire_run(&store);
    assert!(act(&store, &wired, DispositionVerb::Hold)
        .0
        .qualifier
        .is_none());
    // A release where nothing reaches the proxy now says so.
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(run.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let (released, _) = act(&store, &run, DispositionVerb::Release);
    let said = released.qualifier.expect("said");
    assert!(
        said.contains("reaches the metering proxy by no wire path")
            && said.contains("release")
            && said.contains("is refused")
            && !said.contains("let through"),
        "{said}"
    );
}

// Cites int-ryzd95#ac3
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

// Cites int-ryzd95#ac4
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

// Cites int-ryzd95#ac3
// Cites int-ryzd95#ac4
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
        plan(&store, &bare, &DispositionVerb::Hold)
            .unwrap()
            .0
            .run_id,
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

// Cites int-ryzd95#ac3
#[test]
fn the_way_out_a_refusal_names_fits_the_run() {
    let store = store();
    let said = |run: &RunId| {
        apply(&store, run, &DispositionVerb::Hold, "operator", "t")
            .unwrap_err()
            .to_string()
    };
    // An agent's own Run: its launch issues the key, not `run open`.
    let owner = no_wire_run(&store, "run_OWNER", None, ControlDepth::Supervised);
    store.execute_batch_for_test("UPDATE runs SET process_owner = 1 WHERE run_id = 'run_OWNER'");
    let text = said(&owner);
    assert!(
        text.contains("hold it once the agent has a Run Key again")
            && !text.contains("--print-key"),
        "{text}"
    );
    store.execute_batch_for_test(
        "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) \
         VALUES ('scribe', 'mock', 'running', '/h', 't', 't'); \
         UPDATE runs SET instance_id = (SELECT id FROM agent_instances WHERE name = 'scribe') \
         WHERE run_id = 'run_OWNER'",
    );
    let text = said(&owner);
    assert!(text.contains("`hekma agent pause scribe`"), "{text}");
    // The way out names the verb typed, and a reject suggests a stop.
    // Cites int-epmfjm#ac2
    for (verb, once, instead) in [
        (
            DispositionVerb::Reject,
            "reject it once",
            "stop the agent instead (`hekma agent stop scribe`)",
        ),
        (
            DispositionVerb::Reroute(Some("openai/backup".to_string())),
            "reroute it once",
            "`hekma agent pause scribe`",
        ),
    ] {
        let text = apply(&store, &owner, &verb, "operator", "t")
            .unwrap_err()
            .to_string();
        assert!(
            text.contains(once) && text.contains(instead) && !text.contains("hold it once"),
            "{text}"
        );
    }
    // Any other Run: open it with a key.
    let other = no_wire_run(&store, "run_OTHER", None, ControlDepth::Announced);
    let text = said(&other);
    assert!(text.contains("hekma run open --print-key"), "{text}");
    assert!(text.contains("no Lease"), "{text}");
    // An observed Run holds a Lease, its telemetry's: never "no Lease".
    // Cites int-epmfjm#ac1
    let observed = no_wire_run(&store, "run_SEEN", None, ControlDepth::Observed);
    store.execute_batch_for_test(
        "UPDATE runs SET lease_expires_at = '2099-01-01T00:00:00Z' WHERE run_id = 'run_SEEN'",
    );
    let text = said(&observed);
    assert!(
        text.contains("only a heartbeat") && !text.contains("no Lease"),
        "{text}"
    );
}

// Cites int-ryzd95#ac1
#[test]
fn the_plan_carries_the_qualifier_the_act_would() {
    let store = store();
    let keyed = no_wire_run(&store, "run_KEYED", None, ControlDepth::Announced);
    run_key_for(&store, &keyed);
    let (_, qualifier) = plan(&store, &keyed, &DispositionVerb::Hold).unwrap();
    assert!(qualifier.is_some_and(|said| said.contains("straight to a provider")));
    let wired = wire_run(&store);
    assert!(plan(&store, &wired, &DispositionVerb::Hold)
        .unwrap()
        .1
        .is_none());
}

// Cites int-6cv5ce#ac1
// Cites int-6cv5ce#ac2
#[test]
fn a_release_where_nothing_reaches_the_proxy_says_what_the_run_holds() {
    let store = store();
    let qualifier = |run: &RunId, verb: DispositionVerb| {
        apply(&store, run, &verb, "operator", "t")
            .unwrap()
            .0
            .qualifier
            .unwrap()
    };
    // A telemetry Run: observed, a Lease (a heartbeat), never a Run Key.
    let telemetry = no_wire_run(&store, "run_TEL", None, ControlDepth::Observed);
    store
        .set_run_lease(&telemetry, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    for verb in [DispositionVerb::Release, DispositionVerb::Reroute(None)] {
        let said = qualifier(&telemetry, verb);
        assert!(
            said.contains("only a heartbeat") && !said.contains("Lease or active Run Key now"),
            "{said}"
        );
        assert!(
            said.contains("This Run never held a Run Key")
                && said.contains("no call of its own is parked there")
                && !said.contains("was made with a Run Key since revoked"),
            "{said}"
        );
    }
    // An endpoint announce whose Run Key was revoked: its own key, and a
    // Lease that is a heartbeat.
    let announced = no_wire_run(&store, "run_ANN", None, ControlDepth::Observed);
    store
        .set_run_lease(&announced, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    run_key_for(&store, &announced);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(announced.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let said = qualifier(&announced, DispositionVerb::Release);
    assert!(
        said.contains("only a heartbeat")
            && said.contains("was made with a Run Key since revoked")
            && !said.contains("never held"),
        "{said}"
    );
    // A Run opened without a Run Key: no Lease either, and no key of its own.
    let bare = no_wire_run(&store, "run_BARE", None, ControlDepth::Announced);
    let said = qualifier(&bare, DispositionVerb::Release);
    assert!(
        said.contains("no wire path, Lease or active Run Key now")
            && said.contains("This Run never held a Run Key")
            && !said.contains("was made with a Run Key since revoked"),
        "{said}"
    );
    // A Run whose own key was revoked keeps the revoked-key sentence.
    let revoked = no_wire_run(&store, "run_REV", None, ControlDepth::Announced);
    run_key_for(&store, &revoked);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(revoked.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let said = qualifier(&revoked, DispositionVerb::Release);
    assert!(
        said.contains("no wire path, Lease or active Run Key now")
            && said.contains("was made with a Run Key since revoked")
            && said.contains("is refused"),
        "{said}"
    );
}

/// A Run whose own Run Key was revoked, with no wire path: a `release` or a
/// `reroute --off` on it reaches the qualifier's revoked-key sentence.
fn revoked_key_run(store: &SqliteStore, name: &str, parent: Option<&RunId>) -> RunId {
    let run = no_wire_run(store, name, parent, ControlDepth::Announced);
    run_key_for(store, &run);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(run.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    run
}

/// A process-owning Run of `instance` that is `held` (its agent is paused).
fn paused_agent_run(store: &SqliteStore, name: &str, instance: &str) -> RunId {
    store.execute_batch_for_test(&format!(
        "INSERT OR IGNORE INTO agent_instances (name, kind, state, agent_home, created_at, \
         updated_at) VALUES ('{instance}', 'mock', 'running', '/h', 't', 't')"
    ));
    let run_id = RunId::from_wire(name);
    store
        .insert_run(&crate::ports::NewRun {
            record: RunRecord {
                run_id: run_id.clone(),
                control_depth: ControlDepth::Supervised,
                wire_path: false,
                status: RunStatus::Held,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some(instance.into()),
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
    run_id
}

const NO_HOLD: &str = "no Operator hold or agent pause stands on it or above it, so none parks \
                       calls made later with a new Run Key";
const HELD_TOO: &str = "calls made later with a new Run Key are held too, by ";

// Cites int-jf9y6t#ac1
#[test]
fn a_revoked_key_run_is_told_its_new_run_key_calls_are_held_while_a_hold_stands() {
    let store = store();
    let acted = |run: &RunId, verb: DispositionVerb| {
        apply(&store, run, &verb, "operator", "t")
            .unwrap()
            .0
            .qualifier
            .unwrap()
    };
    let planned = |run: &RunId, verb: &DispositionVerb| plan(&store, run, verb).unwrap().1.unwrap();
    let hold = |run: &RunId| {
        store
            .put_disposition(run, "hold", None, "operator", "t")
            .unwrap();
    };

    // No hold anywhere: no hold parks them. It claims nothing of a budget
    // `pause`, which a release's `still_parked` words.
    let free = revoked_key_run(&store, "run_FREE", None);
    for verb in [DispositionVerb::Release, DispositionVerb::Reroute(None)] {
        assert!(planned(&free, &verb).ends_with(NO_HOLD), "{verb:?}");
        assert!(acted(&free, verb).ends_with(NO_HOLD));
    }

    // A hold on the Run itself: a `reroute --off` leaves it standing, so the
    // plan and the act both say the calls are held too and name the release.
    let own = revoked_key_run(&store, "run_OWN", None);
    hold(&own);
    let said = planned(&own, &DispositionVerb::Reroute(None));
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the hold on this Run (lifted by `hekma release run_OWN`)"
        )),
        "{said}"
    );
    assert_eq!(acted(&own, DispositionVerb::Reroute(None)), said);
    // A `release` deletes that hold: after it nothing holds the Run, and the
    // plan says what will stand AFTER, as the act does.
    assert!(planned(&own, &DispositionVerb::Release).ends_with(NO_HOLD));
    assert!(acted(&own, DispositionVerb::Release).ends_with(NO_HOLD));

    // A hold on a Run above: a `release` of this Run leaves it standing.
    let parent = no_wire_run(&store, "run_PARENT", None, ControlDepth::Announced);
    hold(&parent);
    let child = revoked_key_run(&store, "run_CHILD", Some(&parent));
    for verb in [DispositionVerb::Release, DispositionVerb::Reroute(None)] {
        let said = planned(&child, &verb);
        assert!(
            said.ends_with(&format!(
                "{HELD_TOO}the hold on Run `run_PARENT` above it (lifted by `hekma release \
                 run_PARENT`)"
            )),
            "{said}"
        );
        assert_eq!(acted(&child, verb), said);
    }
    // Holds on this Run and on every Run above: each is named with its own
    // way out, and a `release` names only those it leaves.
    let top = no_wire_run(&store, "run_TOP", None, ControlDepth::Announced);
    hold(&top);
    let middle = no_wire_run(&store, "run_MID", Some(&top), ControlDepth::Announced);
    hold(&middle);
    let leaf = revoked_key_run(&store, "run_LEAF", Some(&middle));
    hold(&leaf);
    let said = planned(&leaf, &DispositionVerb::Reroute(None));
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the hold on this Run (lifted by `hekma release run_LEAF`), the hold on \
             Run `run_MID` above it (lifted by `hekma release run_MID`) and the hold on Run \
             `run_TOP` above it (lifted by `hekma release run_TOP`)"
        )),
        "{said}"
    );
    let said = planned(&leaf, &DispositionVerb::Release);
    assert!(
        !said.contains("this Run (lifted")
            && said.contains("`hekma release run_MID`")
            && said.contains("`hekma release run_TOP`"),
        "{said}"
    );
}

// Cites int-jf9y6t#ac1
#[test]
fn a_paused_agent_above_a_revoked_key_run_is_named_with_its_resume() {
    let store = store();
    let planned = |run: &RunId| {
        plan(&store, run, &DispositionVerb::Release)
            .unwrap()
            .1
            .unwrap()
    };
    // The agent's own Run is paused and also held by the Operator: the
    // resume does not lift the hold, so both are named.
    let agent = paused_agent_run(&store, "run_AGENT", "coder");
    let child = revoked_key_run(&store, "run_KID", Some(&agent));
    let said = planned(&child);
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the pause of the agent that hosts Run `run_AGENT` above it (lifted by \
             `hekma agent resume coder`)"
        )),
        "{said}"
    );
    store
        .put_disposition(&agent, "hold", None, "operator", "t")
        .unwrap();
    let said = planned(&child);
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the hold on Run `run_AGENT` above it (lifted by `hekma release \
             run_AGENT`) and the pause of the agent that hosts Run `run_AGENT` above it \
             (lifted by `hekma agent resume coder`)"
        )),
        "{said}"
    );
    // A Run whose chain does not reach the agent's Run but carries its
    // instance is parked by the pause as well (the proxy reads the owner).
    let inside = revoked_key_run(&store, "run_INSIDE", None);
    store.execute_batch_for_test(
        "UPDATE runs SET instance_id = (SELECT id FROM agent_instances WHERE name = 'coder') \
         WHERE run_id = 'run_INSIDE'",
    );
    let said = planned(&inside);
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the pause of the agent that hosts it (lifted by `hekma agent resume \
             coder`)"
        )),
        "{said}"
    );
    // The paused agent's own Run, its key revoked, names its own pause.
    let own = paused_agent_run(&store, "run_SELF", "writer");
    run_key_for(&store, &own);
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(own.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let said = planned(&own);
    assert!(
        said.ends_with(&format!(
            "{HELD_TOO}the pause of the agent that hosts this Run (lifted by `hekma agent \
             resume writer`)"
        )),
        "{said}"
    );
}

// Cites int-jf9y6t#ac2
#[test]
fn a_reroute_off_says_which_run_above_still_reroutes_the_run() {
    let store = store();
    let parent = no_wire_run(&store, "run_PARENT", None, ControlDepth::Announced);
    store
        .put_disposition(&parent, "reroute", Some("openai/backup"), "operator", "t")
        .unwrap();
    // A wire child (no qualifier of its own) and a keyless child alike.
    let wire = child_of(&store, "run_WIRE", &parent, RunStatus::Active);
    let keyless = no_wire_run(
        &store,
        "run_KEYLESS",
        Some(&parent),
        ControlDepth::Announced,
    );
    let note = "Run `run_PARENT` is set to send them to `openai/backup` (`hekma reroute run_PARENT --off` \
                clears that)";
    for run in [&wire, &keyless] {
        let planned = plan(&store, run, &DispositionVerb::Reroute(None))
            .unwrap()
            .1
            .unwrap();
        assert!(planned.contains(note), "{planned}");
        let acted = apply(
            &store,
            run,
            &DispositionVerb::Reroute(None),
            "operator",
            "t",
        )
        .unwrap()
        .0;
        assert!(!acted.changed);
        assert_eq!(acted.qualifier.as_deref(), Some(planned.as_str()));
        // Another verb says nothing of it.
        let released = plan(&store, run, &DispositionVerb::Release).unwrap().1;
        assert!(released.is_none_or(|said| !said.contains("is set to send its calls")));
    }
    // The Run's own reroute is cleared, and the one above is still named.
    store
        .put_disposition(&wire, "reroute", Some("openai/same"), "operator", "t")
        .unwrap();
    let outcome = apply(
        &store,
        &wire,
        &DispositionVerb::Reroute(None),
        "operator",
        "t",
    )
    .unwrap()
    .0;
    assert!(outcome.changed);
    assert!(outcome.qualifier.unwrap().contains(note));
    // The parent itself has none above it.
    let outcome = apply(
        &store,
        &parent,
        &DispositionVerb::Reroute(None),
        "operator",
        "t",
    )
    .unwrap()
    .0;
    assert!(outcome.changed);
    assert!(!outcome
        .qualifier
        .unwrap()
        .contains("is set to send its calls"));
}

// Cites int-jf9y6t#ac1
#[test]
fn the_qualifier_read_a_set_repeats_refuses_an_ended_run() {
    let store = store();
    let run = revoked_key_run(&store, "run_CLOSED", None);
    let said = planned_qualifier(&store, &run, &DispositionVerb::Release).unwrap();
    assert!(said.is_some_and(|said| said.ends_with(NO_HOLD)));
    // Another client closes it before the set re-words its row: nothing is
    // said of an ended Run (Runs are never deleted), so the caller keeps its
    // own act's qualifier.
    let mut record = store.run_record(&run).unwrap().unwrap();
    record.status = RunStatus::Ended;
    record.ended_at = Some("t".into());
    store.save_run(&record).unwrap();
    assert!(matches!(
        planned_qualifier(&store, &run, &DispositionVerb::Release),
        Err(RunError::RunEnded { .. })
    ));
    assert!(matches!(
        planned_qualifier(
            &store,
            &RunId::from_wire("run_NONE"),
            &DispositionVerb::Release
        ),
        Err(RunError::NotFound { .. })
    ));
}

// Cites int-q6gcv0#ac1
// Cites int-q6gcv0#ac2
#[test]
fn a_lifecycle_verb_names_the_hold_family_only_for_a_run_that_reaches_the_proxy() {
    let store = store();
    let said = |run: &RunId, verb: RunLifecycleVerb| {
        let record = store.run_record(run).unwrap().unwrap();
        lifecycle_target(&store, verb, &record)
            .unwrap_err()
            .to_string()
    };
    let keyed = no_wire_run(&store, "run_KEYED", None, ControlDepth::Announced);
    run_key_for(&store, &keyed);
    let bare = no_wire_run(&store, "run_BARE", None, ControlDepth::Announced);
    let seen = no_wire_run(&store, "run_SEEN", None, ControlDepth::Observed);
    // An observed Run's Lease is its telemetry's heartbeat, not a way in.
    store
        .set_run_lease(&seen, Some("2999-01-01T00:00:00Z"), None)
        .unwrap();
    for verb in RunLifecycleVerb::ALL {
        let text = said(&keyed, verb);
        assert!(
            text.contains("hekma hold run_KEYED")
                || text.contains("hekma release run_KEYED")
                || text.contains("hekma reject run_KEYED"),
            "{text}"
        );
        assert!(!text.contains("none of its model calls"), "{text}");
        for run in [&bare, &seen] {
            let text = said(run, verb);
            assert!(text.contains("nothing to hold or refuse"), "{text}");
            assert!(!text.contains("hekma hold"), "{text}");
        }
    }
    // A Run with no key of its own is held for a keyed Run beneath it.
    let group = no_wire_run(&store, "run_GROUP", None, ControlDepth::Announced);
    let beneath = no_wire_run(&store, "run_BENEATH", Some(&group), ControlDepth::Announced);
    assert!(said(&group, RunLifecycleVerb::Pause).contains("nothing to hold or refuse"));
    run_key_for(&store, &beneath);
    let text = said(&group, RunLifecycleVerb::Pause);
    assert!(
        text.contains("hekma hold run_GROUP") && text.contains("Run Key of a Run beneath it"),
        "{text}"
    );
    // An observed Run that an endpoint announce gave a Run Key can be held,
    // so the refusal names the hold family there too.
    run_key_for(&store, &seen);
    assert!(said(&seen, RunLifecycleVerb::Pause).contains("hekma hold run_SEEN"));
    // A Run whose key was revoked reaches nothing: the first reason again.
    store
        .set_token_state(
            &crate::domain::credential::TokenHash::of(keyed.as_str()),
            crate::domain::credential::TokenState::Revoked,
            "t",
            "operator",
        )
        .unwrap();
    let text = said(&keyed, RunLifecycleVerb::Stop);
    assert!(text.contains("nothing to hold or refuse"), "{text}");
}
