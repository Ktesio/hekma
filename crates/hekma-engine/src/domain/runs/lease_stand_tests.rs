//! The sweep never takes a Run whose calls are paused or held: a hold or a
//! `pause` set by an Operator or by a budget stays until someone lifts it.
//! One test per way the sweep used to lift one on its own, then the lifts.

use super::*;
use crate::domain::runs::dispositions::{apply, DispositionVerb};
use crate::domain::runs::ops::{self, RunFate};
use crate::domain::runs::ControlDepth;
use crate::domain::{
    BreachAction, BreachDimension, BreachScope, InstanceName, LatchKey, LifecycleState,
};
use crate::ports::{NewRun, RunStore as _};
use crate::store::SqliteStore;

/// Hours before [`NOW`]: past both windows.
const LONG_AGO: &str = "2026-12-03T06:00:00Z";
/// The sweep's clock.
const NOW: &str = "2026-12-03T12:00:00Z";

fn unix(at: &str) -> u64 {
    crate::time::parse_rfc3339(at).unwrap().0
}

fn store() -> SqliteStore {
    let store = SqliteStore::open_in_memory().unwrap();
    store.execute_batch_for_test(
        "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) \
         VALUES ('coder', 'mock', 'running', '/h', 't', 't')",
    );
    store
}

/// A Run idle since [`LONG_AGO`]: a supervised agent's own Run when
/// `owner`, else a wire Run (a binding's Run, a split, a hint child).
fn run(
    store: &SqliteStore,
    id: &str,
    parent: Option<&str>,
    status: RunStatus,
    owner: bool,
) -> RunId {
    let run_id = RunId::from_wire(id);
    store
        .insert_run(&NewRun {
            record: RunRecord {
                run_id: run_id.clone(),
                control_depth: if owner {
                    ControlDepth::Supervised
                } else {
                    ControlDepth::Wire
                },
                wire_path: true,
                status,
                anomalies: if status == RunStatus::Silent {
                    vec![Anomaly::GoingSilent]
                } else {
                    Vec::new()
                },
                parent_run_id: parent.map(RunId::from_wire),
                instance: (owner || parent.is_some_and(|p| p.starts_with("own")))
                    .then(|| "coder".to_string()),
                process_owner: owner,
                end_cause: None,
                created_at: LONG_AGO.to_string(),
                updated_at: LONG_AGO.to_string(),
                ended_at: None,
            },
            labels: Vec::new(),
            limits: crate::domain::runs::RunLimits::default(),
            identity: None,
        })
        .unwrap();
    store.touch_run_activity(&run_id, LONG_AGO).unwrap();
    run_id
}

/// An `observed` Run with no wire path beneath `parent`, idle since
/// [`LONG_AGO`]: an endpoint-announced Run before its first call closes
/// once it holds a Lease or a Run Key, otherwise one that can never reach
/// the proxy.
fn observed_child(store: &SqliteStore, id: &str, parent: &str) -> RunId {
    let run_id = run(store, id, Some(parent), RunStatus::Active, false);
    let mut row = store.run_record(&run_id).unwrap().unwrap();
    row.control_depth = ControlDepth::Observed;
    row.wire_path = false;
    store.save_run(&row).unwrap();
    run_id
}

/// Give `run_id` an active Run Key, as an endpoint announce does.
fn run_key(store: &SqliteStore, run_id: &RunId) {
    store
        .insert_token(&crate::ports::TokenRow {
            hash: crate::domain::credential::TokenHash::of(run_id.as_str()),
            token_id: "abcdefabcdef".to_string(),
            class: crate::domain::credential::TokenClass::RunKey,
            run_id: run_id.clone(),
            launch_generation: None,
            paired_hash: None,
            issued_by_hash: None,
            custody_eligible: false,
            state: crate::domain::credential::TokenState::Active,
            issued_at: LONG_AGO.to_string(),
            revoked_at: None,
            revoke_cause: None,
        })
        .unwrap();
}

fn status_of(store: &SqliteStore, id: &RunId) -> RunStatus {
    store.run_record(id).unwrap().unwrap().status
}

/// End `run_id` alone, leaving the Runs beneath it open: what a store an
/// earlier version wrote can hold (a Run's end now ends them, dec-b2xk8t).
fn ended_by_an_earlier_version(store: &SqliteStore, run_id: &RunId) {
    let mut ended = store.run_record(run_id).unwrap().unwrap();
    ended.status = RunStatus::Ended;
    ended.end_cause = Some("closed".to_string());
    ended.ended_at = Some(LONG_AGO.to_string());
    store.save_run(&ended).unwrap();
}

fn sweep_at(store: &SqliteStore, at: &str) -> ops::RunChanges {
    sweep(store, &LeaseOptions::default(), SweepScope::Wire, unix(at)).unwrap()
}

fn pause_latch() -> LatchKey {
    LatchKey::new(BreachDimension::Tokens, BreachScope::PerRun)
}

#[test]
fn a_breach_latched_under_pause_keeps_its_run_and_the_runs_beneath_it_from_the_sweep() {
    // A wire Run's per-run budget breached under `pause`: its calls are
    // parked and it stays `active`. Its client gave up hours ago. The sweep
    // used to silence it after the idle window and end it after the silent
    // window, keys revoked, so the identity's next call opened a fresh Run
    // with a fresh budget: the pause lifted with no one deciding it.
    let store = store();
    let paused = run(&store, "run_PAUSED", None, RunStatus::Active, false);
    let child = run(
        &store,
        "run_CHILD",
        Some("run_PAUSED"),
        RunStatus::Active,
        false,
    );
    let quiet = run(
        &store,
        "run_QUIET",
        Some("run_PAUSED"),
        RunStatus::Silent,
        false,
    );
    let free = run(&store, "run_FREE", None, RunStatus::Active, false);
    store
        .latch(&paused, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &paused), RunStatus::Active, "paused");
    assert_eq!(status_of(&store, &child), RunStatus::Active, "under it");
    assert_eq!(
        status_of(&store, &quiet),
        RunStatus::Silent,
        "a silent Run under a pause is not ended"
    );
    assert_eq!(status_of(&store, &free), RunStatus::Silent, "the control");
    // A latch under another action parks nothing: `warn` leaves the Run to
    // the sweep (and `block`/`stop` refuse its calls, they do not park
    // them).
    let warned = run(&store, "run_WARNED", None, RunStatus::Active, false);
    store
        .latch(&warned, pause_latch(), BreachAction::Warn, LONG_AGO)
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &warned), RunStatus::Silent);
}

#[test]
fn a_process_owners_own_pause_latch_parks_its_agents_calls_so_the_sweep_spares_them() {
    // Cites int-n2jn9c#ac3.
    // A budget `pause` latched on the agent's own Run parks the calls of
    // every Run inside the agent, whether or not the process could be
    // paused (ruled 2026-12-07), so none of them is swept, even one beneath
    // an ended Run; once the latch lifts they get a fresh idle window.
    let store = store();
    let (owner, child, grandchild) = agent_with_grandchild(&store);
    let hint = run(&store, "run_HINT", Some("own_A"), RunStatus::Active, false);
    ended_by_an_earlier_version(&store, &child);
    store
        .latch(&owner, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    let parked = store.parked_runs().unwrap();
    assert!(
        parked.contains(&hint) && parked.contains(&grandchild),
        "{parked:?}"
    );
    assert!(sweep_children_at(&store, NOW).events.is_empty());
    let lifted = parked_under_agent(&store, &owner).unwrap();
    assert!(
        lifted.contains(&hint) && lifted.contains(&grandchild),
        "{lifted:?}"
    );
    store
        .unlatch(&owner, pause_latch(), BreachAction::Pause)
        .unwrap();
    restart_idle(&store, &lifted, NOW).unwrap();
    for id in [&hint, &grandchild] {
        assert_eq!(store.run_lease(id).unwrap().1.as_deref(), Some(NOW), "{id}");
    }
    sweep_children_at(&store, "2026-12-03T12:15:01Z");
    assert_eq!(status_of(&store, &grandchild), RunStatus::Silent);
}

#[test]
fn an_operators_resume_lifts_a_process_owners_own_pause() {
    // Cites int-n2jn9c#ac3.
    // The budget's `pause` paused the agent and an Operator resumed it:
    // that lifted the pause. Its wire child is swept as usual, and the
    // published entry (what a host adopting the agent reads) parks nothing
    // while the latch stays on record.
    let store = store();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    let child = run(&store, "run_HINT", Some("own_A"), RunStatus::Active, false);
    store
        .latch(&owner, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    assert!(store.resume_pause_latches(&owner).unwrap());
    assert!(store.parked_runs().unwrap().is_empty());
    let entry = ops::refreshed_entry(&store, &owner).unwrap().unwrap();
    assert_eq!(entry.disposition.breach_pause, 0);
    assert_ne!(entry.disposition.breach_latched, 0);
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &child), RunStatus::Silent);
}

#[test]
fn a_resume_does_not_lift_a_pause_that_never_paused_the_agent() {
    // Cites int-n2jn9c#ac3.
    let store = store();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    let child = run(&store, "run_HINT", Some("own_A"), RunStatus::Active, false);
    store
        .latch(&owner, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    store.mark_unpaused(&owner, pause_latch()).unwrap();
    assert!(!store.resume_pause_latches(&owner).unwrap());
    assert!(store.parked_runs().unwrap().contains(&child));
    let entry = ops::refreshed_entry(&store, &owner).unwrap().unwrap();
    assert_ne!(entry.disposition.breach_pause, 0);
    assert_eq!(
        entry.disposition.breach_pause_unpaused,
        entry.disposition.breach_pause
    );
    // A raise or clear removes the latch, and what became of it with it.
    store
        .unlatch(&owner, pause_latch(), BreachAction::Pause)
        .unwrap();
    assert!(store.pause_outcomes(&owner).unwrap().is_empty());
}

#[test]
fn a_lifted_pause_is_never_marked_as_one_that_could_not_pause() {
    // Cites int-n2jn9c#ac3.
    let store = store();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    store
        .latch(&owner, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    store.resume_pause_latches(&owner).unwrap();
    store.mark_unpaused(&owner, pause_latch()).unwrap();
    assert_eq!(
        store.pause_outcomes(&owner).unwrap(),
        vec![(pause_latch(), crate::ports::PauseOutcome::Resumed)]
    );
}

#[test]
fn the_sweep_reads_an_operator_hold_on_an_ancestor_not_only_the_runs_own_status() {
    // A hold reason on a Run applies to every Run beneath it, whatever
    // their status says.
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let middle = run(&store, "run_MID", Some("run_TOP"), RunStatus::Active, false);
    let leaf = run(
        &store,
        "run_LEAF",
        Some("run_MID"),
        RunStatus::Silent,
        false,
    );
    store
        .put_disposition(&top, "hold", None, "operator", LONG_AGO)
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &middle), RunStatus::Active);
    assert_eq!(status_of(&store, &leaf), RunStatus::Silent, "not ended");
    // Once nothing above holds them, they are swept again.
    store.delete_disposition(&top, "hold").unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &middle), RunStatus::Silent);
    assert_eq!(status_of(&store, &leaf), RunStatus::Ended);
}

#[test]
fn an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them() {
    // `hekma hold` on a Run set only that Run `held`; its existing wire
    // children kept `active` (their calls parked by the hold) and were
    // swept: silenced, then ended with their keys revoked.
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let child = run(&store, "run_KID", Some("run_TOP"), RunStatus::Active, false);
    let quiet = run(
        &store,
        "run_QUIET",
        Some("run_TOP"),
        RunStatus::Silent,
        false,
    );
    let grandchild = run(
        &store,
        "run_GRAND",
        Some("run_KID"),
        RunStatus::Active,
        false,
    );
    // An endpoint-announced Run: `observed` with no wire path until its
    // first call closes, but it holds a Lease, so its calls reach the proxy
    // and the hold parks them: it is held like the others.
    let observed = observed_child(&store, "run_OBS", "run_TOP");
    store
        .set_run_lease(&observed, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    // A Run that can never reach the proxy (no wire path, no Lease, no Run
    // Key): the hold parks nothing of it, so it keeps its status.
    let unreachable = observed_child(&store, "run_UNREACHABLE", "run_TOP");
    let (_, changes) = apply(&store, &top, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    for id in [&top, &child, &quiet, &grandchild, &observed] {
        assert_eq!(status_of(&store, id), RunStatus::Held, "{id}");
    }
    assert_eq!(status_of(&store, &unreachable), RunStatus::Active);
    let cascaded: Vec<_> = changes
        .events
        .iter()
        .filter(|event| event.run_id != top)
        .collect();
    assert_eq!(cascaded.len(), 4, "{cascaded:?}");
    assert!(cascaded
        .iter()
        .all(|event| event.cause.as_deref() == Some("parent-paused")));
    assert!(
        store
            .run_record(&quiet)
            .unwrap()
            .unwrap()
            .anomalies
            .is_empty(),
        "a held Run keeps no going-silent"
    );
    sweep_at(&store, NOW);
    for id in [&top, &child, &quiet, &grandchild, &observed] {
        assert_eq!(status_of(&store, id), RunStatus::Held, "{id}: spared");
    }

    // The release, hours later, frees all four, each from a fresh idle
    // window: the next sweep does not silence them at once.
    let (_, changes) = apply(&store, &top, &DispositionVerb::Release, "operator", NOW).unwrap();
    for id in [&top, &child, &quiet, &grandchild] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
        assert_eq!(
            store.run_lease(id).unwrap().1.as_deref(),
            Some(NOW),
            "{id}: the idle window starts again at the release"
        );
    }
    assert!(changes
        .events
        .iter()
        .filter(|event| event.run_id != top)
        .all(|event| event.cause.as_deref() == Some("parent-resumed")));
    // The observed Run's Lease lapsed while its calls waited: it gets one
    // Lease term (60 seconds) from the release; the unreachable Run was
    // never parked and is not touched.
    assert_eq!(status_of(&store, &observed), RunStatus::Active);
    assert_eq!(
        store.run_lease(&observed).unwrap(),
        (
            Some("2026-12-03T12:01:00Z".to_string()),
            Some(NOW.to_string())
        )
    );
    assert_eq!(
        store.run_lease(&unreachable).unwrap().1.as_deref(),
        Some(LONG_AGO)
    );
    // Only the observed Run moves at 12:14: its Lease term ran out with no
    // heartbeat after the release.
    let after = sweep_at(&store, "2026-12-03T12:14:00Z");
    let moved: Vec<&RunId> = after.events.iter().map(|event| &event.run_id).collect();
    assert_eq!(moved, vec![&observed]);
    sweep_at(&store, "2026-12-03T12:15:01Z");
    assert_eq!(status_of(&store, &child), RunStatus::Silent);
}

#[test]
fn a_release_leaves_held_what_something_else_still_holds() {
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let mine = run(
        &store,
        "run_MINE",
        Some("run_TOP"),
        RunStatus::Active,
        false,
    );
    let under = run(
        &store,
        "run_UNDER",
        Some("run_MINE"),
        RunStatus::Active,
        false,
    );
    let latched = run(
        &store,
        "run_LATCHED",
        Some("run_TOP"),
        RunStatus::Active,
        false,
    );
    apply(&store, &top, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    // A hold of its own on `mine`, and a `pause` latch on `latched`.
    apply(&store, &mine, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    store
        .latch(&latched, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    apply(&store, &top, &DispositionVerb::Release, "operator", NOW).unwrap();
    assert_eq!(status_of(&store, &top), RunStatus::Active);
    assert_eq!(status_of(&store, &mine), RunStatus::Held, "its own hold");
    assert_eq!(status_of(&store, &under), RunStatus::Held, "held above");
    // A `pause` latch parks calls without holding the status: the Run comes
    // back `active`, and the sweep still leaves it alone.
    assert_eq!(status_of(&store, &latched), RunStatus::Active);
    sweep_at(&store, "2026-12-03T14:00:00Z");
    assert_eq!(status_of(&store, &latched), RunStatus::Active);
    // Releasing a Run whose ancestor is still held leaves it held too.
    apply(&store, &top, &DispositionVerb::Hold, "operator", NOW).unwrap();
    apply(&store, &mine, &DispositionVerb::Release, "operator", NOW).unwrap();
    assert_eq!(status_of(&store, &mine), RunStatus::Held, "top holds it");
}

#[test]
fn pausing_an_agent_holds_its_silent_children_so_the_sweep_does_not_end_them() {
    // A child already `silent` when its agent was paused stayed `silent`
    // (the pause cascade moved only `active` children), and the silent
    // window ended it while the agent was paused.
    let store = store();
    let agent = InstanceName::new("coder").unwrap();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    let quiet = run(&store, "run_QUIET", Some("own_A"), RunStatus::Silent, false);
    let busy = run(&store, "run_BUSY", Some("own_A"), RunStatus::Active, false);
    let mine = run(&store, "run_MINE", Some("own_A"), RunStatus::Active, false);
    apply(&store, &mine, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    let paused = ops::project_transition(
        &store,
        &agent,
        LifecycleState::Paused,
        RunFate::Terminal,
        "pause",
        LONG_AGO,
    )
    .unwrap();
    assert_eq!(status_of(&store, &owner), RunStatus::Held);
    assert_eq!(status_of(&store, &quiet), RunStatus::Held);
    assert!(paused
        .events
        .iter()
        .any(|event| event.run_id == quiet && event.cause.as_deref() == Some("parent-paused")));
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &quiet), RunStatus::Held, "not ended");

    // The resume frees the children from a fresh idle window, except the
    // one an Operator holds.
    ops::project_transition(
        &store,
        &agent,
        LifecycleState::Running,
        RunFate::Terminal,
        "resume",
        NOW,
    )
    .unwrap();
    for id in [&quiet, &busy] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
        assert_eq!(store.run_lease(id).unwrap().1.as_deref(), Some(NOW), "{id}");
    }
    assert_eq!(status_of(&store, &mine), RunStatus::Held, "its own hold");
    assert!(sweep_at(&store, "2026-12-03T12:14:00Z").events.is_empty());
}

#[test]
fn parked_runs_at_the_old_end_of_the_index_never_crowd_out_the_batch() {
    // The sweep reads at most a batch per pass, oldest activity first. A
    // full batch of parked Runs idle longer than a free one must not starve
    // it: the read asks for the batch plus the parked count.
    let store = store();
    let paused = run(&store, "run_PAUSED", None, RunStatus::Active, false);
    store
        .latch(&paused, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    let older = "2026-12-03T05:00:00Z";
    store.touch_run_activity(&paused, older).unwrap();
    for n in 0..SWEEP_BATCH {
        let id = run(
            &store,
            &format!("run_P{n:04}"),
            Some("run_PAUSED"),
            RunStatus::Active,
            false,
        );
        store.touch_run_activity(&id, older).unwrap();
    }
    // Sorted after every parked id, and idle for less long.
    let free = run(&store, "run_ZFREE", None, RunStatus::Active, false);
    let changes = sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &free), RunStatus::Silent);
    assert_eq!(changes.events.len(), 1, "only the free Run moved");
    // A held Run with a Lease that lapsed is spared by the Lease pass too.
    let leased = run(
        &store,
        "run_LEASED",
        Some("run_PAUSED"),
        RunStatus::Active,
        false,
    );
    store
        .set_run_lease(&leased, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &leased), RunStatus::Active);
}

#[test]
fn a_held_run_that_ends_ends_the_runs_it_held_beneath_it() {
    // Cites int-rd9ajj#ac1
    // Hold A, so its wire child B is `held` by the cascade, and hold C on
    // its own, then A ends (its client closes it): B and C end with it,
    // whatever held them, and there is nothing left to release or sweep.
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let kid = run(&store, "run_KID", Some("run_TOP"), RunStatus::Active, false);
    let mine = run(
        &store,
        "run_MINE",
        Some("run_TOP"),
        RunStatus::Active,
        false,
    );
    apply(&store, &top, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    apply(&store, &mine, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    assert_eq!(status_of(&store, &kid), RunStatus::Held);
    let changes = ops::close(&store, &top, NOW).unwrap();
    assert_eq!(status_of(&store, &top), RunStatus::Ended);
    for id in [&kid, &mine] {
        assert_ended_once(&store, &changes, id, "parent-ended");
    }
    assert!(matches!(
        apply(&store, &mine, &DispositionVerb::Release, "operator", NOW),
        Err(crate::domain::runs::RunError::RunEnded { .. })
    ));
    assert!(sweep_at(&store, "2026-12-03T20:00:00Z").events.is_empty());
}

#[test]
fn a_held_child_left_under_an_ended_hold_releases_for_real() {
    // A store written before this change can hold a child `held` under an
    // ended Run whose hold row remains: the release is no longer refused
    // naming the ended Run.
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let kid = run(&store, "run_KID", Some("run_TOP"), RunStatus::Held, false);
    store
        .put_disposition(&top, "hold", None, "operator", LONG_AGO)
        .unwrap();
    let mut ended = store.run_record(&top).unwrap().unwrap();
    ended.status = RunStatus::Ended;
    ended.ended_at = Some(LONG_AGO.to_string());
    store.save_run(&ended).unwrap();
    let (outcome, _) = apply(&store, &kid, &DispositionVerb::Release, "operator", NOW).unwrap();
    assert!(outcome.changed);
    assert_eq!(status_of(&store, &kid), RunStatus::Active);
}

#[test]
fn a_pause_latched_run_that_ends_ends_the_runs_it_parked() {
    // Cites int-rd9ajj#ac1
    // A's breach latched under `pause` parks B's calls (B stays `active`);
    // A ends, and B ends with it.
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let kid = run(&store, "run_KID", Some("run_TOP"), RunStatus::Active, false);
    store
        .latch(&top, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &kid), RunStatus::Active, "parked");
    let changes = ops::close(&store, &top, NOW).unwrap();
    assert_ended_once(&store, &changes, &kid, "parent-ended");
    assert!(store.parked_runs().unwrap().is_empty());
    assert!(sweep_at(&store, "2026-12-03T20:00:00Z").events.is_empty());
}

#[test]
fn a_lease_that_lapsed_while_parked_is_renewed_for_one_term_at_the_lift() {
    // An announced Run holds a Lease. While its calls were held the client
    // could not renew it, so it lapsed; at the release it gets one Lease
    // term from the release, not an instant `silent` at the next tick. A
    // Lease still live at the lift is left as it is.
    let store = store();
    store.set_lease_term(90);
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let lapsed = run(
        &store,
        "run_LAPSED",
        Some("run_TOP"),
        RunStatus::Active,
        false,
    );
    let live = run(
        &store,
        "run_LIVE",
        Some("run_TOP"),
        RunStatus::Active,
        false,
    );
    store
        .set_run_lease(&lapsed, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    store
        .set_run_lease(&live, Some("2026-12-03T12:30:00Z"), Some(LONG_AGO))
        .unwrap();
    apply(&store, &top, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    sweep_at(&store, NOW);
    apply(&store, &top, &DispositionVerb::Release, "operator", NOW).unwrap();
    assert_eq!(
        store.run_lease(&lapsed).unwrap(),
        (
            Some("2026-12-03T12:01:30Z".to_string()),
            Some(NOW.to_string())
        )
    );
    assert_eq!(
        store.run_lease(&live).unwrap(),
        (
            Some("2026-12-03T12:30:00Z".to_string()),
            Some(NOW.to_string())
        )
    );
    assert!(sweep_at(&store, "2026-12-03T12:01:00Z").events.is_empty());
    sweep_at(&store, "2026-12-03T12:01:31Z");
    assert_eq!(status_of(&store, &lapsed), RunStatus::Silent);
    assert_eq!(status_of(&store, &live), RunStatus::Active);
}

#[test]
fn a_child_opened_under_a_running_agent_an_operator_holds_starts_held() {
    // The hold is on a supervised agent's own Run, which keeps its status
    // (its process runs); a wire child created beneath it starts `held`.
    let store = store();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    store
        .put_disposition(&owner, "hold", None, "operator", LONG_AGO)
        .unwrap();
    let (ensured, _) = crate::domain::runs::wire::ensure_wire_run(
        &store,
        &crate::domain::runs::wire::WireIdentity::Child {
            parent: owner.clone(),
            external: "job-1".to_string(),
            caller_labels: Vec::new(),
        },
        RunId::from_wire("run_HINT"),
        NOW,
    )
    .unwrap();
    assert!(matches!(
        ensured,
        crate::domain::runs::wire::Ensured::Run(_)
    ));
    assert_eq!(
        status_of(&store, &RunId::from_wire("run_HINT")),
        RunStatus::Held
    );
}

#[test]
fn an_endpoint_announced_child_whose_first_call_is_parked_is_not_swept() {
    // An endpoint announce creates an `observed` Run with no wire path, a
    // 60-second Lease and a Run Key; it becomes `announced` only when its
    // first call CLOSES. If that first call is parked (its parent's breach
    // latched under `pause`), the Lease lapses while the call waits: the
    // sweep must not silence it and end it, revoking the key the waiting
    // call carries. Likewise with only the Run Key (the Lease dropped).
    let store = store();
    let parent = run(&store, "run_PARENT", None, RunStatus::Active, false);
    store
        .latch(&parent, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    let leased = observed_child(&store, "run_LEASED", "run_PARENT");
    store
        .set_run_lease(&leased, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    run_key(&store, &leased);
    let keyed = observed_child(&store, "run_KEYED", "run_PARENT");
    run_key(&store, &keyed);
    let parked = store.parked_runs().unwrap();
    assert!(
        parked.contains(&leased) && parked.contains(&keyed),
        "{parked:?}"
    );
    for at in [NOW, "2026-12-03T20:00:00Z"] {
        let changes = sweep(
            &store,
            &LeaseOptions::default(),
            SweepScope::WireAndChildren,
            unix(at),
        )
        .unwrap();
        assert!(changes.events.is_empty(), "{at}: {:?}", changes.events);
    }
    for id in [&leased, &keyed] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
    }
    // With no Lease and no Run Key, nothing of it can be parked.
    let bare = observed_child(&store, "run_BARE", "run_PARENT");
    assert!(!store.parked_runs().unwrap().contains(&bare));
    assert!(!store.reaches_proxy(&bare).unwrap());
    assert!(store.reaches_proxy(&keyed).unwrap());
    assert!(!store.reaches_proxy(&RunId::from_wire("run_NONE")).unwrap());
}

/// Host `run_id` in agent `name`, as a Run opened inside that agent is.
fn host_in(store: &SqliteStore, run_id: &RunId, name: &str) {
    store.execute_batch_for_test(&format!(
        "UPDATE runs SET instance_id = (SELECT id FROM agent_instances WHERE name = '{name}') \
         WHERE run_id = '{}'",
        run_id.as_str()
    ));
}

/// Pause (`Paused`) or resume (`Running`) agent `coder` at `at`.
fn agent_to(store: &SqliteStore, state: LifecycleState, at: &str) -> ops::RunChanges {
    let verb = if state == LifecycleState::Paused {
        "pause"
    } else {
        "resume"
    };
    ops::project_transition(
        store,
        &InstanceName::new("coder").unwrap(),
        state,
        RunFate::Terminal,
        verb,
        at,
    )
    .unwrap()
}

/// Supervised agent `coder` (`own_A`) with child `run_B` and grandchild
/// `run_C`, both inside the agent.
fn agent_with_grandchild(store: &SqliteStore) -> (RunId, RunId, RunId) {
    let owner = run(store, "own_A", None, RunStatus::Active, true);
    let child = run(store, "run_B", Some("own_A"), RunStatus::Active, false);
    let grandchild = run(store, "run_C", Some("run_B"), RunStatus::Active, false);
    host_in(store, &grandchild, "coder");
    run_key(store, &grandchild);
    (owner, child, grandchild)
}

/// Sweep with the `wire-and-children` scope at `at`.
fn sweep_children_at(store: &SqliteStore, at: &str) -> ops::RunChanges {
    sweep(
        store,
        &LeaseOptions::default(),
        SweepScope::WireAndChildren,
        unix(at),
    )
    .unwrap()
}

/// `run_C` is held by the paused agent: no sweep takes it and a release is
/// refused naming the agent.
fn assert_held_by_the_paused_agent(store: &SqliteStore, grandchild: &RunId) {
    assert_eq!(status_of(store, grandchild), RunStatus::Held);
    for at in [NOW, "2026-12-03T20:00:00Z"] {
        let changes = sweep_children_at(store, at);
        assert!(changes.events.is_empty(), "{at}: {:?}", changes.events);
        assert_eq!(status_of(store, grandchild), RunStatus::Held, "{at}");
    }
    let refused = apply(
        store,
        grandchild,
        &DispositionVerb::Release,
        "operator",
        NOW,
    )
    .expect_err("a release under a paused agent is refused")
    .to_string();
    assert!(
        refused.contains("ancestor Run `own_A` is paused")
            && refused.contains("hekma agent resume coder"),
        "{refused}"
    );
    assert_eq!(status_of(store, grandchild), RunStatus::Held);
}

#[test]
fn closing_a_run_inside_a_paused_agent_ends_the_runs_beneath_it() {
    // Cites int-rd9ajj#ac1
    let store = store();
    let (owner, child, grandchild) = agent_with_grandchild(&store);
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    let changes = ops::close(&store, &child, LONG_AGO).unwrap();
    assert_ended_once(&store, &changes, &grandchild, "parent-ended");
    assert_eq!(status_of(&store, &owner), RunStatus::Held, "the agent's");
}

#[test]
fn a_paused_agent_holds_a_grandchild_under_a_run_between_that_ended() {
    // Cites int-eyz7kc#ac1 (and the docs and gates it backs, int-eyz7kc#ac5,
    // int-eyz7kc#ac6).
    // C is open beneath an ended B inside paused agent A (state an earlier
    // version wrote): no sweep takes it, a release is refused, and the
    // agent's resume frees it.
    let store = store();
    let (_, child, grandchild) = agent_with_grandchild(&store);
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    assert_eq!(status_of(&store, &child), RunStatus::Held);
    assert_eq!(status_of(&store, &grandchild), RunStatus::Held);
    ended_by_an_earlier_version(&store, &child);
    assert_held_by_the_paused_agent(&store, &grandchild);

    // The resume frees it, from a fresh idle window.
    let resumed = agent_to(&store, LifecycleState::Running, NOW);
    assert_eq!(status_of(&store, &grandchild), RunStatus::Active);
    assert!(resumed.events.iter().any(
        |event| event.run_id == grandchild && event.cause.as_deref() == Some("parent-resumed")
    ));
    assert!(sweep_children_at(&store, "2026-12-03T12:14:00Z")
        .events
        .is_empty());
}

#[test]
fn pausing_an_agent_holds_a_grandchild_whose_parent_already_ended() {
    // Cites int-eyz7kc#ac2.
    // B ended before the pause: the pause cascade holds C, and the hold
    // walk must find the paused agent above the ended B.
    let store = store();
    let (_, child, grandchild) = agent_with_grandchild(&store);
    ended_by_an_earlier_version(&store, &child);
    assert_eq!(status_of(&store, &grandchild), RunStatus::Active);
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    assert_held_by_the_paused_agent(&store, &grandchild);
    agent_to(&store, LifecycleState::Running, NOW);
    assert_eq!(status_of(&store, &grandchild), RunStatus::Active);
}

#[test]
fn every_run_inside_a_paused_agent_stays_held_past_an_ended_run() {
    // Cites int-eyz7kc#ac3.
    // Deeper than ac1: C's own child D, inside the agent too (a child
    // copies its parent's instance), two levels below the ended B (state an
    // earlier version wrote). The
    // pause cascade holds D (it walks through ended Runs), the hold walk
    // names the agent for it, the sweep never reads it (held Runs are not
    // in the parked read, which need not walk ended history), and the
    // resume frees it from a fresh idle window.
    let store = store();
    let (owner, child, grandchild) = agent_with_grandchild(&store);
    let deeper = run(&store, "run_D", Some("run_C"), RunStatus::Active, false);
    host_in(&store, &deeper, "coder");
    ended_by_an_earlier_version(&store, &child);
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    for id in [&grandchild, &deeper] {
        assert_eq!(status_of(&store, id), RunStatus::Held, "{id}");
        let record = store.run_record(id).unwrap().unwrap();
        assert_eq!(
            crate::domain::runs::verbs::held_ancestor(&store, &record)
                .unwrap()
                .map(|ancestor| ancestor.run_id),
            Some(owner.clone()),
            "{id}"
        );
        assert!(!store.parked_runs().unwrap().contains(id), "{id}");
    }
    for at in [NOW, "2026-12-03T20:00:00Z"] {
        assert!(sweep_children_at(&store, at).events.is_empty(), "{at}");
    }
    agent_to(&store, LifecycleState::Running, NOW);
    for id in [&grandchild, &deeper] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
        assert_eq!(store.run_lease(id).unwrap().1.as_deref(), Some(NOW), "{id}");
    }
    let early = sweep_children_at(&store, "2026-12-03T12:14:00Z");
    assert!(early.events.is_empty(), "{:?}", early.events);
    sweep_children_at(&store, "2026-12-03T12:15:01Z");
    assert_eq!(status_of(&store, &deeper), RunStatus::Silent);
}

#[test]
fn stopping_a_paused_agent_ends_a_run_held_past_an_ended_run() {
    // Cites int-eyz7kc#ac8.
    // The stop cascade reaches C beneath the ended B: it ends
    // (`parent-stopped`) and its Run Key is revoked.
    let store = store();
    let (_, child, grandchild) = agent_with_grandchild(&store);
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    ended_by_an_earlier_version(&store, &child);
    assert_eq!(status_of(&store, &grandchild), RunStatus::Held);
    ops::project_transition(
        &store,
        &InstanceName::new("coder").unwrap(),
        LifecycleState::Stopped,
        RunFate::Terminal,
        "stop",
        NOW,
    )
    .unwrap();
    let ended = store.run_record(&grandchild).unwrap().unwrap();
    assert_eq!(ended.status, RunStatus::Ended);
    assert_eq!(ended.end_cause.as_deref(), Some("parent-stopped"));
    let keys = store.run_tokens(&grandchild).unwrap();
    assert!(!keys.is_empty());
    assert!(
        keys.iter()
            .all(|key| key.state == crate::domain::credential::TokenState::Revoked),
        "{keys:?}"
    );
}

#[test]
fn an_operator_hold_still_stops_at_a_run_that_ends() {
    // Cites int-eyz7kc#ac4.
    // Only an agent's pause sees through an ended Run. Closing a held Run
    // ends the Runs beneath it (dec-b2xk8t); where an earlier version left
    // one open beneath an ended Run, a hold above it does not reach it, and
    // inside a paused agent the agent's pause still does.
    let store = store();
    let (_, child, grandchild) = agent_with_grandchild(&store);
    apply(&store, &child, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    assert_eq!(status_of(&store, &grandchild), RunStatus::Held);
    ops::close(&store, &child, NOW).unwrap();
    assert_eq!(status_of(&store, &grandchild), RunStatus::Ended);

    // A hold above an ended Run does not reach the Runs beneath it.
    let top = run(&store, "run_TOP", None, RunStatus::Active, false);
    let mid = run(&store, "run_MID", Some("run_TOP"), RunStatus::Active, false);
    let low = run(&store, "run_LOW", Some("run_MID"), RunStatus::Active, false);
    store
        .put_disposition(&top, "hold", None, "operator", LONG_AGO)
        .unwrap();
    assert!(store.parked_runs().unwrap().contains(&low), "the control");
    ended_by_an_earlier_version(&store, &mid);
    let record = store.run_record(&low).unwrap().unwrap();
    assert!(crate::domain::runs::verbs::held_ancestor(&store, &record)
        .unwrap()
        .is_none());
    assert!(!store.parked_runs().unwrap().contains(&low));

    // A hold on a Run inside a paused agent that ended: the pause holds on.
    let store = self::store();
    let (_, child, grandchild) = agent_with_grandchild(&store);
    apply(&store, &child, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    agent_to(&store, LifecycleState::Paused, LONG_AGO);
    ended_by_an_earlier_version(&store, &child);
    assert_held_by_the_paused_agent(&store, &grandchild);
}

/// `run_id` ended once in `changes`, with `cause`.
fn assert_ended_once(store: &SqliteStore, changes: &ops::RunChanges, run_id: &RunId, cause: &str) {
    let record = store.run_record(run_id).unwrap().unwrap();
    assert_eq!(record.status, RunStatus::Ended, "{run_id}");
    assert_eq!(record.end_cause.as_deref(), Some(cause), "{run_id}");
    let ended = changes
        .events
        .iter()
        .filter(|event| {
            &event.run_id == run_id && event.change == crate::domain::runs::RunEventKind::Ended
        })
        .count();
    assert_eq!(ended, 1, "{run_id}: {:?}", changes.events);
}

#[test]
fn the_silent_window_ends_every_run_beneath_the_run_it_ends() {
    // Cites int-rd9ajj#ac2
    // A wire Run with a Run opened under it, a parent-hint child, an
    // announced child and a grandchild, all quiet for hours. The default
    // scope never reads the opened Run on its own: it ends only because the
    // Run above it does.
    use crate::domain::runs::announce::{announce, AnnounceClaim, AnnounceScope};
    use crate::domain::runs::wire::{ensure_wire_run, WireIdentity};
    use crate::domain::runs::{ChildRunRequest, RunParent};
    let store = store();
    let top = run(&store, "run_TOP", None, RunStatus::Silent, false);
    // Idle longest, so the end pass reads it first.
    store
        .touch_run_activity(&top, "2026-12-03T05:00:00Z")
        .unwrap();
    let open = |parent: &RunId, id: &str| {
        ops::open_child(
            &store,
            &ChildRunRequest::under(RunParent::Run(parent.clone())),
            RunId::from_wire(id),
            None,
            LONG_AGO,
        )
        .unwrap()
        .0
    };
    let opened = open(&top, "run_OPENED");
    let grandchild = open(&opened, "run_GRAND");
    let hint = RunId::from_wire("run_HINT");
    ensure_wire_run(
        &store,
        &WireIdentity::Child {
            parent: top.clone(),
            external: "hint".to_string(),
            caller_labels: Vec::new(),
        },
        hint.clone(),
        LONG_AGO,
    )
    .unwrap();
    // Already `silent` past the window too: in the end pass's own read, and
    // ended through its parent first.
    let mut quiet = store.run_record(&hint).unwrap().unwrap();
    quiet.status = RunStatus::Silent;
    store.save_run(&quiet).unwrap();
    let announced = RunId::from_wire("run_ANNOUNCED");
    announce(
        &store,
        &AnnounceClaim {
            scope: AnnounceScope::Parent(top.clone()),
            external: "kid".to_string(),
            caller_labels: Vec::new(),
            credentialed: false,
            created_by: None,
            issuer: "announce".to_string(),
            wire: true,
            telemetry: false,
        },
        announced.clone(),
        None,
        &LeaseOptions::default(),
        unix(LONG_AGO),
    )
    .unwrap();
    for id in [&opened, &grandchild, &announced] {
        run_key_of(&store, id);
    }
    let changes = sweep_at(&store, NOW);
    assert_ended_once(&store, &changes, &top, "silent-window");
    for id in [&opened, &grandchild, &hint, &announced] {
        assert_ended_once(&store, &changes, id, "parent-ended");
    }
    for id in [&opened, &grandchild, &announced] {
        let keys = store.run_tokens(id).unwrap();
        assert!(
            !keys.is_empty()
                && keys
                    .iter()
                    .all(|key| key.state == crate::domain::credential::TokenState::Revoked),
            "{id}: {keys:?}"
        );
    }
}

/// [`run_key`] with a token id of its own, for several keys in one store.
fn run_key_of(store: &SqliteStore, run_id: &RunId) {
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
            issued_at: LONG_AGO.to_string(),
            revoked_at: None,
            revoke_cause: None,
        })
        .unwrap();
}

// ---- A Run is kept while a Run beneath it is in use, held or paused ----

/// A Run opened under `parent` at `at` (`POST /v0/runs`), which is also its
/// first activity.
fn opened_at(store: &SqliteStore, parent: &RunId, id: &str, at: &str) -> RunId {
    ops::open_child(
        store,
        &crate::domain::runs::ChildRunRequest::under(crate::domain::runs::RunParent::Run(
            parent.clone(),
        )),
        RunId::from_wire(id),
        None,
        at,
    )
    .unwrap()
    .0
}

/// A call on `run_id` at `at`, as the proxy's close records it.
fn call_at(store: &SqliteStore, run_id: &RunId, at: u64) {
    note_call_activity(
        store,
        &mut ops::RunChanges::default(),
        run_id,
        &LeaseOptions::default(),
        at,
    )
    .unwrap();
}

fn stamp(at: u64) -> String {
    crate::time::format_rfc3339(at)
}

/// The causes of `run_id`'s events in `changes`.
fn causes(changes: &ops::RunChanges, run_id: &RunId) -> Vec<String> {
    changes
        .events
        .iter()
        .filter(|event| &event.run_id == run_id)
        .map(|event| event.cause.clone().unwrap_or_default())
        .collect()
}

/// A wire Run marked `silent` at [`LONG_AGO`], past both windows by [`NOW`].
fn silent_since_long_ago(store: &SqliteStore, id: &str, parent: Option<&str>) -> RunId {
    run(store, id, parent, RunStatus::Silent, false)
}

#[test]
fn a_busy_opened_child_keeps_a_quiet_announced_parent_and_a_quiet_wire_run() {
    // Cites int-rd9ajj#ac2
    // Neither parent makes a call or a heartbeat of its own: the announced
    // one's Lease lapsed hours ago, the wire one is idle. Their opened
    // children call every ten minutes for six hours.
    let store = store();
    let wire = run(&store, "run_WIRE", None, RunStatus::Active, false);
    let announced = observed_child_of_nothing(&store, "run_ANNOUNCED");
    store
        .set_run_lease(&announced, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    let kids = [
        opened_at(&store, &wire, "run_KID_W", LONG_AGO),
        opened_at(&store, &announced, "run_KID_A", LONG_AGO),
    ];
    let start = unix(LONG_AGO);
    let mut last = start;
    for step in 0..=36 {
        last = start + step * 600;
        for kid in &kids {
            call_at(&store, kid, last);
        }
        let changes = sweep(&store, &LeaseOptions::default(), SweepScope::Wire, last).unwrap();
        assert!(changes.events.is_empty(), "{step}: {:?}", changes.events);
    }
    for id in [&wire, &announced] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
    }
    // A call exactly one idle window ago still counts; a second later
    // nothing beneath is in use, so both parents go `silent`...
    let idle = LeaseOptions::default().wire_inactivity_secs;
    assert!(sweep_at(&store, &stamp(last + idle)).events.is_empty());
    sweep_at(&store, &stamp(last + idle + 1));
    for id in [&wire, &announced] {
        assert_eq!(status_of(&store, id), RunStatus::Silent, "{id}");
    }
    // ... and end, with their children.
    let window = LeaseOptions::default().silent_window_secs;
    let changes = sweep_at(&store, &stamp(last + idle + 2 + window));
    for id in [&wire, &announced] {
        assert_ended_once(&store, &changes, id, "silent-window");
    }
    for kid in &kids {
        assert_ended_once(&store, &changes, kid, "parent-ended");
    }
}

/// A top-level `observed` Run with no wire path (an endpoint announce).
fn observed_child_of_nothing(store: &SqliteStore, id: &str) -> RunId {
    let run_id = run(store, id, None, RunStatus::Active, false);
    let mut row = store.run_record(&run_id).unwrap().unwrap();
    row.control_depth = ControlDepth::Observed;
    row.wire_path = false;
    store.save_run(&row).unwrap();
    run_id
}

#[test]
fn a_held_or_budget_paused_run_beneath_keeps_every_run_above_it() {
    // Cites int-rd9ajj#ac2
    // The Runs below are idle for hours: only the hold, or the `pause`
    // latch, keeps them, and so it must keep the Runs above, whose end would
    // end them.
    let store = store();
    let over_hold = run(&store, "run_OVER_HOLD", None, RunStatus::Active, false);
    let held = opened_at(&store, &over_hold, "run_HELD", LONG_AGO);
    apply(&store, &held, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    let over_latch = silent_since_long_ago(&store, "run_OVER_LATCH", None);
    let middle = run(
        &store,
        "run_MIDDLE",
        Some("run_OVER_LATCH"),
        RunStatus::Active,
        false,
    );
    let latched = opened_at(&store, &middle, "run_LATCHED", LONG_AGO);
    store
        .latch(&latched, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    // A held Run inside an agent is found by its agent, not only with none.
    let over_agent_hold = run(&store, "run_OVER_AGENT", None, RunStatus::Active, false);
    let inside = run(
        &store,
        "run_INSIDE",
        Some("run_OVER_AGENT"),
        RunStatus::Held,
        false,
    );
    host_in(&store, &inside, "coder");

    let changes = sweep_at(&store, NOW);
    assert_eq!(causes(&changes, &over_latch), vec!["kept-by-child"]);
    for id in [&over_hold, &over_latch, &middle, &over_agent_hold] {
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
    }
    assert!(sweep_children_at(&store, "2026-12-03T20:00:00Z")
        .events
        .is_empty());
    // A deliberate end takes them whatever they are doing.
    let closed = ops::close(&store, &over_hold, NOW).unwrap();
    assert_ended_once(&store, &closed, &held, "parent-ended");
}

#[test]
fn a_silent_parent_whose_child_gets_a_call_is_active_again_and_says_no_end() {
    // Cites int-rd9ajj#ac2
    // Real times: the read surfaces ask about now.
    let store = store();
    let now = crate::time::now_unix_secs();
    let parent = silent_since_long_ago(&store, "run_PARENT", None);
    let child = opened_at(&store, &parent, "run_CHILD", LONG_AGO);
    let other = silent_since_long_ago(&store, "run_OTHER", None);
    let ends = |id: &RunId| {
        ops::view(&store, id, &LeaseOptions::default())
            .unwrap()
            .silent_ends_at
    };
    assert!(ends(&parent).is_some(), "silent with a quiet child");
    call_at(&store, &child, now);
    // Before the next sweep: no surface promises an end that will not come.
    assert_eq!(ends(&parent), None);
    assert!(ends(&other).is_some(), "the control");
    let records = [&parent, &other].map(|id| store.run_record(id).unwrap().unwrap());
    let rows = crate::domain::runs::listing::assemble(
        &store,
        records.to_vec(),
        None,
        &LeaseOptions::default(),
    )
    .unwrap();
    assert_eq!(rows[0].silent_ends_at, None);
    assert!(rows[1].silent_ends_at.is_some());

    let lease = store.run_lease(&parent).unwrap();
    let changes = sweep(&store, &LeaseOptions::default(), SweepScope::Wire, now).unwrap();
    assert_eq!(causes(&changes, &parent), vec!["kept-by-child"]);
    let revived = store.run_record(&parent).unwrap().unwrap();
    assert_eq!(revived.status, RunStatus::Active);
    assert!(revived.anomalies.is_empty(), "{:?}", revived.anomalies);
    assert_eq!(
        store.run_lease(&parent).unwrap(),
        lease,
        "no activity stamped and no Lease renewed"
    );
}

#[test]
fn a_busy_grandchild_keeps_the_whole_chain_and_a_quiet_chain_ends_in_one_pass() {
    // Cites int-rd9ajj#ac2
    let store = store();
    // The middle Run is an opened child already `silent` under
    // `wire-and-children`; only its own grandchild is busy.
    let top = silent_since_long_ago(&store, "run_TOP", None);
    let middle = silent_since_long_ago(&store, "run_MID", Some("run_TOP"));
    let leaf = opened_at(&store, &middle, "run_LEAF", LONG_AGO);
    call_at(&store, &leaf, unix(NOW) - 30);
    let changes = sweep_children_at(&store, NOW);
    for id in [&top, &middle] {
        assert_eq!(causes(&changes, id), vec!["kept-by-child"], "{id}");
        assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
    }
    // Parent and child both past the silent window, nothing busy: each ends
    // once.
    let store = self::store();
    let top = silent_since_long_ago(&store, "run_TOP", None);
    let middle = silent_since_long_ago(&store, "run_MID", Some("run_TOP"));
    let changes = sweep_children_at(&store, NOW);
    assert_ended_once(&store, &changes, &top, "silent-window");
    assert_eq!(status_of(&store, &middle), RunStatus::Ended);
    assert_eq!(causes(&changes, &middle).len(), 1, "{:?}", changes.events);
}

#[test]
fn a_nightly_job_whose_tests_call_for_hours_is_never_cut_off() {
    // Cites int-rd9ajj#ac2
    // The ruling's own case: an announced "nightly" Run with a Lease it
    // stops renewing, and "tests" opened under it calling every minute.
    use crate::domain::runs::announce::{announce, AnnounceClaim, AnnounceScope};
    for scope in SweepScope::ALL {
        let store = store();
        let job = observed_child_of_nothing(&store, "run_JOB");
        let nightly = RunId::from_wire("run_NIGHTLY");
        announce(
            &store,
            &AnnounceClaim {
                scope: AnnounceScope::Parent(job.clone()),
                external: "nightly".to_string(),
                caller_labels: Vec::new(),
                credentialed: false,
                created_by: None,
                issuer: "announce".to_string(),
                wire: true,
                telemetry: false,
            },
            nightly.clone(),
            None,
            &LeaseOptions::default(),
            unix(LONG_AGO),
        )
        .unwrap();
        let tests = opened_at(&store, &nightly, "run_TESTS", LONG_AGO);
        for minute in 0..180 {
            let at = unix(LONG_AGO) + minute * 60;
            call_at(&store, &tests, at);
            let changes = sweep(&store, &LeaseOptions::default(), scope, at + 5).unwrap();
            assert!(
                changes.events.is_empty(),
                "{scope:?} {minute}: {:?}",
                changes.events
            );
        }
        for id in [&job, &nightly, &tests] {
            assert_eq!(status_of(&store, id), RunStatus::Active, "{id}");
        }
    }
}

#[test]
fn a_kept_run_never_flaps_with_a_window_shorter_than_the_lease_term() {
    // Cites int-rd9ajj#ac2
    // Idle and silent windows of 5 seconds under a 60-second Lease. The
    // parent holds a lapsed Lease; the child's Lease is live long after its
    // last call has left the idle window.
    let options = LeaseOptions {
        lease_secs: 60,
        wire_inactivity_secs: 5,
        silent_window_secs: 5,
        sweep_interval_secs: 5,
    };
    for scope in SweepScope::ALL {
        let store = store();
        let start = unix(NOW);
        let parent = silent_since_long_ago(&store, "run_PARENT", None);
        store.set_run_lease(&parent, Some(LONG_AGO), None).unwrap();
        let child = opened_at(&store, &parent, "run_CHILD", NOW);
        store
            .set_run_lease(&child, Some(&stamp(start + 60)), Some(NOW))
            .unwrap();
        let mut events = Vec::new();
        for tick in 0..=40 {
            let changes = sweep(&store, &options, scope, start + tick * 5).unwrap();
            for id in [&parent, &child] {
                for cause in causes(&changes, id) {
                    events.push((tick * 5, id.as_str().to_string(), cause));
                }
            }
        }
        // Once revived, quiet until the child's Lease lapses; then each
        // goes `silent` once and ends once.
        let of = |id: &RunId| -> Vec<(u64, String)> {
            events
                .iter()
                .filter(|(_, run, _)| run == id.as_str())
                .map(|(at, _, cause)| (*at, cause.clone()))
                .collect()
        };
        let say = |at: u64, cause: &str| (at, cause.to_string());
        assert_eq!(
            of(&parent),
            vec![
                say(0, "kept-by-child"),
                say(65, "lease-expired"),
                say(75, "silent-window"),
            ],
            "{scope:?}"
        );
        assert_eq!(
            of(&child),
            vec![say(65, "lease-expired"), say(75, "parent-ended")],
            "{scope:?}"
        );
    }
}

#[test]
fn a_run_that_is_itself_parked_is_not_moved_by_a_busy_run_beneath_it() {
    // Cites int-rd9ajj#ac2
    let store = store();
    let parent = silent_since_long_ago(&store, "run_PARENT", None);
    store
        .latch(&parent, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    let child = opened_at(&store, &parent, "run_CHILD", LONG_AGO);
    call_at(&store, &child, unix(NOW) - 30);
    for at in [NOW, "2026-12-03T20:00:00Z"] {
        assert!(sweep_at(&store, at).events.is_empty(), "{at}");
    }
    assert_eq!(status_of(&store, &parent), RunStatus::Silent);
}

#[test]
fn kept_runs_at_the_old_end_of_the_index_never_crowd_out_the_batch() {
    // Cites int-rd9ajj#ac2
    // A full batch of kept parents idle longer than a free Run, then two
    // batches of kept `silent` ones older than a Run due to end (one batch
    // is revived per pass, the other stays `silent` and is only filtered).
    let older = "2026-12-03T05:00:00Z";
    let keep = |store: &SqliteStore, n: usize, status: RunStatus| {
        let id = format!("run_K{n:04}");
        let parent = run(store, &id, None, status, false);
        store.touch_run_activity(&parent, older).unwrap();
        let child = run(
            store,
            &format!("run_C{n:04}"),
            Some(&id),
            RunStatus::Active,
            false,
        );
        // Busy at NOW through a live Lease, which also keeps the child out
        // of both passes.
        store
            .set_run_lease(&child, Some("2026-12-03T12:30:00Z"), Some(NOW))
            .unwrap();
    };
    let store = store();
    for n in 0..SWEEP_BATCH {
        keep(&store, n, RunStatus::Active);
    }
    let free = run(&store, "run_ZFREE", None, RunStatus::Active, false);
    let changes = sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &free), RunStatus::Silent);
    assert_eq!(changes.events.len(), 1, "only the free Run moved");

    let store = self::store();
    for n in 0..2 * SWEEP_BATCH {
        keep(&store, n, RunStatus::Silent);
    }
    let due = silent_since_long_ago(&store, "run_ZDUE", None);
    let changes = sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &due), RunStatus::Ended);
    assert_eq!(changes.events.len(), SWEEP_BATCH + 1, "one batch revived");
    let changes = sweep_at(&store, NOW);
    assert_eq!(changes.events.len(), SWEEP_BATCH, "then the rest");
    assert!(sweep_at(&store, NOW).events.is_empty());
}

#[test]
fn a_silent_mark_says_idle_without_a_lease_and_lease_expired_with_one() {
    // Cites int-18ddq3#ac1
    // Cites int-18ddq3#ac2
    // Cites int-18ddq3#ac3
    // A wire Run and an opened child hold no Lease: they went quiet. An
    // announced Run (before its first call, depth `observed`; after it,
    // `announced`) and a wire Run a heartbeat granted a Lease let one lapse.
    for scope in SweepScope::ALL {
        let store = store();
        let wire = run(&store, "run_WIRE", None, RunStatus::Active, false);
        let host = run(&store, "run_HOST", None, RunStatus::Active, true);
        let opened = opened_at(&store, &host, "run_OPENED", LONG_AGO);
        let observed = observed_child_of_nothing(&store, "run_OBSERVED");
        let announced = run(&store, "run_ANNOUNCED", None, RunStatus::Active, false);
        let mut row = store.run_record(&announced).unwrap().unwrap();
        row.control_depth = ControlDepth::Announced;
        store.save_run(&row).unwrap();
        for id in [&observed, &announced] {
            store
                .set_run_lease(id, Some(LONG_AGO), Some(LONG_AGO))
                .unwrap();
        }
        let heartbeat = run(&store, "run_HEARTBEAT", None, RunStatus::Active, false);
        note_activity(
            &store,
            &mut ops::RunChanges::default(),
            &heartbeat,
            &LeaseOptions::default(),
            unix(LONG_AGO),
            true,
        )
        .unwrap();

        let options = LeaseOptions::default();
        let marked = sweep(&store, &options, scope, unix(NOW)).unwrap();
        assert_eq!(causes(&marked, &wire), ["idle"], "{scope:?}");
        let child = match scope {
            SweepScope::Wire => Vec::new(),
            SweepScope::WireAndChildren => vec!["idle"],
        };
        assert_eq!(causes(&marked, &opened), child, "{scope:?}");
        assert_eq!(causes(&marked, &observed), ["lease-expired"], "{scope:?}");
        assert_eq!(causes(&marked, &announced), ["lease-expired"], "{scope:?}");
        assert_eq!(causes(&marked, &heartbeat), ["lease-expired"], "{scope:?}");
        for event in &marked.events {
            assert_eq!(event.status, RunStatus::Silent, "{scope:?}");
            assert_eq!(event.anomalies, vec![Anomaly::GoingSilent], "{scope:?}");
            assert!(event.silent_ends_at.is_some(), "{scope:?}");
        }

        let ended = sweep(
            &store,
            &options,
            scope,
            unix(NOW) + options.silent_window_secs + 1,
        )
        .unwrap();
        for id in [&wire, &observed, &announced, &heartbeat] {
            assert_eq!(causes(&ended, id), ["silent-window"], "{scope:?} {id}");
        }
    }
}
