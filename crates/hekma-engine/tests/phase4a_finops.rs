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
}
