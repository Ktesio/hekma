//! Integration tests for Phase 4A FinOps:
//! - Default Policy remains empty (AD-8 / Ruling A3)
//! - One-command opt-in pricing catalog load (`load_pricing_catalog`) with
//!   `--overwrite` and `--dry-run`, prefix/family matching, and `catalog` provenance
//! - Rolling UTC window limits & binding-level cumulative caps
//! - Extended rate tiers (`cache_write`, `reasoning`) & `subscribe_metrics`

use hekma_engine::{
    builtin_catalog, Engine, Micros, PriceProvenance, Rate, RateTiers, WindowBudget,
    WindowScopeKind, BUILTIN_CATALOG_NAME, BUILTIN_CATALOG_VERSION, DEFAULT_POLICY_NAME,
};

#[test]
fn default_policy_starts_empty_and_opt_in_catalog_loads_with_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(dir.path().to_path_buf())).unwrap();
    let b = engine.blocking();

    // Ruling A3 / AD-8: default Policy ships empty (zero invented prices).
    let default_before = b.policy(DEFAULT_POLICY_NAME).unwrap();
    assert!(
        default_before.rates.is_empty(),
        "default policy must start with zero invented rates"
    );

    // Dry-run previews without modifying state.
    let preview = b
        .load_pricing_catalog(DEFAULT_POLICY_NAME, BUILTIN_CATALOG_NAME, false, true)
        .unwrap();
    assert!(preview.dry_run);
    assert_eq!(preview.added, builtin_catalog().len());
    assert_eq!(preview.catalog_version, BUILTIN_CATALOG_VERSION);
    assert!(b.policy(DEFAULT_POLICY_NAME).unwrap().rates.is_empty());

    // Live load adds all entries with `Catalog` provenance.
    let loaded = b
        .load_pricing_catalog(DEFAULT_POLICY_NAME, BUILTIN_CATALOG_NAME, false, false)
        .unwrap();
    assert!(!loaded.dry_run);
    assert_eq!(loaded.added, builtin_catalog().len());
    assert_eq!(loaded.updated, 0);
    assert_eq!(loaded.skipped, 0);

    let default_after = b.policy(DEFAULT_POLICY_NAME).unwrap();
    assert_eq!(default_after.rates.len(), builtin_catalog().len());

    // Re-running without overwrite skips all existing entries.
    let second = b
        .load_pricing_catalog(DEFAULT_POLICY_NAME, BUILTIN_CATALOG_NAME, false, false)
        .unwrap();
    assert_eq!(second.added, 0);
    assert_eq!(second.skipped, builtin_catalog().len());

    // Re-running with overwrite updates all entries.
    let third = b
        .load_pricing_catalog(DEFAULT_POLICY_NAME, BUILTIN_CATALOG_NAME, true, false)
        .unwrap();
    assert_eq!(third.updated, builtin_catalog().len());

    // Rate tiers carry Catalog provenance & extended Anthropic cache_write tier.
    let tiers = b.get_policy_rate_tiers(DEFAULT_POLICY_NAME).unwrap();
    let sonnet = tiers.get("claude-sonnet-4").expect("claude-sonnet-4 tier");
    assert_eq!(sonnet.provenance, PriceProvenance::Catalog);
    assert_eq!(sonnet.cache_write_micros_per_1m, Some(3_750_000));

    // Unknown catalog is cleanly refused.
    assert!(b
        .load_pricing_catalog(DEFAULT_POLICY_NAME, "unknown-catalog", false, false)
        .is_err());
}

#[test]
fn policy_window_limits_rate_tiers_and_window_usage_round_trip_through_engine() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(dir.path().to_path_buf())).unwrap();
    let b = engine.blocking();

    let mut wb = WindowBudget::none();
    wb.hourly_tokens = Some(10_000);
    wb.daily_dollars_micros = Some(Micros(5_000_000));
    wb.binding_cumulative_dollars_micros = Some(Micros(25_000_000));
    b.set_policy_window_limits(DEFAULT_POLICY_NAME, wb).unwrap();
    assert_eq!(b.get_policy_window_limits(DEFAULT_POLICY_NAME).unwrap(), wb);

    let custom_tier = RateTiers::from_rate(Rate::new(2_000_000, 8_000_000))
        .with_cache_write(2_500_000)
        .with_reasoning(16_000_000);
    b.set_policy_rate_tier(DEFAULT_POLICY_NAME, "custom-model", custom_tier)
        .unwrap();
    let tiers = b.get_policy_rate_tiers(DEFAULT_POLICY_NAME).unwrap();
    let read_back = tiers.get("custom-model").unwrap();
    assert_eq!(read_back.cache_write_micros_per_1m, Some(2_500_000));
    assert_eq!(read_back.reasoning_micros_per_1m, Some(16_000_000));

    let usage = b.window_usage(WindowScopeKind::Binding, "team-x").unwrap();
    assert_eq!(usage.hourly_tokens, 0);
    assert_eq!(usage.cumulative_cost, Micros::ZERO);

    // Metrics subscription is lock-free and sync on Engine.
    let _rx = engine.subscribe_metrics();

    // AI-55 H5: dry-run catalog load on a non-default Policy is refused immediately.
    let mut create_change = hekma_engine::PolicyChange {
        name: "team-a".to_string(),
        selector: Some(hekma_engine::Selector::parse("team=a").unwrap()),
        set: hekma_engine::PolicyLimits::default(),
        clear: Vec::new(),
        rates: std::collections::BTreeMap::new(),
    };
    create_change.set.tokens_per_run = Some(50_000);
    b.create_policy(create_change, false).unwrap();
    assert!(
        b.load_pricing_catalog("team-a", BUILTIN_CATALOG_NAME, false, true)
            .is_err(),
        "dry-run catalog load must reject non-default policies"
    );
}

#[test]
fn window_breach_commits_breach_event_without_corrupting_run_latches_or_ps() {
    // AI-55 C1 + C2 + C4: register an instance, configure an hourly token cap
    // via Policy + instance config, commit telemetry usage crossing the cap on
    // an open Run, and verify NO CorruptRow on list_runs / subsequent commits,
    // plus durable BudgetBreachEvent persistence.
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(dir.path().to_path_buf())).unwrap();
    let b = engine.blocking();

    let mut wb = WindowBudget::none();
    wb.hourly_tokens = Some(100);
    b.set_policy_window_limits(DEFAULT_POLICY_NAME, wb).unwrap();

    // Create a binding + announce a wire Run so we can push real usage via
    // ingest_telemetry crossing the hourly cap.
    b.create_binding(hekma_engine::BindingSpec {
        name: "team-wire".to_string(),
        prefix: "/team-wire".to_string(),
        upstream: "https://api.openai.com".to_string(),
        labels: vec![("team".to_string(), "core".to_string())],
        custodied_key: None,
        identity_headers: None,
    })
    .unwrap();
    let issued = b
        .issue_binding_credential("team-wire", hekma_engine::BindingCredentialClass::Announce)
        .unwrap();
    let cred = match b.announce_credential(issued.token.expose_secret()).unwrap() {
        hekma_engine::AnnounceCredentialState::Active(c) => c,
        other => panic!("expected active announce credential, got {other:?}"),
    };

    let mut events_rx = engine.subscribe();
    let mut metrics_rx = engine.subscribe_metrics();
    let intake = b
        .ingest_telemetry(hekma_engine::TelemetryReport {
            credential: cred.clone(),
            external_id: "ext-window-1".to_string(),
            labels: Vec::new(),
            points: vec![
                hekma_engine::TelemetryPoint {
                    token_type: hekma_engine::TelemetryTokenType::Input,
                    value: 80,
                    model: None,
                },
                hekma_engine::TelemetryPoint {
                    token_type: hekma_engine::TelemetryTokenType::Output,
                    value: 50,
                    model: None,
                },
            ],
        })
        .unwrap();
    assert!(matches!(
        intake,
        hekma_engine::TelemetryOutcome::Committed { .. }
    ));

    // AI-55 C1: list_runs (hekma ps / GET /v0/runs) MUST succeed with zero CorruptRow!
    let listed = b
        .list_runs(hekma_engine::ListRunsQuery {
            view: hekma_engine::ListingView::All,
            selector: None,
            after: None,
            limit: 50,
        })
        .unwrap();
    assert_eq!(listed.items.len(), 1);
    assert!(
        listed.items[0]
            .record
            .anomalies
            .contains(&hekma_engine::Anomaly::Breach),
        "window breach must raise Anomaly::Breach on the Run"
    );

    // Window usage totals reflect the 130 committed tokens on the binding.
    let totals = b
        .window_usage(WindowScopeKind::Binding, "team-wire")
        .unwrap();
    assert_eq!(totals.hourly_tokens, 130);
    assert_eq!(totals.daily_tokens, 130);

    // AI-55 C2: a real BudgetBreachEvent was committed durably to the outbox
    // (FR-21) AND published to live subscribers + WindowBreach metric emitted.
    let batch = b.export_events(None, 50).unwrap();
    assert!(
        batch
            .events
            .iter()
            .any(|e| matches!(e.event, hekma_engine::EngineEvent::BudgetBreach(_))),
        "window breach must commit BudgetBreachEvent to durable outbox"
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut saw_breach_event = false;
    let mut saw_window_metric = false;
    while std::time::Instant::now() < deadline && (!saw_breach_event || !saw_window_metric) {
        while let Ok(ev) = events_rx.try_recv() {
            if matches!(ev, hekma_engine::EngineEvent::BudgetBreach(_)) {
                saw_breach_event = true;
            }
        }
        while let Ok(obs) = metrics_rx.try_recv() {
            if matches!(obs, hekma_engine::MetricObservation::WindowBreach { .. }) {
                saw_window_metric = true;
            }
        }
        if !saw_breach_event || !saw_window_metric {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    assert!(
        saw_breach_event,
        "window breach must publish BudgetBreachEvent"
    );
    assert!(
        saw_window_metric,
        "window breach must publish WindowBreach metric"
    );

    // Second usage commit in the same hour MUST also succeed (no CorruptRow,
    // latch prevents duplicate breach emission for the same hour bucket).
    let second = b
        .ingest_telemetry(hekma_engine::TelemetryReport {
            credential: cred,
            external_id: "ext-window-1".to_string(),
            labels: Vec::new(),
            points: vec![hekma_engine::TelemetryPoint {
                token_type: hekma_engine::TelemetryTokenType::Input,
                value: 140,
                model: None,
            }],
        })
        .unwrap();
    assert!(matches!(
        second,
        hekma_engine::TelemetryOutcome::Committed { .. }
    ));
    let totals2 = b
        .window_usage(WindowScopeKind::Binding, "team-wire")
        .unwrap();
    assert_eq!(totals2.hourly_tokens, 190);
}
