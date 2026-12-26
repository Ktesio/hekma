//! Opt-in versioned model pricing catalog, prefix/family model matching, and
//! richer rate tiers (`cache_write` + `reasoning`) (Phase 4A / PR 4.2, Ruling A3).
//!
//! ## AD-8 & Ruling A3 Invariant
//!
//! The seeded `default` Policy remains **empty** (zero invented prices).
//! Operators opt into the versioned built-in catalog explicitly via
//! `hekma policy load-catalog default builtin` (or `Engine::load_pricing_catalog`),
//! which writes entries with explicit [`PriceProvenance::Catalog`] provenance
//! and never overwrites operator-configured prices unless `--overwrite` is set.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::cost::{Micros, Rate, MICROS_PER_DOLLAR};

/// Version date of the embedded model pricing catalog.
pub const BUILTIN_CATALOG_VERSION: &str = "2026-12";

/// Builtin catalog name accepted by `hekma policy load-catalog <policy> builtin`.
pub const BUILTIN_CATALOG_NAME: &str = "builtin";

const ROUND_HALF_UP_BIAS: u128 = (MICROS_PER_DOLLAR as u128) / 2;

/// Provenance of a derived dollar figure or rate entry (Ruling A3 / AD-8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum PriceProvenance {
    /// Explicitly configured by the operator on the instance or policy.
    #[default]
    Configured,
    /// Loaded from the opt-in versioned pricing catalog (`estimate_label = "catalog"`).
    Catalog,
    /// Provider- or host-confirmed reconciled actual (`estimate_label = "reconciled"`).
    Reconciled,
}

impl PriceProvenance {
    /// Wire / OTLP `hekma.estimate_state` label.
    pub fn as_str(&self) -> &'static str {
        match self {
            PriceProvenance::Configured => "estimated",
            PriceProvenance::Catalog => "catalog",
            PriceProvenance::Reconciled => "reconciled",
        }
    }

    /// Storage label distinguishing `configured` vs `catalog` vs `reconciled`.
    pub fn source_str(&self) -> &'static str {
        match self {
            PriceProvenance::Configured => "configured",
            PriceProvenance::Catalog => "catalog",
            PriceProvenance::Reconciled => "reconciled",
        }
    }

    /// Parse storage or wire label.
    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw {
            "configured" | "estimated" => Some(PriceProvenance::Configured),
            "catalog" => Some(PriceProvenance::Catalog),
            "reconciled" => Some(PriceProvenance::Reconciled),
            _ => None,
        }
    }
}

impl std::fmt::Display for PriceProvenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Extended rate tiers wrapping [`Rate`] with optional cache-write and
/// reasoning token prices plus [`PriceProvenance`].
///
/// Semver-additive: wraps [`Rate`] by composition instead of modifying
/// [`Rate`]'s public fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RateTiers {
    /// Base input / output / cached-read rates (micro-dollars per 1M tokens).
    pub base: Rate,
    /// Optional cache-creation (write) price in micro-dollars per 1M tokens
    /// (e.g. Anthropic 1.25× prompt cache write). When `None`, cache-write
    /// tokens price at `base.input_micros_per_1m` (conservative default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_micros_per_1m: Option<u64>,
    /// Optional reasoning/thinking output token price in micro-dollars per 1M
    /// tokens (e.g. OpenAI `reasoning_tokens` / Gemini `thoughtsTokenCount`).
    /// When `None`, reasoning tokens price at `base.output_micros_per_1m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_micros_per_1m: Option<u64>,
    /// Where this rate came from.
    #[serde(default)]
    pub provenance: PriceProvenance,
}

impl RateTiers {
    /// Wrap a plain [`Rate`] with default provenance and unset extended tiers.
    pub const fn from_rate(base: Rate) -> Self {
        Self {
            base,
            cache_write_micros_per_1m: None,
            reasoning_micros_per_1m: None,
            provenance: PriceProvenance::Configured,
        }
    }

    /// Set cache-write tier price.
    pub const fn with_cache_write(mut self, micros_per_1m: u64) -> Self {
        self.cache_write_micros_per_1m = Some(micros_per_1m);
        self
    }

    /// Set reasoning tier price.
    pub const fn with_reasoning(mut self, micros_per_1m: u64) -> Self {
        self.reasoning_micros_per_1m = Some(micros_per_1m);
        self
    }

    /// Set provenance.
    pub const fn with_provenance(mut self, provenance: PriceProvenance) -> Self {
        self.provenance = provenance;
        self
    }
}

/// Price one token direction using overflow-safe `u128` + round-half-up.
fn per_direction(tokens: u64, price_per_1m: u64) -> i64 {
    let product = (tokens as u128).saturating_mul(price_per_1m as u128);
    let rounded = product
        .saturating_add(ROUND_HALF_UP_BIAS)
        .saturating_div(MICROS_PER_DOLLAR as u128);
    i64::try_from(rounded).unwrap_or(i64::MAX)
}

/// Tier-aware, billing-safe cost derivation supporting cached-read,
/// cache-write, and reasoning token subsets under Hekma's inclusive token
/// invariants (`cached + cache_write <= input`, `reasoning <= output`).
///
/// Any unset tier rate falls back conservatively to its parent direction's
/// base rate (`input_micros_per_1m` / `output_micros_per_1m`).
pub fn cost_micros_tiered(
    input_tokens: u64,
    output_tokens: u64,
    cached_tokens: Option<u64>,
    cache_write_tokens: Option<u64>,
    reasoning_tokens: Option<u64>,
    tiers: &RateTiers,
) -> Micros {
    // Input split: cached_read (if cached rate set) + cache_write (if write rate set)
    // + uncached remainder at base input rate.
    let mut remaining_input = input_tokens;
    let mut input_cost: i64 = 0;

    if let (Some(cached), Some(cached_price)) = (cached_tokens, tiers.base.cached_micros_per_1m) {
        let billed = cached.min(remaining_input);
        remaining_input = remaining_input.saturating_sub(billed);
        input_cost = input_cost.saturating_add(per_direction(billed, cached_price));
    }
    if let (Some(cw), Some(cw_price)) = (cache_write_tokens, tiers.cache_write_micros_per_1m) {
        let billed = cw.min(remaining_input);
        remaining_input = remaining_input.saturating_sub(billed);
        input_cost = input_cost.saturating_add(per_direction(billed, cw_price));
    }
    input_cost = input_cost.saturating_add(per_direction(
        remaining_input,
        tiers.base.input_micros_per_1m,
    ));

    // Output split: reasoning (if reasoning rate set) + standard output remainder.
    let mut remaining_output = output_tokens;
    let mut output_cost: i64 = 0;
    if let (Some(reasoning), Some(r_price)) = (reasoning_tokens, tiers.reasoning_micros_per_1m) {
        let billed = reasoning.min(remaining_output);
        remaining_output = remaining_output.saturating_sub(billed);
        output_cost = output_cost.saturating_add(per_direction(billed, r_price));
    }
    output_cost = output_cost.saturating_add(per_direction(
        remaining_output,
        tiers.base.output_micros_per_1m,
    ));

    Micros(input_cost.saturating_add(output_cost))
}

/// One entry in the embedded versioned pricing catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CatalogEntry {
    pub model: &'static str,
    pub rate: Rate,
    pub cache_write_micros_per_1m: Option<u64>,
    pub reasoning_micros_per_1m: Option<u64>,
    pub catalog_version: &'static str,
}

impl CatalogEntry {
    /// Convert this catalog entry to [`RateTiers`] stamped with
    /// [`PriceProvenance::Catalog`].
    pub const fn to_tiers(&self) -> RateTiers {
        RateTiers {
            base: self.rate,
            cache_write_micros_per_1m: self.cache_write_micros_per_1m,
            reasoning_micros_per_1m: self.reasoning_micros_per_1m,
            provenance: PriceProvenance::Catalog,
        }
    }
}

/// Outcome of loading a pricing catalog into a Policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CatalogLoadOutcome {
    pub policy: String,
    pub catalog: String,
    pub catalog_version: String,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub dry_run: bool,
}

const fn entry(
    model: &'static str,
    input: u64,
    output: u64,
    cached: Option<u64>,
    cache_write: Option<u64>,
    reasoning: Option<u64>,
) -> CatalogEntry {
    CatalogEntry {
        model,
        rate: Rate {
            input_micros_per_1m: input,
            output_micros_per_1m: output,
            cached_micros_per_1m: cached,
        },
        cache_write_micros_per_1m: cache_write,
        reasoning_micros_per_1m: reasoning,
        catalog_version: BUILTIN_CATALOG_VERSION,
    }
}

/// Embedded dated model pricing catalog (`2026-12`), opt-in only (Ruling A3).
///
/// Prices are integer micro-dollars per 1M tokens (`$1.00 = 1_000_000`).
const BUILTIN_ENTRIES: &[CatalogEntry] = &[
    // OpenAI
    entry("gpt-4o", 2_500_000, 10_000_000, Some(1_250_000), None, None),
    entry("gpt-4o-mini", 150_000, 600_000, Some(75_000), None, None),
    entry("gpt-4.1", 2_000_000, 8_000_000, Some(500_000), None, None),
    entry(
        "gpt-4.1-mini",
        400_000,
        1_600_000,
        Some(100_000),
        None,
        None,
    ),
    entry("gpt-4.1-nano", 100_000, 400_000, Some(25_000), None, None),
    entry(
        "o1",
        15_000_000,
        60_000_000,
        Some(7_500_000),
        None,
        Some(60_000_000),
    ),
    entry(
        "o3",
        2_000_000,
        8_000_000,
        Some(500_000),
        None,
        Some(8_000_000),
    ),
    entry(
        "o3-mini",
        1_100_000,
        4_400_000,
        Some(550_000),
        None,
        Some(4_400_000),
    ),
    entry(
        "o4-mini",
        1_100_000,
        4_400_000,
        Some(275_000),
        None,
        Some(4_400_000),
    ),
    // Anthropic Claude (1.25x prompt cache write, 0.1x cache read)
    entry(
        "claude-opus-4",
        15_000_000,
        75_000_000,
        Some(1_500_000),
        Some(18_750_000),
        Some(75_000_000),
    ),
    entry(
        "claude-sonnet-4",
        3_000_000,
        15_000_000,
        Some(300_000),
        Some(3_750_000),
        Some(15_000_000),
    ),
    entry(
        "claude-haiku-4",
        800_000,
        4_000_000,
        Some(80_000),
        Some(1_000_000),
        None,
    ),
    entry(
        "claude-3-7-sonnet",
        3_000_000,
        15_000_000,
        Some(300_000),
        Some(3_750_000),
        Some(15_000_000),
    ),
    entry(
        "claude-3-5-sonnet",
        3_000_000,
        15_000_000,
        Some(300_000),
        Some(3_750_000),
        None,
    ),
    entry(
        "claude-3-5-haiku",
        800_000,
        4_000_000,
        Some(80_000),
        Some(1_000_000),
        None,
    ),
    // Google Gemini
    entry(
        "gemini-2.5-pro",
        1_250_000,
        10_000_000,
        Some(312_500),
        None,
        Some(10_000_000),
    ),
    entry(
        "gemini-2.5-flash",
        300_000,
        2_500_000,
        Some(75_000),
        None,
        Some(2_500_000),
    ),
    entry(
        "gemini-2.0-flash",
        100_000,
        400_000,
        Some(25_000),
        None,
        None,
    ),
    // DeepSeek
    entry(
        "deepseek-chat",
        270_000,
        1_100_000,
        Some(70_000),
        None,
        None,
    ),
    entry(
        "deepseek-reasoner",
        550_000,
        2_190_000,
        Some(140_000),
        None,
        Some(2_190_000),
    ),
];

/// Return the embedded opt-in pricing catalog entries.
pub fn builtin_catalog() -> &'static [CatalogEntry] {
    BUILTIN_ENTRIES
}

/// Look up `model` in a policy's rate table:
/// 1. Exact match wins first.
/// 2. Otherwise, the longest prefix key `k` where `model` starts with `k`
///    followed by a provider tag (`:` / `@`) or a version/date suffix
///    (`-YYYY-MM-DD`, `-YYYYMMDD`, `-latest`, `-preview`, `-vN`, or numeric
///    snapshot segments) wins — so `claude-sonnet-4-5-20260901` resolves to
///    `claude-sonnet-4-5`/`claude-sonnet-4` and `gpt-4.1-2025-04-14` resolves
///    to `gpt-4.1`, while distinct pricing tiers like `o3-pro` or `gpt-4o-mini`
///    NEVER silently fall back to cheaper base models (AD-8 / AI-55 M5).
pub fn resolve_model_rate<'a>(
    rates: &'a BTreeMap<String, Rate>,
    model: &str,
) -> Option<(&'a str, Rate)> {
    if let Some((k, v)) = rates.get_key_value(model) {
        return Some((k.as_str(), *v));
    }
    let mut best: Option<(&'a str, Rate)> = None;
    for (key, rate) in rates {
        if let Some(rest) = model.strip_prefix(key.as_str()) {
            if is_safe_version_suffix(rest) && best.is_none_or(|(prev, _)| key.len() > prev.len()) {
                best = Some((key.as_str(), *rate));
            }
        }
    }
    best
}

fn is_safe_version_suffix(rest: &str) -> bool {
    let Some(first) = rest.as_bytes().first().copied() else {
        return false;
    };
    if matches!(first, b':' | b'@') {
        return rest.len() > 1;
    }
    if first != b'-' {
        return false;
    }
    let tail = &rest[1..];
    if tail.is_empty() {
        return false;
    }
    tail.split('-').all(|seg| {
        if seg.is_empty() {
            return false;
        }
        if seg.bytes().all(|b| b.is_ascii_digit()) {
            return true;
        }
        if seg.eq_ignore_ascii_case("latest")
            || seg.eq_ignore_ascii_case("preview")
            || seg.eq_ignore_ascii_case("exp")
        {
            return true;
        }
        if let Some(v) = seg.strip_prefix('v').or_else(|| seg.strip_prefix('V')) {
            return !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        }
        false
    })
}

/// Look up `model` in combined base + extended tier tables using the same
/// exact-then-longest-delimited-prefix rule as [`resolve_model_rate`].
pub fn resolve_model_rate_tiers<'a>(
    rates: &'a BTreeMap<String, Rate>,
    tiers: &'a BTreeMap<String, RateTiers>,
    model: &str,
) -> Option<(&'a str, RateTiers)> {
    let (matched_key, base_rate) = resolve_model_rate(rates, model)?;
    if let Some(extra) = tiers.get(matched_key) {
        let mut combined = *extra;
        combined.base = base_rate;
        Some((matched_key, combined))
    } else {
        Some((matched_key, RateTiers::from_rate(base_rate)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_model_rate_prefers_exact_then_longest_delimited_prefix() {
        let mut rates = BTreeMap::new();
        rates.insert("gpt-4".to_string(), Rate::new(30_000_000, 60_000_000));
        rates.insert("gpt-4o".to_string(), Rate::new(2_500_000, 10_000_000));
        rates.insert(
            "claude-sonnet-4".to_string(),
            Rate::new(3_000_000, 15_000_000),
        );
        rates.insert(
            "claude-sonnet-4-5".to_string(),
            Rate::new(3_500_000, 16_000_000),
        );

        // Exact match wins.
        let (k, r) = resolve_model_rate(&rates, "gpt-4o").unwrap();
        assert_eq!(k, "gpt-4o");
        assert_eq!(r.input_micros_per_1m, 2_500_000);

        // Dated snapshot matches longest delimited family prefix.
        let (k, r) = resolve_model_rate(&rates, "claude-sonnet-4-5-20260901").unwrap();
        assert_eq!(k, "claude-sonnet-4-5");
        assert_eq!(r.input_micros_per_1m, 3_500_000);

        // Earlier family snapshot resolves to shorter family prefix.
        let (k, _) = resolve_model_rate(&rates, "claude-sonnet-4-20250514").unwrap();
        assert_eq!(k, "claude-sonnet-4");

        // No false substring match (`gpt-4` must NOT match `gpt-4turbo`).
        assert!(resolve_model_rate(&rates, "gpt-4turbo").is_none());

        // Delimiter variants (`:`, `@`) resolve version/tag specifiers.
        let (k, _) = resolve_model_rate(&rates, "gpt-4o:2024-11-20").unwrap();
        assert_eq!(k, "gpt-4o");

        // AI-55 M5 / AD-8: cheaper base models must NEVER match distinct variant tiers.
        rates.insert("o3".to_string(), Rate::new(2_000_000, 8_000_000));
        assert!(
            resolve_model_rate(&rates, "o3-pro").is_none(),
            "o3 must never silently under-bill o3-pro"
        );
        assert!(
            resolve_model_rate(&rates, "gpt-4o-mini").is_none(),
            "gpt-4o must never match distinct tier gpt-4o-mini"
        );
        assert_eq!(
            resolve_model_rate(&rates, "o3-2025-04-16").map(|(k, _)| k),
            Some("o3")
        );
    }

    #[test]
    fn cost_micros_tiered_prices_cache_write_and_reasoning_independently() {
        let tiers = RateTiers::from_rate(Rate::new(3_000_000, 15_000_000).with_cached(300_000))
            .with_cache_write(3_750_000)
            .with_reasoning(30_000_000)
            .with_provenance(PriceProvenance::Catalog);

        // 1M total input = 200k cached ($0.06) + 400k cache_write ($1.50) + 400k uncached ($1.20) = $2.76
        // 1M total output = 500k reasoning ($15.00) + 500k regular ($7.50) = $22.50
        // Total = $25.26 = 25_260_000 micros.
        let cost = cost_micros_tiered(
            1_000_000,
            1_000_000,
            Some(200_000),
            Some(400_000),
            Some(500_000),
            &tiers,
        );
        assert_eq!(cost, Micros(25_260_000));

        // Overflow saturates safely to i64::MAX (never wraps).
        let huge = cost_micros_tiered(u64::MAX, u64::MAX, None, None, None, &tiers);
        assert_eq!(huge, Micros(i64::MAX));
    }

    #[test]
    fn builtin_catalog_is_non_empty_and_well_formed() {
        let entries = builtin_catalog();
        assert!(entries.len() >= 15);
        for e in entries {
            assert!(!e.model.is_empty());
            assert!(e.rate.input_micros_per_1m > 0);
            assert!(e.rate.output_micros_per_1m > 0);
            assert_eq!(e.catalog_version, BUILTIN_CATALOG_VERSION);
            assert_eq!(e.to_tiers().provenance, PriceProvenance::Catalog);
        }

        // Cover version suffix branches (-latest, -preview, -exp, -v2.1, @tag, bad suffixes).
        let mut rates = BTreeMap::new();
        rates.insert(
            "gemini-2.5-pro".to_string(),
            Rate::new(1_250_000, 10_000_000),
        );
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro-latest").is_some());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro-preview").is_some());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro-exp").is_some());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro-v2.1").is_some());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro@2026").is_some());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro-").is_none());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro--2026").is_none());
        assert!(resolve_model_rate(&rates, "gemini-2.5-pro:").is_none());

        // resolve_model_rate_tiers with and without an explicit tier entry.
        let mut tiers = BTreeMap::new();
        assert_eq!(
            resolve_model_rate_tiers(&rates, &tiers, "gemini-2.5-pro-latest")
                .unwrap()
                .1
                .base
                .input_micros_per_1m,
            1_250_000
        );
        tiers.insert(
            "gemini-2.5-pro".to_string(),
            RateTiers::from_rate(Rate::new(1_250_000, 10_000_000))
                .with_reasoning(20_000_000)
                .with_cache_write(2_000_000),
        );
        let (_, resolved) =
            resolve_model_rate_tiers(&rates, &tiers, "gemini-2.5-pro-preview").unwrap();
        assert_eq!(resolved.reasoning_micros_per_1m, Some(20_000_000));
        assert_eq!(resolved.cache_write_micros_per_1m, Some(2_000_000));
        assert!(resolve_model_rate_tiers(&rates, &tiers, "unknown-model").is_none());
    }
}
