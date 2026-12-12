//! The budget pictures every surface shares: the meter cell of a table row
//! (`agent list`, `ps`) and the limits block of a card (`agent show`,
//! `budget show`).
//!
//! The engine decides how much of each limit is used and which limit is
//! tightest ([`hekma_engine::BudgetView::limit_uses_with`],
//! [`LimitUse::tightest_of`]); this module only draws what it is given.
//! Every dollar figure goes through the engine's one currency module
//! (`render_dollars_bare`); the estimate qualifier lives in the column or
//! block header (`est. $`), so a cell never carries a bare unlabelled
//! figure without one above it.

use hekma_engine::{render_dollars_bare, BreachDimension, BreachScope, LimitUse, Micros};

use crate::ui;
use crate::ui::meter::meter;

/// A token count, or micro-dollars through the currency module.
pub(crate) fn amount_text(dimension: BreachDimension, value: u64) -> String {
    match dimension {
        BreachDimension::Tokens => value.to_string(),
        BreachDimension::Dollars => {
            render_dollars_bare(Micros(i64::try_from(value).unwrap_or(i64::MAX))).to_string()
        }
    }
}

/// What is left of a limit (`1000 left`), or by how much it was passed
/// (`over 40`).
pub(crate) fn left_text(limit: &LimitUse) -> String {
    if limit.is_over() {
        format!("over {}", amount_text(limit.dimension, limit.over_by()))
    } else {
        format!("{} left", amount_text(limit.dimension, limit.left()))
    }
}

/// A limit's name in a limits block (`tokens per run`).
pub(crate) fn limit_label(dimension: BreachDimension, scope: BreachScope) -> String {
    let scope = match scope {
        BreachScope::PerRun => "per run",
        BreachScope::Cumulative => "cumulative",
    };
    format!("{} {scope}", dimension.as_str())
}

/// A table row's budget cell: the tightest limit's meter, what is left of
/// it, and `+N` when N more limits are configured
/// (`░░░░░░░░░░│    0%  1000 left +3`). `None` when no limit is set.
pub(crate) fn meter_cell(look: ui::Look, uses: &[LimitUse]) -> Option<String> {
    let tightest = LimitUse::tightest_of(uses)?;
    let more = match uses.len().saturating_sub(1) {
        0 => String::new(),
        more => format!(" +{more}"),
    };
    Some(format!(
        "{}  {}{more}",
        meter(look, tightest.used, tightest.limit),
        left_text(&tightest)
    ))
}

/// One row of a limits block.
pub(crate) struct LimitRow {
    /// The limit and its use.
    pub(crate) limit: LimitUse,
    /// Where the ceiling came from (`run`, `policy:dev`), when known.
    pub(crate) source: Option<String>,
}

/// The limits grid of a card: one row per configured limit with its use,
/// its meter, what is left and its source. The Breach Action follows as a
/// card field ([`on_breach_text`]).
///
/// ```text
/// BUDGET (est. $)      USED / LIMIT                         LEFT  SOURCE
/// tokens per run       0 / 1000      ░░░░░░░░░░│    0%       1000  run
/// ```
pub(crate) fn limits_table(
    look: ui::Look,
    rows: &[LimitRow],
) -> (Vec<ui::TableColumn>, Vec<Vec<ui::TableCell>>) {
    let with_sources = rows.iter().any(|row| row.source.is_some());
    let mut columns = vec![
        ui::TableColumn::new("BUDGET (est. $)", 1, 40),
        ui::TableColumn::new("USED / LIMIT", 1, 40),
        ui::TableColumn::new("", 1, 20),
        ui::TableColumn::new("LEFT", 1, 20).right(),
    ];
    if with_sources {
        columns.push(ui::TableColumn::new("SOURCE", 1, 40));
    }
    let cells: Vec<Vec<ui::TableCell>> = rows
        .iter()
        .map(|row| {
            let limit = &row.limit;
            let mut cells = vec![
                ui::TableCell::plain(limit_label(limit.dimension, limit.scope)),
                ui::TableCell::plain(format!(
                    "{} / {}",
                    amount_text(limit.dimension, limit.used),
                    amount_text(limit.dimension, limit.limit)
                )),
                ui::TableCell::plain(meter(look, limit.used, limit.limit)),
                ui::TableCell::plain(if limit.is_over() {
                    left_text(limit)
                } else {
                    amount_text(limit.dimension, limit.left())
                }),
            ];
            if with_sources {
                cells.push(ui::TableCell::muted(row.source.clone().unwrap_or_default()));
            }
            cells
        })
        .collect();
    (columns, cells)
}

/// The Breach Action line under the limits (`pause`, or `pause (from
/// instance)` when its source is known).
pub(crate) fn on_breach_text(action: &str, source: Option<&str>) -> String {
    match source {
        Some(source) => format!("{action} (from {source})"),
        None => action.to_string(),
    }
}

/// [`limits_table`] drawn whole (every column at full width).
#[cfg(test)]
pub(crate) fn limits_block(look: ui::Look, rows: &[LimitRow]) -> Vec<String> {
    let (columns, cells) = limits_table(look, rows);
    ui::card::grid(look, &columns, &cells)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::marks::Glyphs;
    use crate::ui::testing::{self, plain};

    fn tokens(used: u64, limit: u64) -> LimitUse {
        LimitUse {
            dimension: BreachDimension::Tokens,
            scope: BreachScope::PerRun,
            used,
            limit,
        }
    }

    #[test]
    fn the_meter_cell_draws_the_tightest_limit_and_counts_the_rest() {
        let dollars = LimitUse {
            dimension: BreachDimension::Dollars,
            scope: BreachScope::Cumulative,
            used: 9_000_000,
            limit: 10_000_000,
        };
        assert_eq!(
            meter_cell(plain(), &[tokens(0, 1000), dollars]).unwrap(),
            format!(
                "█████████░│   90%  {} left +1",
                render_dollars_bare(Micros(1_000_000))
            )
        );
        assert_eq!(
            meter_cell(plain(), &[tokens(1040, 1000)]).unwrap(),
            "██████████│█ 104%  over 40"
        );
        assert_eq!(meter_cell(plain(), &[]), None);
        assert_eq!(
            meter_cell(testing::look(false, Glyphs::Ascii), &[tokens(0, 10)]).unwrap(),
            "..........|    0%  10 left"
        );
    }

    #[test]
    fn the_limits_block_lines_up_use_meter_left_and_source() {
        let rows = [
            LimitRow {
                limit: tokens(0, 1000),
                source: Some("run".into()),
            },
            LimitRow {
                limit: LimitUse {
                    scope: BreachScope::Cumulative,
                    ..tokens(52_000, 50_000)
                },
                source: Some("policy:dev".into()),
            },
        ];
        let block = limits_block(plain(), &rows);
        assert_eq!(
            block,
            [
                "BUDGET (est. $)    USED / LIMIT                           LEFT  SOURCE",
                "tokens per run     0 / 1000       ░░░░░░░░░░│    0%       1000  run",
                "tokens cumulative  52000 / 50000  ██████████│█ 104%  over 2000  policy:dev",
            ]
        );
        assert_eq!(on_breach_text("pause", Some("run")), "pause (from run)");
        assert_eq!(on_breach_text("warn", None), "warn");
        // No source anywhere: no SOURCE column.
        let bare = limits_block(
            plain(),
            &[LimitRow {
                limit: tokens(5, 10),
                source: None,
            }],
        );
        assert_eq!(
            bare[0],
            "BUDGET (est. $)  USED / LIMIT                     LEFT"
        );
        assert_eq!(
            limit_label(BreachDimension::Dollars, BreachScope::PerRun),
            "dollars per run"
        );
    }
}
