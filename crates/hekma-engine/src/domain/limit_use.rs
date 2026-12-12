//! How much of each configured limit is used, and which limit is tightest:
//! the data behind every budget meter (`hekma agent list`, `hekma ps`,
//! `agent show`, `budget show`, and later `hekma top`).
//!
//! Picking the tightest limit is budget logic, so it lives here and the CLI
//! only draws what it is given. A [`BudgetView`] alone knows each scope's
//! ceiling and what is left of it (saturating at zero), so a scope it reads
//! as exhausted reads `used == limit`: it cannot say by how much a limit was
//! passed. [`BudgetView::limit_uses_with`] takes the real totals (a
//! [`ScopeUsage`], built from a [`UsageView`] or a Run's usage) so a meter
//! can show an overrun.

use serde::{Deserialize, Serialize};

use super::budget::BreachScope;
use super::cost::Micros;
use super::event::BreachDimension;
use super::fleet::{BudgetView, UsageView};
use super::runs::RunUsage;

/// One configured limit and how much of it is used. Tokens count tokens;
/// dollars count micro-dollars (render them through `render_dollars*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitUse {
    /// `tokens` or `dollars`.
    pub dimension: BreachDimension,
    /// `per-run` or `cumulative`.
    pub scope: BreachScope,
    /// What is used: tokens, or micro-dollars. Above `limit` when the limit
    /// was passed and the real total is known.
    pub used: u64,
    /// The ceiling, in the same unit.
    pub limit: u64,
}

impl LimitUse {
    /// The use is past the ceiling.
    pub fn is_over(&self) -> bool {
        self.used > self.limit
    }

    /// What is left before the ceiling (zero once reached or passed).
    pub fn left(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }

    /// By how much the ceiling was passed (zero when it was not).
    pub fn over_by(&self) -> u64 {
        self.used.saturating_sub(self.limit)
    }

    /// The tightest of `uses`: the largest share of its ceiling used. A
    /// zero ceiling is the tightest of all; a tie goes to the first, in
    /// [`BudgetView::limit_uses`]'s order. `None` for no limits.
    pub fn tightest_of(uses: &[LimitUse]) -> Option<LimitUse> {
        uses.iter()
            .copied()
            .reduce(|best, next| if tighter(&next, &best) { next } else { best })
    }
}

/// `a` uses a strictly larger share of its ceiling than `b` (compared by
/// cross-multiplication, so no rounding and no overflow).
fn tighter(a: &LimitUse, b: &LimitUse) -> bool {
    match (a.limit, b.limit) {
        (0, 0) => a.used > b.used,
        (0, _) => true,
        (_, 0) => false,
        (a_limit, b_limit) => {
            u128::from(a.used) * u128::from(b_limit) > u128::from(b.used) * u128::from(a_limit)
        }
    }
}

/// The real totals each scope is measured against, when known: the
/// current Run's and the lifetime's tokens and derived cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScopeUsage {
    /// Tokens (input plus output) in the per-run scope.
    pub per_run_tokens: Option<u64>,
    /// Tokens (input plus output) in the cumulative scope.
    pub cumulative_tokens: Option<u64>,
    /// The derived cost in the per-run scope.
    pub per_run_cost: Option<Micros>,
    /// The derived cost in the cumulative scope.
    pub cumulative_cost: Option<Micros>,
}

impl From<&UsageView> for ScopeUsage {
    /// An instance's totals: its current Run and its lifetime. The costs
    /// are known only when a Rate prices them.
    fn from(usage: &UsageView) -> Self {
        Self {
            per_run_tokens: Some(
                usage
                    .current_run_input_tokens
                    .saturating_add(usage.current_run_output_tokens),
            ),
            cumulative_tokens: Some(
                usage
                    .cumulative_input_tokens
                    .saturating_add(usage.cumulative_output_tokens),
            ),
            per_run_cost: usage.current_run_dollars,
            cumulative_cost: usage.cumulative_dollars,
        }
    }
}

impl ScopeUsage {
    /// A Run's totals: its subtree for the per-run scope, and its
    /// instance's lifetime for the cumulative scope when the row carries it
    /// (process-owning rows only).
    pub fn of_run(subtree: &RunUsage, cumulative: Option<&RunUsage>) -> Self {
        let tokens = |usage: &RunUsage| usage.input_tokens.saturating_add(usage.output_tokens);
        Self {
            per_run_tokens: Some(tokens(subtree)),
            cumulative_tokens: cumulative.map(tokens),
            per_run_cost: Some(subtree.cost_micros),
            cumulative_cost: cumulative.map(|usage| usage.cost_micros),
        }
    }
}

fn micros(value: Micros) -> u64 {
    value.get().max(0) as u64
}

impl BudgetView {
    /// Every configured limit and its use, in a fixed order: tokens per
    /// run, tokens cumulative, dollars per run, dollars cumulative. A scope
    /// the view carries no ceiling for is left out. The use is read back
    /// from what is left (`limit - remaining`), so an exhausted scope reads
    /// exactly its ceiling; [`Self::limit_uses_with`] shows an overrun.
    pub fn limit_uses(&self) -> Vec<LimitUse> {
        self.limit_uses_with(&ScopeUsage::default())
    }

    /// [`Self::limit_uses`], measured against the real totals in `usage`
    /// where they are known (so a passed limit reads above its ceiling),
    /// and against what is left where they are not.
    pub fn limit_uses_with(&self, usage: &ScopeUsage) -> Vec<LimitUse> {
        let scope =
            |dimension, scope, limit: Option<u64>, remaining: Option<u64>, real: Option<u64>| {
                limit.map(|limit| LimitUse {
                    dimension,
                    scope,
                    used: real.unwrap_or_else(|| limit.saturating_sub(remaining.unwrap_or(limit))),
                    limit,
                })
            };
        [
            scope(
                BreachDimension::Tokens,
                BreachScope::PerRun,
                self.per_run_limit,
                self.per_run_remaining,
                usage.per_run_tokens,
            ),
            scope(
                BreachDimension::Tokens,
                BreachScope::Cumulative,
                self.cumulative_limit,
                self.cumulative_remaining,
                usage.cumulative_tokens,
            ),
            scope(
                BreachDimension::Dollars,
                BreachScope::PerRun,
                self.per_run_cost_cap.map(micros),
                self.per_run_dollars_remaining.map(micros),
                usage.per_run_cost.map(micros),
            ),
            scope(
                BreachDimension::Dollars,
                BreachScope::Cumulative,
                self.cumulative_cost_cap.map(micros),
                self.cumulative_dollars_remaining.map(micros),
                usage.cumulative_cost.map(micros),
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The tightest configured limit (see [`LimitUse::tightest_of`]), read
    /// from what is left; `None` when the view carries no ceiling.
    pub fn tightest(&self) -> Option<LimitUse> {
        LimitUse::tightest_of(&self.limit_uses())
    }
}

#[cfg(test)]
mod tests {
    use super::super::budget::BreachAction;
    use super::*;

    fn view() -> BudgetView {
        BudgetView {
            per_run_limit: Some(1000),
            per_run_remaining: Some(400),
            cumulative_limit: Some(50_000),
            cumulative_remaining: Some(50_000),
            per_run_cost_cap: Some(Micros(2_500_000)),
            per_run_dollars_remaining: Some(Micros(500_000)),
            cumulative_cost_cap: None,
            cumulative_dollars_remaining: None,
            estimate_label: None,
            breach_action: BreachAction::Pause,
            policies: Vec::new(),
        }
    }

    #[test]
    fn every_configured_limit_reads_its_use_in_a_fixed_order() {
        let uses = view().limit_uses();
        assert_eq!(
            uses,
            [
                LimitUse {
                    dimension: BreachDimension::Tokens,
                    scope: BreachScope::PerRun,
                    used: 600,
                    limit: 1000
                },
                LimitUse {
                    dimension: BreachDimension::Tokens,
                    scope: BreachScope::Cumulative,
                    used: 0,
                    limit: 50_000
                },
                LimitUse {
                    dimension: BreachDimension::Dollars,
                    scope: BreachScope::PerRun,
                    used: 2_000_000,
                    limit: 2_500_000
                },
            ]
        );
        // 80% of the dollar cap beats 60% of the token ceiling.
        assert_eq!(
            view().tightest().map(|tight| tight.dimension),
            Some(BreachDimension::Dollars)
        );
    }

    #[test]
    fn real_totals_show_an_overrun_the_remaining_values_cannot() {
        let mut exhausted = view();
        exhausted.per_run_remaining = Some(0);
        assert_eq!(exhausted.limit_uses()[0].used, 1000);
        assert!(!exhausted.limit_uses()[0].is_over());
        let usage = ScopeUsage {
            per_run_tokens: Some(1040),
            ..ScopeUsage::default()
        };
        let over = exhausted.limit_uses_with(&usage)[0];
        assert_eq!((over.used, over.left(), over.over_by()), (1040, 0, 40));
        assert!(over.is_over());
        // Unknown totals fall back to what is left.
        assert_eq!(exhausted.limit_uses_with(&usage)[1].used, 0);
        assert_eq!(
            LimitUse::tightest_of(&exhausted.limit_uses_with(&usage)),
            Some(over)
        );
    }

    #[test]
    fn the_tightest_limit_breaks_ties_first_and_ranks_a_zero_ceiling_highest() {
        let a = LimitUse {
            dimension: BreachDimension::Tokens,
            scope: BreachScope::PerRun,
            used: 50,
            limit: 100,
        };
        let b = LimitUse {
            scope: BreachScope::Cumulative,
            used: 500,
            limit: 1000,
            ..a
        };
        assert_eq!(LimitUse::tightest_of(&[a, b]), Some(a));
        let zero = LimitUse {
            used: 0,
            limit: 0,
            ..b
        };
        assert_eq!(LimitUse::tightest_of(&[a, zero]), Some(zero));
        assert_eq!(LimitUse::tightest_of(&[zero, a]), Some(zero));
        let zero_used = LimitUse { used: 3, ..zero };
        assert_eq!(LimitUse::tightest_of(&[zero, zero_used]), Some(zero_used));
        assert_eq!(LimitUse::tightest_of(&[]), None);
        assert_eq!(
            LimitUse {
                used: u64::MAX,
                limit: u64::MAX - 1,
                ..a
            }
            .over_by(),
            1
        );
    }

    #[test]
    fn an_instance_usage_measures_both_scopes_and_prices_only_with_a_rate() {
        let usage = UsageView {
            cumulative_input_tokens: 100,
            cumulative_output_tokens: 20,
            current_run_input_tokens: 10,
            current_run_output_tokens: 2,
            cumulative_dollars: Some(Micros(9)),
            current_run_dollars: None,
            estimate_label: None,
            cumulative_cached_tokens: None,
            current_run_cached_tokens: None,
        };
        assert_eq!(
            ScopeUsage::from(&usage),
            ScopeUsage {
                per_run_tokens: Some(12),
                cumulative_tokens: Some(120),
                per_run_cost: None,
                cumulative_cost: Some(Micros(9)),
            }
        );
        let run = |input, cost| RunUsage {
            input_tokens: input,
            output_tokens: 1,
            cached_tokens: None,
            cost_micros: Micros(cost),
            estimate: super::super::cost::EstimateLabel::Estimated,
        };
        assert_eq!(
            ScopeUsage::of_run(&run(9, 4), Some(&run(99, 40))),
            ScopeUsage {
                per_run_tokens: Some(10),
                cumulative_tokens: Some(100),
                per_run_cost: Some(Micros(4)),
                cumulative_cost: Some(Micros(40)),
            }
        );
        assert_eq!(ScopeUsage::of_run(&run(9, 4), None).cumulative_tokens, None);
        // A negative cost (never derived, but representable) counts as zero.
        let mut negative = view();
        negative.per_run_dollars_remaining = Some(Micros(-5));
        assert_eq!(negative.limit_uses()[2].used, 2_500_000);
    }
}
