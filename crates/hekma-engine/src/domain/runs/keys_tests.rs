//! Run Key mechanics (story 22-1), proven at the job level with Runs seeded
//! directly — no child process, every OS: issuance and the one-time pair,
//! the Caller's subtree scope and breadth cap, refresh and reuse detection,
//! revocation with and without the cascade, revocation at a Run's end and a
//! launch's exit, in-job re-validation, URL exposure, and the snapshot index
//! after every job and after reopen.

use super::ops::{self, LaunchCredentials, RunFate, SupervisedRun};
use super::*;
use crate::domain::credential::{
    hash_presented, mint, tests as test_seams, CredentialChange, CredentialMatch, TokenClass,
    TokenHash, TokenState,
};
use crate::domain::name::InstanceName;
use crate::domain::{EngineEvent, Registry, Supervisor};
use crate::ports::RunRecords as _;

const INSTANCE: &str = "keys";

struct World {
    #[allow(dead_code)]
    state: tempfile::TempDir,
    registry: Registry,
    supervisor: Supervisor,
    /// The open process-owning Run of [`INSTANCE`].
    root: RunId,
}

fn record(run: &RunId, process_owner: bool, parent: Option<&RunId>) -> RunRecord {
    RunRecord {
        run_id: run.clone(),
        control_depth: if process_owner {
            ControlDepth::Supervised
        } else {
            ControlDepth::Announced
        },
        wire_path: false,
        status: RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: parent.cloned(),
        instance: Some(INSTANCE.to_string()),
        process_owner,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    }
}

fn world() -> World {
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let root = RunId::mint();
    let owner = record(&root, true, None);
    registry
        .writer
        .call(move |ctx| {
            let store = ctx.store();
            store.execute_batch_for_test(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'keys', 'mock', 'running', '/h', 't', 't')",
            );
            store.insert_run(&crate::ports::NewRun {
                record: owner,
                labels: Vec::new(),
                limits: Default::default(),
                identity: None,
            })
        })
        .unwrap();
    World {
        state,
        registry,
        supervisor: Supervisor::new(),
        root,
    }
}

impl World {
    /// Open a child as `actor` under `parent`, with credentials.
    fn open(&self, actor: RunActor, parent: &RunId) -> Result<OpenedRun, RunError> {
        let mut request = ChildRunRequest::under(RunParent::Run(parent.clone()));
        request.issue_credentials = true;
        self.supervisor
            .open_child_run_as(&self.registry, actor, request)
    }

    /// The Operator opens a child of the root, with credentials.
    fn operator_child(&self) -> (RunId, crate::domain::IssuedCredentials) {
        let opened = self.open(RunActor::Operator, &self.root).unwrap();
        (
            opened.view.record.run_id,
            opened.credentials.expect("issued"),
        )
    }

    /// What the snapshot answers for a presented token (the facade's
    /// lookup, without the Engine).
    fn authenticate(&self, presented: &crate::domain::SecretString) -> Option<CredentialMatch> {
        let hash = hash_presented(presented);
        let snapshot = self.registry.run_snapshot();
        let (stored, entry) = snapshot.keys.get_key_value(&hash)?;
        stored.ct_eq(&hash).then(|| CredentialMatch {
            class: entry.class,
            run_id: entry.run_id.clone(),
            token_id: entry.token_id.clone(),
            supervised: entry.launch_generation.is_some(),
            hash: *stored,
        })
    }

    fn caller(&self, presented: &crate::domain::SecretString) -> RunActor {
        self.authenticate(presented)
            .expect("the key authenticates")
            .actor()
    }

    fn token_state(&self, presented: &crate::domain::SecretString) -> TokenState {
        let hash = hash_presented(presented);
        self.registry
            .store
            .snapshot(|store| store.token(&hash))
            .unwrap()
            .expect("a row")
            .state
    }

    fn run(&self, run: &RunId) -> RunRecord {
        self.registry.run_record(run).unwrap().unwrap()
    }

    /// Every credential event in the outbox.
    fn credential_events(&self) -> Vec<crate::domain::CredentialEvent> {
        crate::domain::export_core(&self.registry, None, 10_000)
            .unwrap()
            .events
            .into_iter()
            .filter_map(|entry| match entry.event {
                EngineEvent::Credential(event) => Some(*event),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn an_operator_open_issues_a_pair_once_and_stores_only_hashes() {
    let w = world();
    let opened = w.open(RunActor::Operator, &w.root).unwrap();
    let credentials = opened.credentials.as_ref().unwrap();
    let key = credentials.run_key().expose_secret().to_string();
    let refresh = credentials.refresh_credential().expose_secret().to_string();
    assert!(key.starts_with("hk_run_") && key.len() == 59);
    assert!(refresh.starts_with("hk_ref_") && refresh.len() == 59);
    // Debug of the one-time value carries no token.
    let debug = format!("{opened:?}");
    assert!(
        !debug.contains(&key) && !debug.contains(&refresh),
        "{debug}"
    );
    // The Run Key authenticates as a Run Key of that Run; the refresh
    // credential is never in the snapshot.
    let matched = w.authenticate(credentials.run_key()).unwrap();
    assert_eq!(matched.class, TokenClass::RunKey);
    assert_eq!(matched.run_id, opened.view.record.run_id);
    assert_eq!(matched.token_id, credentials.token_id());
    assert!(!matched.supervised);
    assert!(w.authenticate(credentials.refresh_credential()).is_none());
    // The rows hold the hash and the token id (its first 12 hex) only.
    let rows = w
        .registry
        .store
        .snapshot(|store| store.run_tokens(&opened.view.record.run_id))
        .unwrap();
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row.token_id, row.hash.token_id());
        assert_eq!(row.state, TokenState::Active);
        assert!(row.custody_eligible, "an Operator open is custody-eligible");
        assert!(row.issued_by_hash.is_none());
    }
    assert!(rows[0].paired_hash.unwrap().ct_eq(&rows[1].hash));
    // One `issued` event per token, issued by the Operator, no value.
    let events = w.credential_events();
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(
        |e| e.change == CredentialChange::Issued && e.issued_by.as_deref() == Some("operator")
    ));
    let rendered = serde_json::to_string(&events).unwrap();
    assert!(!rendered.contains(&key) && !rendered.contains(&refresh));
    // The metadata listing names token ids, never a value.
    let keys = w.registry.run_keys(&opened.view.record.run_id).unwrap();
    assert_eq!(keys.len(), 2);
    let listing = serde_json::to_string(&keys).unwrap();
    assert!(!listing.contains(&key) && listing.contains(&credentials.token_id()));
    // Without the request bit, nothing is minted.
    let bare = w
        .supervisor
        .open_child_run_as(
            &w.registry,
            RunActor::Operator,
            ChildRunRequest::under(RunParent::Run(w.root.clone())),
        )
        .unwrap();
    assert!(bare.credentials.is_none());
    assert!(w
        .registry
        .run_keys(&bare.view.record.run_id)
        .unwrap()
        .is_empty());
}

#[test]
fn a_failing_random_source_refuses_the_open_with_nothing_written() {
    let w = world();
    let before = w.credential_events().len();
    let runs_before = w.registry.open_runs().unwrap().len();
    test_seams::fail_rng(true);
    let refused = w.open(RunActor::Operator, &w.root);
    test_seams::fail_rng(false);
    let err = refused.unwrap_err();
    assert_eq!(err.code(), "credential-unavailable");
    assert!(err.to_string().contains("random source failed"), "{err}");
    assert_eq!(w.registry.open_runs().unwrap().len(), runs_before);
    assert_eq!(w.credential_events().len(), before);
    assert!(w.registry.run_snapshot().keys.is_empty());
    // A refresh refuses the same way, before anything is read.
    let (_, credentials) = w.operator_child();
    test_seams::fail_rng(true);
    let refused = w
        .supervisor
        .refresh_credentials(&w.registry, credentials.refresh_credential());
    test_seams::fail_rng(false);
    assert_eq!(refused.unwrap_err().code(), "credential-unavailable");
    assert_eq!(
        w.token_state(credentials.refresh_credential()),
        TokenState::Active
    );
}

#[test]
fn a_caller_acts_only_within_its_own_subtree() {
    let w = world();
    let (child, credentials) = w.operator_child();
    let (sibling, _) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    // Open beneath its own Run, and beneath a descendant.
    let mut request = ChildRunRequest::under(RunParent::Run(child.clone()));
    request.issue_credentials = true;
    request.labels = vec![("task".to_string(), "review".to_string())];
    let grandchild = w
        .supervisor
        .open_child_run_as(&w.registry, caller.clone(), request)
        .unwrap();
    // Its labels are Caller labels (they never select a Policy).
    assert!(grandchild.view.labels.iter().all(|l| !l.is_bound()));
    let gc_id = grandchild.view.record.run_id.clone();
    let gc_credentials = grandchild.credentials.unwrap();
    let rows = w
        .registry
        .store
        .snapshot(|store| store.run_tokens(&gc_id))
        .unwrap();
    // issued_by = the opener; custody inherited.
    let opener = hash_presented(credentials.run_key());
    assert!(rows
        .iter()
        .all(|r| r.issued_by_hash.unwrap().ct_eq(&opener)));
    assert!(rows.iter().all(|r| r.custody_eligible));
    let issued = w.credential_events();
    assert!(issued
        .iter()
        .filter(|e| e.run_id == gc_id)
        .all(|e| e.issued_by.as_deref() == Some(credentials.token_id().as_str())));
    let deeper = w.open(caller.clone(), &gc_id).unwrap();
    assert!(deeper.credentials.is_some());
    // Out of scope: a sibling, the parent (the root), an unrelated Run.
    for target in [&sibling, &w.root] {
        let err = w.open(caller.clone(), target).unwrap_err();
        assert_eq!(err.code(), "run-out-of-scope", "{target}");
        let err = w
            .supervisor
            .close_run_as(&w.registry, caller.clone(), target)
            .unwrap_err();
        assert_eq!(err.code(), "run-out-of-scope");
    }
    // The grandchild's own key cannot reach up to its parent either.
    let gc_caller = w.caller(gc_credentials.run_key());
    assert_eq!(
        w.open(gc_caller.clone(), &child).unwrap_err().code(),
        "run-out-of-scope"
    );
    // A missing Run is its own not-found.
    assert_eq!(
        w.open(caller.clone(), &RunId::from_wire("run_missing"))
            .unwrap_err()
            .code(),
        "run-not-found"
    );
    // Close a descendant; closing ends it and revokes its keys.
    w.supervisor
        .close_run_as(&w.registry, caller.clone(), &deeper.view.record.run_id)
        .unwrap();
    assert!(w.run(&deeper.view.record.run_id).is_ended());
    assert!(w
        .authenticate(deeper.credentials.as_ref().unwrap().run_key())
        .is_none());
    // A retried external id returns the existing Run and no credentials;
    // out of scope it is refused.
    let mut request = ChildRunRequest::under(RunParent::Run(child.clone()));
    request.issue_credentials = true;
    request.external_id = Some("job-1".to_string());
    let first = w
        .supervisor
        .open_child_run_as(&w.registry, caller.clone(), request.clone())
        .unwrap();
    assert!(first.credentials.is_some());
    let again = w
        .supervisor
        .open_child_run_as(&w.registry, caller.clone(), request.clone())
        .unwrap();
    assert_eq!(again.view.record.run_id, first.view.record.run_id);
    assert!(again.credentials.is_none(), "display once");
    let mut sib = ChildRunRequest::under(RunParent::Run(sibling.clone()));
    sib.issue_credentials = true;
    let sib = w
        .supervisor
        .open_child_run_as(&w.registry, RunActor::Operator, sib)
        .unwrap();
    let sib_run = sib.view.record.run_id.clone();
    let sibling_caller = w.caller(sib.credentials.as_ref().unwrap().run_key());
    // Another Run's key using the same external id gets its own child: the
    // id lives in each opening Run's namespace.
    let mut other = request;
    other.parent = RunParent::Run(sib_run.clone());
    let theirs = w
        .supervisor
        .open_child_run_as(&w.registry, sibling_caller, other)
        .unwrap();
    assert_ne!(theirs.view.record.run_id, first.view.record.run_id);
    assert_eq!(theirs.view.record.parent_run_id.as_ref(), Some(&sib_run));
}

#[test]
fn a_callers_external_ids_never_capture_or_reveal_an_operator_or_host_run() {
    let w = world();
    let (child, credentials) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    let with_id = |parent: &RunId, external: &str| {
        let mut request = ChildRunRequest::under(RunParent::Run(parent.clone()));
        request.external_id = Some(external.to_string());
        request
    };
    // A Run Key squats an id it guesses the Host will use…
    let squat = w
        .supervisor
        .open_child_run_as(&w.registry, caller.clone(), with_id(&child, "ci-job-4711"))
        .unwrap();
    // …and the Host's later open with that id gets its OWN Run, where it
    // asked for it — never the Caller's Run in the Caller's subtree.
    for actor in [RunActor::Host, RunActor::Operator] {
        let hosts = w
            .supervisor
            .open_child_run_as(&w.registry, actor, with_id(&w.root, "ci-job-4711"))
            .unwrap();
        assert_ne!(hosts.view.record.run_id, squat.view.record.run_id);
        assert_eq!(hosts.view.record.parent_run_id.as_ref(), Some(&w.root));
    }
    // The Host's retry is idempotent within its own binding.
    let first = w
        .supervisor
        .open_child_run_as(&w.registry, RunActor::Host, with_id(&w.root, "job-77"))
        .unwrap();
    let again = w
        .supervisor
        .open_child_run_as(&w.registry, RunActor::Operator, with_id(&w.root, "job-77"))
        .unwrap();
    assert_eq!(again.view.record.run_id, first.view.record.run_id);
    // A Caller presenting the Host's id neither gets that Run nor a refusal
    // naming it: it opens a fresh child of its own.
    let probe = w
        .supervisor
        .open_child_run_as(&w.registry, caller.clone(), with_id(&child, "job-77"))
        .unwrap();
    assert_ne!(probe.view.record.run_id, first.view.record.run_id);
    assert_eq!(probe.view.record.parent_run_id.as_ref(), Some(&child));
    // And the Caller's own retry still returns its own Run.
    let retry = w
        .supervisor
        .open_child_run_as(&w.registry, caller, with_id(&child, "ci-job-4711"))
        .unwrap();
    assert_eq!(retry.view.record.run_id, squat.view.record.run_id);
}

#[test]
fn a_caller_tightens_limits_on_its_subtree_and_may_not_raise_them() {
    let w = world();
    let mut supervisor = Supervisor::new();
    let (child, credentials) = w.operator_child();
    let (sibling, _) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    let set = |tokens: u64| RunLimitChange {
        set: RunLimits {
            token_per_run: Some(tokens),
            ..RunLimits::default()
        },
        clear: Vec::new(),
    };
    let results = supervisor
        .set_run_limits_as(
            &w.registry,
            std::slice::from_ref(&child),
            &set(500),
            caller.clone(),
            false,
        )
        .unwrap();
    assert!(results[0].1.is_ok(), "{:?}", results[0].1);
    // Raising the Caller's own ceiling is refused.
    let results = supervisor
        .set_run_limits_as(
            &w.registry,
            std::slice::from_ref(&child),
            &set(900),
            caller.clone(),
            false,
        )
        .unwrap();
    assert_eq!(results[0].1.as_ref().unwrap_err().code(), "raise-forbidden");
    // A sibling, and the root, are out of scope (also on a dry run).
    for dry_run in [false, true] {
        for target in [&sibling, &w.root] {
            let results = supervisor
                .set_run_limits_as(
                    &w.registry,
                    std::slice::from_ref(target),
                    &set(100),
                    caller.clone(),
                    dry_run,
                )
                .unwrap();
            assert_eq!(
                results[0].1.as_ref().unwrap_err().code(),
                "run-out-of-scope"
            );
        }
    }
    // A revoked key is refused inside the job.
    w.supervisor
        .revoke_run_keys(&w.registry, &child, false)
        .unwrap();
    let results = supervisor
        .set_run_limits_as(
            &w.registry,
            std::slice::from_ref(&child),
            &set(100),
            caller.clone(),
            false,
        )
        .unwrap();
    assert_eq!(
        results[0].1.as_ref().unwrap_err().code(),
        "credential-revoked"
    );
    let results = supervisor
        .set_run_limits_as(
            &w.registry,
            std::slice::from_ref(&child),
            &set(100),
            caller,
            true,
        )
        .unwrap();
    assert_eq!(
        results[0].1.as_ref().unwrap_err().code(),
        "credential-revoked"
    );
}

#[test]
fn a_caller_may_open_at_most_the_cap_of_open_children_under_one_parent() {
    let w = world();
    let (child, credentials) = w.operator_child();
    let parent = child.clone();
    // Seed open children under the caller's own Run directly, up to one
    // short of the cap. Story 23-2: the root's whole subtree is capped too
    // (1,000 open descendants, this child Run itself included), so here the
    // root cap binds one Run before the per-parent cap would.
    w.registry
        .writer
        .call(move |ctx| {
            let store = ctx.store();
            for _ in 0..(MAX_CALLER_OPEN_CHILDREN - 2) {
                store.insert_run(&crate::ports::NewRun {
                    record: record(&RunId::mint(), false, Some(&parent)),
                    labels: Vec::new(),
                    limits: Default::default(),
                    identity: None,
                })?;
            }
            Ok(())
        })
        .unwrap();
    let caller = w.caller(credentials.run_key());
    // The subtree's 1,000th open Run is allowed; the next is refused.
    w.open(caller.clone(), &child).unwrap();
    let err = w.open(caller, &child).unwrap_err();
    assert_eq!(err.code(), "too-many-children");
    // The Operator is not capped.
    w.open(RunActor::Operator, &child).unwrap();
}

#[test]
fn a_refresh_rotates_once_and_a_reused_refresh_credential_revokes_the_pair() {
    let w = world();
    let (child, first) = w.operator_child();
    let rotated = w
        .supervisor
        .refresh_credentials(&w.registry, first.refresh_credential())
        .unwrap();
    assert_eq!(rotated.run_id(), &child);
    // The old Run Key is refused on the next request; the new one works.
    assert!(w.authenticate(first.run_key()).is_none());
    assert!(w.authenticate(rotated.run_key()).is_some());
    assert_eq!(w.token_state(first.run_key()), TokenState::Revoked);
    assert_eq!(
        w.token_state(first.refresh_credential()),
        TokenState::Retired
    );
    // The new pair: same Run, issued by the used refresh credential, naming
    // what it replaced.
    let events = w.credential_events();
    let issued_new: Vec<_> = events
        .iter()
        .filter(|e| e.change == CredentialChange::Issued && e.run_id == child)
        .skip(2)
        .collect();
    assert_eq!(issued_new.len(), 2);
    assert!(issued_new
        .iter()
        .all(|e| e.issued_by.as_deref() == Some(first.refresh_token_id().as_str())));
    assert_eq!(
        issued_new[0].prior_token_id.as_deref(),
        Some(first.token_id().as_str())
    );
    let rotated_events: Vec<_> = events
        .iter()
        .filter(|e| e.change == CredentialChange::Rotated)
        .collect();
    assert_eq!(
        rotated_events.len(),
        2,
        "the used refresh and its paired key"
    );
    // A Run Key is not a refresh credential; an unknown one is unauthorized.
    assert_eq!(
        w.supervisor
            .refresh_credentials(&w.registry, rotated.run_key())
            .unwrap_err()
            .code(),
        "unauthorized"
    );
    let unknown = mint(TokenClass::Refresh).unwrap();
    assert_eq!(
        w.supervisor
            .refresh_credentials(&w.registry, unknown.secret())
            .unwrap_err()
            .code(),
        "unauthorized"
    );
    // Reuse: the retired credential again revokes the CURRENT pair, raises
    // the Anomaly, emits reuse-detected, and answers credential-revoked.
    let reuse = w
        .supervisor
        .refresh_credentials(&w.registry, first.refresh_credential())
        .unwrap_err();
    assert_eq!(reuse.code(), "credential-revoked");
    assert!(w.authenticate(rotated.run_key()).is_none());
    assert_eq!(w.token_state(rotated.run_key()), TokenState::Revoked);
    assert_eq!(
        w.token_state(rotated.refresh_credential()),
        TokenState::Revoked
    );
    assert!(w.run(&child).anomalies.contains(&Anomaly::CredentialReuse));
    let events = w.credential_events();
    let reuse_events: Vec<_> = events
        .iter()
        .filter(|e| e.change == CredentialChange::ReuseDetected)
        .collect();
    assert_eq!(reuse_events.len(), 1);
    assert_eq!(reuse_events[0].token_id, first.refresh_token_id());
    // A revoked refresh credential is refused with no change.
    let quiet = w.credential_events().len();
    assert_eq!(
        w.supervisor
            .refresh_credentials(&w.registry, rotated.refresh_credential())
            .unwrap_err()
            .code(),
        "credential-revoked"
    );
    assert_eq!(w.credential_events().len(), quiet);
    // The Operator's revoke-keys clears the Anomaly.
    let outcome = w
        .supervisor
        .revoke_run_keys(&w.registry, &child, true)
        .unwrap();
    assert!(outcome.reuse_cleared);
    assert!(!w.run(&child).anomalies.contains(&Anomaly::CredentialReuse));
}

#[test]
fn a_used_refresh_credential_is_no_kill_switch_once_reuse_is_detected_or_acknowledged() {
    let w = world();
    let refresh = |presented: &crate::domain::SecretString| {
        w.supervisor.refresh_credentials(&w.registry, presented)
    };
    // The Operator's acknowledgement retires every used credential: an old
    // one presented later is a plain refusal — no reuse, no Anomaly, no
    // revocation of the Run's current pair.
    let (child, first) = w.operator_child();
    let second = refresh(first.refresh_credential()).unwrap();
    w.supervisor
        .revoke_run_keys(&w.registry, &child, false)
        .unwrap();
    assert_eq!(
        w.token_state(first.refresh_credential()),
        TokenState::Revoked
    );
    let quiet = w.credential_events().len();
    assert_eq!(
        refresh(first.refresh_credential()).unwrap_err().code(),
        "credential-revoked"
    );
    assert!(!w.run(&child).anomalies.contains(&Anomaly::CredentialReuse));
    assert_eq!(w.credential_events().len(), quiet);
    let _ = second;

    // Reuse detection itself retires the whole used chain: after the
    // Operator acknowledges, NO older credential re-triggers it.
    let (other, one) = w.operator_child();
    let two = refresh(one.refresh_credential()).unwrap();
    let three = refresh(two.refresh_credential()).unwrap();
    assert_eq!(
        refresh(one.refresh_credential()).unwrap_err().code(),
        "credential-revoked"
    );
    assert!(w.run(&other).anomalies.contains(&Anomaly::CredentialReuse));
    assert_eq!(w.token_state(three.run_key()), TokenState::Revoked);
    for used in [one.refresh_credential(), two.refresh_credential()] {
        assert_eq!(w.token_state(used), TokenState::Revoked);
    }
    let outcome = w
        .supervisor
        .revoke_run_keys(&w.registry, &other, true)
        .unwrap();
    assert!(outcome.reuse_cleared);
    let quiet = w.credential_events().len();
    for used in [one.refresh_credential(), two.refresh_credential()] {
        assert_eq!(refresh(used).unwrap_err().code(), "credential-revoked");
    }
    assert!(!w.run(&other).anomalies.contains(&Anomaly::CredentialReuse));
    assert_eq!(w.credential_events().len(), quiet, "no reuse, no change");
}

#[test]
fn revoke_keys_cascades_to_credentials_issued_under_the_run_by_default() {
    let w = world();
    let (child, credentials) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    let grandchild = w.open(caller, &child).unwrap();
    let gc = grandchild.credentials.unwrap();
    // The grandchild refreshes once: its refresh chain is still under the
    // child's key.
    let gc_rotated = w
        .supervisor
        .refresh_credentials(&w.registry, gc.refresh_credential())
        .unwrap();
    let great = w
        .open(
            w.caller(gc_rotated.run_key()),
            &grandchild.view.record.run_id,
        )
        .unwrap()
        .credentials
        .unwrap();
    // --no-cascade: only the child's own pair.
    let outcome = w
        .supervisor
        .revoke_run_keys(&w.registry, &child, false)
        .unwrap();
    assert_eq!(outcome.revoked.len(), 2);
    assert!(outcome
        .revoked
        .iter()
        .all(|r| !r.cascaded && r.run_id == child));
    assert!(w.authenticate(credentials.run_key()).is_none());
    assert!(w.authenticate(gc_rotated.run_key()).is_some());
    assert!(w.authenticate(great.run_key()).is_some());
    // The cascade (the default) reaches the grandchild's current pair and
    // the great-grandchild's, through the rotation.
    let outcome = w
        .supervisor
        .revoke_run_keys(&w.registry, &child, true)
        .unwrap();
    assert_eq!(outcome.revoked.len(), 4, "{outcome:?}");
    assert!(outcome.revoked.iter().all(|r| r.cascaded));
    assert!(w.authenticate(gc_rotated.run_key()).is_none());
    assert!(w.authenticate(great.run_key()).is_none());
    assert_eq!(
        w.token_state(great.refresh_credential()),
        TokenState::Revoked
    );
    // Revocation never ends a Run.
    assert!(!w.run(&grandchild.view.record.run_id).is_ended());
    // A missing Run is not found.
    assert_eq!(
        w.supervisor
            .revoke_run_keys(&w.registry, &RunId::from_wire("run_none"), true)
            .unwrap_err()
            .code(),
        "run-not-found"
    );
}

#[test]
fn a_job_authenticated_before_a_revocation_is_refused_after_it() {
    let w = world();
    let (child, credentials) = w.operator_child();
    // Authentication passed (the snapshot match is in hand) …
    let stale = w.caller(credentials.run_key());
    // … a job that committed before the revocation stands …
    let before = w.open(stale.clone(), &child).unwrap();
    // … then the key is revoked before the next job runs (the barrier).
    w.supervisor
        .revoke_run_keys(&w.registry, &child, false)
        .unwrap();
    let runs = w.registry.open_runs().unwrap().len();
    let events = w.credential_events().len();
    let err = w.open(stale.clone(), &child).unwrap_err();
    assert_eq!(err.code(), "credential-revoked");
    // Nothing it would have written exists.
    assert_eq!(w.registry.open_runs().unwrap().len(), runs);
    assert_eq!(w.credential_events().len(), events);
    let err = w
        .supervisor
        .close_run_as(&w.registry, stale, &before.view.record.run_id)
        .unwrap_err();
    assert_eq!(err.code(), "credential-revoked");
    assert!(!w.run(&before.view.record.run_id).is_ended());
    // The child that committed first stands, with its own live key.
    assert!(w
        .authenticate(before.credentials.as_ref().unwrap().run_key())
        .is_some());
    // A key the store never issued is unknown.
    let forged = RunActor::Caller {
        run_id: child,
        token_hash: TokenHash::of("hk_run_never"),
    };
    assert_eq!(w.open(forged, &w.root).unwrap_err().code(), "unauthorized");
}

/// How many `ended` Run events the outbox holds for `run`.
fn ended_events(w: &World, run: &RunId) -> usize {
    crate::domain::export_core(&w.registry, None, 10_000)
        .unwrap()
        .events
        .into_iter()
        .filter(|entry| {
            matches!(&entry.event, EngineEvent::Run(event)
                if event.change == RunEventKind::Ended && &event.run_id == run)
        })
        .count()
}

/// `run` ended once, with `cause`, and neither of its credentials works.
fn assert_ended_and_locked_out(
    w: &World,
    run: &RunId,
    cause: &str,
    credentials: &crate::domain::IssuedCredentials,
) {
    let record = w.run(run);
    assert!(record.is_ended(), "{run} is still {:?}", record.status);
    assert_eq!(record.end_cause.as_deref(), Some(cause), "{run}");
    assert_eq!(ended_events(w, run), 1, "{run} ended once");
    assert!(w.authenticate(credentials.run_key()).is_none(), "{run}");
    assert_eq!(
        w.refresh(credentials.refresh_credential())
            .unwrap_err()
            .code(),
        "credential-revoked",
        "{run}"
    );
    let revoked: Vec<_> = w
        .credential_events()
        .into_iter()
        .filter(|e| e.change == CredentialChange::Revoked && &e.run_id == run)
        .collect();
    assert_eq!(revoked.len(), 2, "{run}: {revoked:?}");
    assert!(revoked
        .iter()
        .all(|e| e.cause.as_deref() == Some("run-ended")));
}

#[test]
fn closing_a_grouping_run_ends_every_run_beneath_it_and_revokes_their_credentials() {
    // Cites int-0m56ax#ac1
    // A "review" Run that owns no process, with "tests" and "lint" opened
    // under it and one more Run under "tests": closing it ends them all and
    // takes their Run Keys and refresh credentials.
    let w = world();
    let (review, review_pair) = w.operator_child();
    let tests = w.open(RunActor::Operator, &review).unwrap();
    let lint = w.open(RunActor::Operator, &review).unwrap();
    let tests_id = tests.view.record.run_id.clone();
    let shard = w.open(RunActor::Operator, &tests_id).unwrap();
    let (sibling, sibling_pair) = w.operator_child();
    w.supervisor
        .close_run_as(&w.registry, RunActor::Operator, &review)
        .unwrap();
    assert_ended_and_locked_out(&w, &review, "closed", &review_pair);
    for opened in [tests, lint, shard] {
        assert_ended_and_locked_out(
            &w,
            &opened.view.record.run_id,
            "parent-ended",
            opened.credentials.as_ref().unwrap(),
        );
    }
    // Nothing outside the closed Run moved.
    assert!(!w.run(&w.root).is_ended());
    assert!(!w.run(&sibling).is_ended());
    assert!(w.authenticate(sibling_pair.run_key()).is_some());
}

#[test]
fn a_supervised_stop_ends_the_runs_inside_it_with_parent_stopped() {
    // Cites int-0m56ax#ac3
    let w = world();
    let (child, pair) = w.operator_child();
    let grandchild = w.open(RunActor::Operator, &child).unwrap();
    transition(
        &w,
        crate::domain::LifecycleState::Stopped,
        RunFate::Terminal,
    );
    assert!(w.run(&w.root).is_ended());
    assert_ended_and_locked_out(&w, &child, "parent-stopped", &pair);
    assert_ended_and_locked_out(
        &w,
        &grandchild.view.record.run_id,
        "parent-stopped",
        grandchild.credentials.as_ref().unwrap(),
    );
}

/// One supervised launch at the job level: the Run created or kept and its
/// key committed with the record's generation.
fn launch(w: &World, run: &RunId, fresh: bool) -> crate::domain::MintedToken {
    let key = mint(TokenClass::RunKey).unwrap();
    let stub = key.stub();
    let supervised = SupervisedRun {
        instance: InstanceName::new(INSTANCE).unwrap(),
        run_id: run.clone(),
        wire_path: false,
        labels: Vec::new(),
        fresh,
        inputs: None,
        upstream: None,
        custody: None,
    };
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    w.registry
        .writer
        .call(move |ctx| {
            use crate::ports::RunStore as _;
            let generation = ctx
                .store()
                .bump_launch_generation(&InstanceName::new(INSTANCE).unwrap())?;
            let mut changes = ops::ensure_supervised(ctx.store(), &supervised, "t")?;
            changes.extend(ops::issue_launch(
                ctx.store(),
                &supervised.run_id,
                generation,
                LaunchCredentials {
                    key: stub,
                    refresh: None,
                },
                "t",
            )?);
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
    key
}

fn transition(w: &World, state: crate::domain::LifecycleState, fate: RunFate) {
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    w.registry
        .writer
        .call(move |ctx| {
            // As the transition job runs it: the exit's revocations first, in
            // the job's own transaction, then the projection.
            let name = InstanceName::new(INSTANCE).unwrap();
            let mut changes = ops::revoke_on_exit(ctx.store(), &name, state, fate, "t")?;
            changes.extend(ops::project_transition(
                ctx.store(),
                &name,
                state,
                fate,
                "crashed",
                "t",
            )?);
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
}

#[test]
fn each_launch_has_its_own_key_revoked_when_its_process_exits() {
    use crate::domain::LifecycleState;
    let w = world();
    let run = w.root.clone();
    let first = launch(&w, &run, false);
    let matched = w.authenticate(first.secret()).unwrap();
    assert!(matched.supervised);
    assert_eq!(matched.run_id, run);
    // Two forced relaunches: each crash records the exit and revokes that
    // launch's key in the same job; each relaunch keeps the Run.
    transition(&w, LifecycleState::Failed, RunFate::Relaunching);
    let second = launch(&w, &run, false);
    transition(&w, LifecycleState::Failed, RunFate::Relaunching);
    let third = launch(&w, &run, false);
    assert!(w.authenticate(first.secret()).is_none());
    assert!(w.authenticate(second.secret()).is_none());
    assert!(w.authenticate(third.secret()).is_some());
    assert_eq!(w.run(&run).run_id, run);
    assert!(!w.run(&run).is_ended());
    let rows = w
        .registry
        .store
        .snapshot(|store| store.run_tokens(&run))
        .unwrap();
    let generations: Vec<_> = rows.iter().map(|r| r.launch_generation).collect();
    assert_eq!(generations, vec![Some(1), Some(2), Some(3)]);
    let exited: Vec<_> = w
        .credential_events()
        .into_iter()
        .filter(|e| e.change == CredentialChange::Revoked)
        .collect();
    assert_eq!(exited.len(), 2);
    assert!(exited
        .iter()
        .all(|e| e.cause.as_deref() == Some("process-exited")));
    // An adoption (a kept Run, no launch) changes no credential.
    let before = w.credential_events().len();
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    let adopt = SupervisedRun {
        instance: InstanceName::new(INSTANCE).unwrap(),
        run_id: run.clone(),
        wire_path: false,
        labels: Vec::new(),
        fresh: false,
        inputs: None,
        upstream: None,
        custody: None,
    };
    w.registry
        .writer
        .call(move |ctx| {
            let changes = ops::ensure_supervised(ctx.store(), &adopt, "t")?;
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
    assert_eq!(w.credential_events().len(), before);
    assert!(w.authenticate(third.secret()).is_some());
    // A stop records the exit and ends the Run: the key is revoked once,
    // `process-exited`; the snapshot no longer holds it.
    transition(&w, LifecycleState::Stopped, RunFate::Terminal);
    assert!(w.run(&run).is_ended());
    assert!(w.authenticate(third.secret()).is_none());
    assert!(w.registry.run_snapshot().keys.is_empty());
}

#[test]
fn a_launch_with_a_mapped_refresh_credential_issues_a_supervised_pair_its_exit_revokes() {
    // An Adapter that maps `run.refresh_key` gets a refresh credential with
    // the launch's key: both carry the launch generation, only the key is
    // indexed, the refresh credential resolves as supervised (so the host
    // refuses it beyond loopback), and the exit revokes both.
    let w = world();
    let run = w.root.clone();
    let key = mint(TokenClass::RunKey).unwrap();
    let refresh = mint(TokenClass::Refresh).unwrap();
    let (key_stub, refresh_stub) = (key.stub(), refresh.stub());
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    let r = run.clone();
    w.registry
        .writer
        .call(move |ctx| {
            use crate::ports::RunStore as _;
            let name = InstanceName::new(INSTANCE).unwrap();
            let generation = ctx.store().bump_launch_generation(&name)?;
            let changes = ops::issue_launch(
                ctx.store(),
                &r,
                generation,
                LaunchCredentials {
                    key: key_stub,
                    refresh: Some(refresh_stub),
                },
                "t",
            )?;
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
    assert!(w.authenticate(key.secret()).unwrap().supervised);
    assert!(w.authenticate(refresh.secret()).is_none(), "never indexed");
    match crate::domain::registry_keys::presented_state(&w.registry.store, refresh.secret())
        .unwrap()
    {
        crate::domain::PresentedState::Active(matched) => {
            assert!(matched.supervised);
            assert_eq!(matched.class, TokenClass::Refresh);
        }
        other => panic!("the refresh credential is active: {other:?}"),
    }
    let rows = w
        .registry
        .store
        .snapshot(|store| store.run_tokens(&run))
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.launch_generation == Some(1)));
    assert!(rows[0].paired_hash.unwrap().ct_eq(&rows[1].hash));
    transition(
        &w,
        crate::domain::LifecycleState::Failed,
        RunFate::Relaunching,
    );
    assert_eq!(w.token_state(key.secret()), TokenState::Revoked);
    assert_eq!(w.token_state(refresh.secret()), TokenState::Revoked);
    // An issue for a Run that is gone writes nothing.
    let stub = mint(TokenClass::RunKey).unwrap().stub();
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    let missing = w
        .registry
        .writer
        .call(move |ctx| {
            let changes = ops::issue_launch(
                ctx.store(),
                &RunId::from_wire("run_gone"),
                9,
                LaunchCredentials {
                    key: stub,
                    refresh: None,
                },
                "t",
            )?;
            let empty = changes.credentials.is_empty() && changes.keys.is_empty();
            ops::commit(ctx, &publisher, changes)?;
            Ok(empty)
        })
        .unwrap();
    assert!(missing);
}

#[test]
fn a_relaunch_revokes_every_earlier_generation_even_when_its_exit_was_never_recorded() {
    // The exit's revocation is the first line; the launch record is the
    // second: a new generation is issued only after every earlier one of
    // the Run is out of service.
    let w = world();
    let run = w.root.clone();
    let first = launch(&w, &run, false);
    // No exit transition is recorded for the first launch.
    let second = launch(&w, &run, false);
    assert!(w.authenticate(first.secret()).is_none());
    assert_eq!(w.token_state(first.secret()), TokenState::Revoked);
    assert!(w.authenticate(second.secret()).is_some());
    let revoked: Vec<_> = w
        .credential_events()
        .into_iter()
        .filter(|e| e.change == CredentialChange::Revoked)
        .collect();
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0].launch_generation, Some(1));
    assert_eq!(revoked[0].cause.as_deref(), Some("process-exited"));
}

#[test]
fn removing_an_instance_drops_its_runs_keys_from_the_index() {
    // `hekma rm --force` deletes the instance with its Runs and their
    // credential rows: the published key index must not keep honouring
    // those keys (a snapshot-only reader would).
    let w = world();
    let run = w.root.clone();
    let key = launch(&w, &run, false);
    let (_, child) = w.operator_child();
    assert!(w.authenticate(key.secret()).is_some());
    assert!(w.authenticate(child.run_key()).is_some());
    w.registry
        .remove(INSTANCE, crate::domain::RemoveDisposition::Retain, true)
        .unwrap();
    assert!(w.authenticate(key.secret()).is_none());
    assert!(w.authenticate(child.run_key()).is_none());
    assert!(w.registry.run_snapshot().keys.is_empty());
}

#[test]
fn a_stop_that_ends_the_run_revokes_every_remaining_token_in_the_same_job() {
    use crate::domain::LifecycleState;
    let w = world();
    let run = w.root.clone();
    let key = launch(&w, &run, false);
    // A Control-API pair on the process-owning Run itself (an embedder
    // might issue one): no launch generation, so only the end revokes it.
    let extra = mint(TokenClass::RunKey).unwrap();
    let extra_stub = extra.stub();
    let r = run.clone();
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    w.registry
        .writer
        .call(move |ctx| {
            let record = ctx.store().run_record(&r)?.unwrap();
            let mut changes = ops::RunChanges::default();
            super::keys::issue(
                ctx.store(),
                &mut changes,
                &record,
                super::keys::Issue {
                    token: extra_stub,
                    launch_generation: None,
                    paired: None,
                    issued_by_hash: None,
                    issuer: "host".to_string(),
                    custody_eligible: true,
                    prior_token_id: None,
                },
                "t",
            )?;
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
    assert!(w.authenticate(extra.secret()).is_some());
    transition(&w, LifecycleState::Stopped, RunFate::Terminal);
    assert!(w.authenticate(key.secret()).is_none());
    assert!(w.authenticate(extra.secret()).is_none());
    let causes: Vec<_> = w
        .credential_events()
        .into_iter()
        .filter(|e| e.change == CredentialChange::Revoked)
        .map(|e| e.cause.unwrap())
        .collect();
    assert_eq!(causes, vec!["process-exited", "run-ended"]);
}

#[test]
fn exposed_tokens_are_revoked_and_unknown_ones_change_nothing() {
    let w = world();
    let (_, credentials) = w.operator_child();
    let unknown = mint(TokenClass::RunKey).unwrap();
    let count = w
        .supervisor
        .revoke_exposed(
            &w.registry,
            &[
                crate::domain::SecretString::new(credentials.run_key().expose_secret()),
                crate::domain::SecretString::new(unknown.secret().expose_secret()),
            ],
        )
        .unwrap();
    assert_eq!(count, 1);
    assert!(w.authenticate(credentials.run_key()).is_none());
    let event = w
        .credential_events()
        .into_iter()
        .find(|e| e.change == CredentialChange::Revoked)
        .unwrap();
    assert_eq!(event.cause.as_deref(), Some("exposed-in-url"));
    // Twice is a no-op.
    assert_eq!(
        w.supervisor
            .revoke_exposed(
                &w.registry,
                &[crate::domain::SecretString::new(
                    credentials.run_key().expose_secret()
                )],
            )
            .unwrap(),
        0
    );
}

#[test]
fn a_caller_closing_a_run_that_does_not_exist_is_answered_not_found_by_name() {
    // Cites int-b9fve6#ac7.
    // The close job checks the target exists BEFORE the Caller's scope
    // check: a Run that is not there is its own not-found, named — never
    // an out-of-scope refusal that would hint at a scope the Run never
    // had — and the job writes no credential event for it.
    let w = world();
    let (_, credentials) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    let events = w.credential_events().len();
    let refused = w
        .supervisor
        .close_run_as(&w.registry, caller, &RunId::from_wire("run_missing"))
        .unwrap_err();
    assert!(
        matches!(&refused, RunError::NotFound { run_id } if run_id == "run_missing"),
        "a Run that does not exist is not found by name"
    );
    assert_eq!(
        w.credential_events().len(),
        events,
        "no credential event is written for a Run that does not exist"
    );
}

#[test]
fn a_credential_revoked_before_the_exposure_job_changes_nothing_in_the_job() {
    // Cites int-b9fve6#ac8.
    // Both exposure routes re-resolve a presentation before they submit the
    // job, but a credential can be revoked in between. The job decides on
    // the row it reads: one already `revoked` is not a used refresh
    // credential — it draws no reuse response, moves no row and notes no
    // event, so a stale URL cannot disarm a Run's live pair. The revoked
    // credential belongs to the SAME Run as the live pair: its Run Key,
    // rotated away by the refresh that issued the fresh pair (review round 1
    // — a sibling Run's pair proves nothing, since the job only ever moves
    // tokens on the presented row's own Run).
    let w = world();
    let (_, rotated_away) = w.operator_child();
    let fresh = w.refresh(rotated_away.refresh_credential()).unwrap();
    assert_eq!(
        w.token_state(rotated_away.run_key()),
        TokenState::Revoked,
        "the refresh revoked the Run Key it rotated away"
    );
    let events = w.credential_events().len();
    let hash = hash_presented(rotated_away.run_key());
    let changes = w
        .registry
        .run_job(move |store| Ok(((), super::keys::revoke_exposed(store, &[hash], "t")?)))
        .unwrap();
    assert!(
        changes.1.is_empty(),
        "an already revoked credential changes nothing"
    );
    assert_eq!(
        w.credential_events().len(),
        events,
        "no event for a credential that was already revoked"
    );
    assert_eq!(
        w.token_state(rotated_away.run_key()),
        TokenState::Revoked,
        "the revoked credential stays revoked"
    );
    // The same Run's live pair — the one the refresh issued — is untouched.
    assert!(w.authenticate(fresh.run_key()).is_some());
    assert_eq!(
        w.token_state(fresh.refresh_credential()),
        TokenState::Active
    );
}

#[test]
fn caller_check_answers_none_for_the_operator_and_a_host() {
    // Cites int-b9fve6#ac9.
    // `caller_check` is the Caller's gate; called with any other actor it
    // answers `None` — no row, no refusal. Every route guards with
    // `matches!(actor, Caller)` first, so the contract is its own.
    let w = world();
    let (child, credentials) = w.operator_child();
    let child_original = child.clone();
    for actor in [RunActor::Operator, RunActor::Host] {
        let child = child.clone();
        let (answer, _) = w
            .registry
            .run_job(move |store| {
                super::keys::caller_check(store, &actor, &child)
                    .map(|row| (row, super::ops::RunChanges::default()))
            })
            .unwrap();
        assert!(
            answer.is_none(),
            "the Operator and a Host draw no row from the Caller's gate"
        );
    }
    // A Caller's own key answers its row.
    let caller = w.caller(credentials.run_key());
    let child = child.clone();
    let (answer, _) = w
        .registry
        .run_job(move |store| {
            super::keys::caller_check(store, &caller, &child)
                .map(|row| (row, super::ops::RunChanges::default()))
        })
        .unwrap();
    assert_eq!(answer.map(|row| row.run_id), Some(child_original));
}

#[test]
fn the_key_index_reloads_at_open_and_revocations_survive_a_reopen() {
    let w = world();
    let (child, live) = w.operator_child();
    let (_, revoked) = w.operator_child();
    w.supervisor
        .revoke_run_keys(&w.registry, revoked.run_id(), false)
        .unwrap();
    let base = w.state.path().to_path_buf();
    let World {
        state, registry, ..
    } = w;
    drop(registry);
    let reopened = Registry::open(Some(base)).unwrap();
    let snapshot = reopened.run_snapshot();
    let live_hash = hash_presented(live.run_key());
    let entry = snapshot.key(&live_hash).expect("the live key reloads");
    assert_eq!(entry.run_id, child);
    assert!(snapshot.key(&hash_presented(revoked.run_key())).is_none());
    assert_eq!(snapshot.keys.len(), 1, "refresh credentials never load");
    drop(state);
}

#[test]
fn two_tokens_sharing_a_token_id_are_recorded_and_authenticated_independently() {
    // R1.3: the token id is a label — force a collision and both tokens
    // still resolve by their full hash, to their own Runs.
    let w = world();
    test_seams::force_token_id(Some("abcdefabcdef"));
    let a = mint(TokenClass::RunKey).unwrap();
    let b = mint(TokenClass::RunKey).unwrap();
    test_seams::force_token_id(None);
    assert_ne!(a.secret().expose_secret(), b.secret().expose_secret());
    let (a_run, _) = w.operator_child();
    let (b_run, _) = w.operator_child();
    for (token, run) in [(&a, &a_run), (&b, &b_run)] {
        let stub = token.stub();
        let run = run.clone();
        let publisher = std::sync::Arc::clone(w.registry.run_publisher());
        w.registry
            .writer
            .call(move |ctx| {
                let record = ctx.store().run_record(&run)?.unwrap();
                let mut changes = ops::RunChanges::default();
                // The forced id rides the row (a label, not a key).
                ctx.store().insert_token(&crate::ports::TokenRow {
                    hash: stub.hash,
                    token_id: "abcdefabcdef".to_string(),
                    class: TokenClass::RunKey,
                    run_id: record.run_id.clone(),
                    launch_generation: None,
                    paired_hash: None,
                    issued_by_hash: None,
                    custody_eligible: false,
                    state: TokenState::Active,
                    issued_at: "t".to_string(),
                    revoked_at: None,
                    revoke_cause: None,
                })?;
                changes.keys.push(super::snapshot::KeyChange::Add(
                    stub.hash,
                    super::snapshot::KeyEntry {
                        class: TokenClass::RunKey,
                        run_id: record.run_id.clone(),
                        token_id: "abcdefabcdef".to_string(),
                        launch_generation: None,
                        custody_eligible: false,
                        process_owner: false,
                    },
                ));
                ops::commit(ctx, &publisher, changes)
            })
            .unwrap();
    }
    assert_eq!(w.authenticate(a.secret()).unwrap().run_id, a_run);
    assert_eq!(w.authenticate(b.secret()).unwrap().run_id, b_run);
    // Revoking one by its hash leaves the other.
    w.supervisor
        .revoke_run_keys(&w.registry, &a_run, false)
        .unwrap();
    assert!(w.authenticate(a.secret()).is_none());
    assert!(w.authenticate(b.secret()).is_some());
}

#[test]
fn a_recovery_event_has_no_subject_run() {
    let w = world();
    let event = EngineEvent::Recovery(crate::domain::recovery::RecoveryEvent {
        schema_version: crate::domain::recovery::RECOVERY_SCHEMA_VERSION,
        change: crate::domain::recovery::RecoveryChange::Recovered,
        posture: crate::domain::recovery::RecoveryPosture::Off,
        runs_adopted: 0,
        runs_detached: 0,
        runs_cleaned: 1,
        calls_closed_crash: 0,
        calls_closed_recovered: 0,
        shims_lost: 0,
        at: "2026-11-14T00:00:00Z".into(),
    });
    assert_eq!(w.registry.event_subject_run(&event), None);
    assert!(matches!(
        super::snapshot::subject_labels(&w.registry.run_snapshot(), &event),
        super::snapshot::SubjectLabels::NoSubject
    ));
}

#[test]
fn the_snapshot_subject_of_a_credential_event_is_its_run() {
    let w = world();
    let (child, _) = w.operator_child();
    let event = w.credential_events().pop().unwrap();
    let event = EngineEvent::Credential(Box::new(event));
    assert_eq!(w.registry.event_subject_run(&event), Some(child.clone()));
    match super::snapshot::subject_labels(&w.registry.run_snapshot(), &event) {
        super::snapshot::SubjectLabels::Found(_) => {}
        other => panic!("expected the Run in the snapshot, got {other:?}"),
    }
}

#[test]
fn the_selector_reads_answer_from_the_published_snapshot_before_the_store() {
    // Cites int-n68abx#ac3.
    // Story 21-5's two snapshot-first reads, with a snapshot that deliberately
    // disagrees with the store (the store's copy of the Run is removed out of
    // band and the snapshot is published ahead of it): a Transition's subject
    // is the snapshot's live owner, and a snapshotted Run's labels come from
    // the snapshot — neither read falls through to the store for a Run the
    // snapshot already lists.
    let World {
        state,
        registry,
        root,
        ..
    } = world();
    drop(registry);
    // The reopen's initial publish loads the instance's open process-owning Run.
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let instance = InstanceName::new(INSTANCE).unwrap();
    let owner = registry
        .run_snapshot()
        .owner_of(INSTANCE)
        .map(|entry| entry.record.run_id.clone());
    assert_eq!(owner, Some(root.clone()), "the owner is in the snapshot");
    let transition = EngineEvent::Transition(crate::domain::TransitionEvent::new(
        INSTANCE,
        LifecycleState::Starting,
        LifecycleState::Running,
        crate::domain::TransitionCause::AdapterReady,
        "t",
    ));
    assert_eq!(
        registry.event_subject_run(&transition),
        Some(root.clone()),
        "a Transition belongs to its instance's live owner"
    );
    // The store's copy of the owner is removed out of band, so the two reads'
    // SOURCE is observable (the store's own reads would answer nothing).
    let gone = root.clone();
    registry
        .writer
        .call(move |ctx| {
            ctx.store().execute_batch_for_test(&format!(
                "DELETE FROM runs WHERE run_id = '{}';",
                gone.as_str()
            ));
            Ok(())
        })
        .unwrap();
    let newest = registry
        .store
        .snapshot(|store| store.latest_process_run(&instance))
        .unwrap();
    assert!(newest.is_none(), "the store no longer holds the owner");
    assert_eq!(
        registry.event_subject_run(&transition),
        Some(root.clone()),
        "the snapshot's live owner answers before the store"
    );
    // The snapshot carries a label the store does not.
    let label = Label::bound("team", "platform");
    let snapshot = registry.run_snapshot();
    let entry = snapshot.run(&root).expect("the owner is in the snapshot");
    let ahead = super::snapshot::RunEntry {
        labels: vec![label.clone()],
        ..entry.as_ref().clone()
    };
    std::sync::Arc::clone(registry.run_publisher()).publish_changes(vec![ahead], Vec::new());
    let stored = registry
        .store
        .snapshot(|store| store.run_labels(&root))
        .unwrap();
    assert!(
        stored.is_empty(),
        "the store carries no label for the owner"
    );
    assert_eq!(
        registry.run_current_labels(&root).unwrap(),
        Some(vec![label]),
        "a snapshotted Run's labels come from the snapshot"
    );
}

#[test]
fn a_callers_open_time_ceilings_land_in_the_caller_layer_and_only_tighten() {
    // A Caller's ceilings at open must never become the child's Operator/Host
    // layer (which outranks every Policy, the default included).
    let w = world();
    let (child, credentials) = w.operator_child();
    let caller = w.caller(credentials.run_key());
    let mut request = ChildRunRequest::under(RunParent::Run(child.clone()));
    request.limits = RunLimits {
        token_per_run: Some(700),
        ..RunLimits::default()
    };
    let opened = w
        .supervisor
        .open_child_run_as(&w.registry, caller, request)
        .unwrap();
    let id = opened.view.record.run_id;
    let reader = w.registry.reader();
    assert_eq!(reader.run_limits(&id).unwrap(), RunLimits::default());
    assert_eq!(
        reader.run_caller_limits(&id).unwrap().token_per_run,
        Some(700)
    );
    let resolution = w.registry.run_view(&id).unwrap().policy.unwrap();
    assert_eq!(resolution.tokens.per_run, Some(700));
    assert_eq!(resolution.sources.tokens_per_run, LimitSource::Caller);
    // The Operator's open keeps writing the Run layer.
    let mut request = ChildRunRequest::under(RunParent::Run(child));
    request.limits = RunLimits {
        token_per_run: Some(700),
        ..RunLimits::default()
    };
    let opened = w
        .supervisor
        .open_child_run_as(&w.registry, RunActor::Operator, request)
        .unwrap();
    assert_eq!(
        reader
            .run_limits(&opened.view.record.run_id)
            .unwrap()
            .token_per_run,
        Some(700)
    );
}

impl World {
    /// The stored row of a presented token.
    fn token_row(&self, presented: &crate::domain::SecretString) -> crate::ports::TokenRow {
        let hash = hash_presented(presented);
        self.registry
            .store
            .snapshot(|store| store.token(&hash))
            .unwrap()
            .expect("a row")
    }

    /// Trade `presented` at the job level.
    fn refresh(
        &self,
        presented: &crate::domain::SecretString,
    ) -> Result<crate::domain::IssuedCredentials, RunError> {
        self.supervisor
            .refresh_credentials(&self.registry, presented)
    }
}

/// One supervised launch whose Adapter maps a refresh variable: the Run
/// kept, and its Run Key and refresh credential committed with the record's
/// generation. Returns (run key, refresh credential).
fn launch_pair(w: &World, run: &RunId) -> (crate::domain::MintedToken, crate::domain::MintedToken) {
    let key = mint(TokenClass::RunKey).unwrap();
    let refresh = mint(TokenClass::Refresh).unwrap();
    let (key_stub, refresh_stub) = (key.stub(), refresh.stub());
    let publisher = std::sync::Arc::clone(w.registry.run_publisher());
    let r = run.clone();
    w.registry
        .writer
        .call(move |ctx| {
            use crate::ports::RunStore as _;
            let generation = ctx
                .store()
                .bump_launch_generation(&InstanceName::new(INSTANCE).unwrap())?;
            let changes = ops::issue_launch(
                ctx.store(),
                &r,
                generation,
                LaunchCredentials {
                    key: key_stub,
                    refresh: Some(refresh_stub),
                },
                "t",
            )?;
            ops::commit(ctx, &publisher, changes)
        })
        .unwrap();
    (key, refresh)
}

/// Review 2, L1: a Caller's open re-reads its key in the job on EVERY path.
/// A key revoked in flight is refused even when the parent it names does
/// not resolve — and so before a retried external id could answer with
/// the existing Run.
#[test]
fn a_callers_open_rechecks_its_key_even_when_the_parent_does_not_resolve() {
    let w = world();
    let (child, credentials) = w.operator_child();
    let stale = w.caller(credentials.run_key());
    let with_id = |parent: RunParent| {
        let mut request = ChildRunRequest::under(parent);
        request.external_id = Some("job-retry".to_string());
        request
    };
    let opened = w
        .supervisor
        .open_child_run_as(
            &w.registry,
            stale.clone(),
            with_id(RunParent::Run(child.clone())),
        )
        .unwrap();
    // While the key is live, a retry naming an instance with no open Run
    // still finds the Run its own binding holds.
    let retried = w
        .supervisor
        .open_child_run_as(
            &w.registry,
            stale.clone(),
            with_id(RunParent::Instance("nope".to_string())),
        )
        .unwrap();
    assert_eq!(retried.view.record.run_id, opened.view.record.run_id);
    // The key is revoked between authentication and the job.
    w.supervisor
        .revoke_run_keys(&w.registry, &child, false)
        .unwrap();
    let runs = w.registry.open_runs().unwrap().len();
    let events = w.credential_events().len();
    for parent in [
        RunParent::Instance("nope".to_string()),
        RunParent::Instance("not a valid name!".to_string()),
        RunParent::Run(RunId::from_wire("run_missing")),
        RunParent::Run(child.clone()),
    ] {
        let err = w
            .supervisor
            .open_child_run_as(&w.registry, stale.clone(), with_id(parent.clone()))
            .unwrap_err();
        assert_eq!(err.code(), "credential-revoked", "{parent:?}");
    }
    assert_eq!(w.registry.open_runs().unwrap().len(), runs);
    assert_eq!(w.credential_events().len(), events);
}

/// Review 2, L2: a used refresh credential's reuse revokes only its own
/// launch generation. A credential of an exited launch that somehow stayed
/// `retired` (its exit's revocation is the first line, the next launch's
/// the second) raises the Anomaly but never revokes the live launch's key.
#[test]
fn a_stale_refresh_credential_of_an_exited_launch_never_revokes_the_live_launch() {
    let w = world();
    let run = w.root.clone();
    let (_, first_refresh) = launch_pair(&w, &run);
    w.refresh(first_refresh.secret()).unwrap();
    let (live_key, live_refresh) = launch_pair(&w, &run);
    // Both lines of defence took the used credential out; put it back to
    // `retired` to prove the third.
    let literal: String = hash_presented(first_refresh.secret())
        .as_bytes()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    w.registry
        .writer
        .call(move |ctx| {
            ctx.store().execute_batch_for_test(&format!(
                "UPDATE tokens SET state = 'retired' WHERE token_hash = X'{literal}'"
            ));
            Ok(())
        })
        .unwrap();
    assert_eq!(w.token_state(first_refresh.secret()), TokenState::Retired);
    let err = w.refresh(first_refresh.secret()).unwrap_err();
    assert_eq!(err.code(), "credential-revoked");
    assert!(w.run(&run).anomalies.contains(&Anomaly::CredentialReuse));
    assert!(
        w.authenticate(live_key.secret()).is_some(),
        "the live launch keeps its key"
    );
    assert_eq!(w.token_state(live_refresh.secret()), TokenState::Active);
    assert_eq!(w.token_state(first_refresh.secret()), TokenState::Revoked);
}

/// Review 1, L4 (the remainder): a used refresh credential leaves service
/// with the credentials it belonged to — at its launch's exit, at a
/// relaunch whose exit was never recorded, at its Run's end, under the
/// Operator's cascade, and when it is seen in a URL (which is reuse, so the
/// rotated pair goes too and the Anomaly is raised). Presented afterwards it
/// is a plain refusal, never a reuse that revokes a live pair.
#[test]
fn a_used_refresh_credential_leaves_service_wherever_its_credentials_do() {
    use crate::domain::LifecycleState;
    let used = |w: &World, presented: &crate::domain::SecretString, cause: &str| {
        let row = w.token_row(presented);
        assert_eq!(row.state, TokenState::Revoked, "{cause}");
        assert_eq!(row.revoke_cause.as_deref(), Some(cause));
    };

    // The launch's exit.
    let w = world();
    let run = w.root.clone();
    let (_, refresh) = launch_pair(&w, &run);
    w.refresh(refresh.secret()).unwrap();
    transition(&w, LifecycleState::Failed, RunFate::Relaunching);
    used(&w, refresh.secret(), "process-exited");
    let (next, _) = launch_pair(&w, &run);
    assert_eq!(
        w.refresh(refresh.secret()).unwrap_err().code(),
        "credential-revoked"
    );
    assert!(w.authenticate(next.secret()).is_some());
    assert!(!w.run(&run).anomalies.contains(&Anomaly::CredentialReuse));

    // A relaunch whose exit was never recorded.
    let w = world();
    let run = w.root.clone();
    let (_, refresh) = launch_pair(&w, &run);
    w.refresh(refresh.secret()).unwrap();
    launch_pair(&w, &run);
    used(&w, refresh.secret(), "process-exited");

    // The Run's end.
    let w = world();
    let (child, first) = w.operator_child();
    w.refresh(first.refresh_credential()).unwrap();
    w.supervisor
        .close_run_as(&w.registry, RunActor::Operator, &child)
        .unwrap();
    used(&w, first.refresh_credential(), "run-ended");

    // The Operator's cascade reaches a descendant's used credential.
    let w = world();
    let (child, credentials) = w.operator_child();
    let grandchild = w
        .open(w.caller(credentials.run_key()), &child)
        .unwrap()
        .credentials
        .unwrap();
    let rotated = w.refresh(grandchild.refresh_credential()).unwrap();
    w.supervisor
        .revoke_run_keys(&w.registry, &child, true)
        .unwrap();
    used(&w, grandchild.refresh_credential(), "operator-cascade");
    assert!(w.authenticate(rotated.run_key()).is_none());

    // Seen in a URL.
    let w = world();
    let (child, first) = w.operator_child();
    let rotated = w.refresh(first.refresh_credential()).unwrap();
    let count = w
        .supervisor
        .revoke_exposed(
            &w.registry,
            &[crate::domain::SecretString::new(
                first.refresh_credential().expose_secret(),
            )],
        )
        .unwrap();
    // Review 3, N3: a used refresh credential in a URL is reuse evidence,
    // not a quiet revocation (which would let a thief who already rotated
    // it disarm the detection with one unauthenticated request). Its
    // launch's live pair goes, the reuse is recorded and the Anomaly raised.
    assert_eq!(count, 3, "the used credential and the rotated pair");
    used(&w, first.refresh_credential(), "exposed-in-url");
    assert!(w.authenticate(rotated.run_key()).is_none());
    assert_eq!(
        w.token_state(rotated.refresh_credential()),
        TokenState::Revoked
    );
    assert!(w.run(&child).anomalies.contains(&Anomaly::CredentialReuse));
    let reuse: Vec<_> = w
        .credential_events()
        .into_iter()
        .filter(|e| e.change == CredentialChange::ReuseDetected)
        .collect();
    assert_eq!(reuse.len(), 1);
    assert_eq!(reuse[0].cause.as_deref(), Some("exposed-in-url"));
    // Afterwards the value is out of service: presenting it changes nothing.
    assert_eq!(
        w.refresh(first.refresh_credential()).unwrap_err().code(),
        "credential-revoked"
    );
}
