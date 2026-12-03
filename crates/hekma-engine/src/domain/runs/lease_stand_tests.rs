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

fn status_of(store: &SqliteStore, id: &RunId) -> RunStatus {
    store.run_record(id).unwrap().unwrap().status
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
fn a_process_owners_own_pause_latch_acts_on_its_process_not_on_the_sweep() {
    // The proxy reads a process-owning Run's `pause` latch as acting on its
    // process (the agent is paused: the Run is `held`), never on its calls.
    // An Operator who resumed the agent lifted that pause: its wire child is
    // swept as usual. While the agent is paused, it is not.
    let store = store();
    let owner = run(&store, "own_A", None, RunStatus::Active, true);
    let child = run(&store, "run_HINT", Some("own_A"), RunStatus::Active, false);
    store
        .latch(&owner, pause_latch(), BreachAction::Pause, LONG_AGO)
        .unwrap();
    sweep_at(&store, NOW);
    assert_eq!(status_of(&store, &child), RunStatus::Silent);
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
    // A Run known only from its telemetry: the hold parks none of its
    // calls, so it keeps its status, and the sweep spares it all the same.
    let observed = run(&store, "run_OBS", Some("run_TOP"), RunStatus::Active, false);
    let mut row = store.run_record(&observed).unwrap().unwrap();
    row.control_depth = ControlDepth::Observed;
    row.wire_path = false;
    store.save_run(&row).unwrap();
    let (_, changes) = apply(&store, &top, &DispositionVerb::Hold, "operator", LONG_AGO).unwrap();
    for id in [&top, &child, &quiet, &grandchild] {
        assert_eq!(status_of(&store, id), RunStatus::Held, "{id}");
    }
    assert_eq!(status_of(&store, &observed), RunStatus::Active);
    store
        .set_run_lease(&observed, Some(LONG_AGO), Some(LONG_AGO))
        .unwrap();
    let cascaded: Vec<_> = changes
        .events
        .iter()
        .filter(|event| event.run_id != top)
        .collect();
    assert_eq!(cascaded.len(), 3, "{cascaded:?}");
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
    for id in [&top, &child, &quiet, &grandchild] {
        assert_eq!(status_of(&store, id), RunStatus::Held, "{id}");
    }
    assert_eq!(status_of(&store, &observed), RunStatus::Active, "spared");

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
    // Only the observed Run moves: it holds a Lease, and a Lease follows its
    // heartbeats and telemetry, which no hold parks; it lapsed long ago.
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
