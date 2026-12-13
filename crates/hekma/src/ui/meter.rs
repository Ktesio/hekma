//! The budget meter: one 17-cell picture of how much of a limit is used,
//! the same in every table and card.
//!
//! ```text
//! ░░░░░░░░░░│    0%      nothing used
//! █░░░░░░░░░│   <1%      a little used: any use shows one cell
//! ██████░░░░│   56%      plain fill below 80%
//! █████████░│   96%      amber from 80%
//! ██████████│  100%      red at the limit
//! ██████████│█ 104%      over: the fill passes the tick
//! ```
//!
//! Ten track cells, the ceiling tick, one overflow cell, a space and a
//! right-aligned percent. The rounding is honest: any use shows at least
//! one cell and at least `<1%`, the track is never full and the percent
//! never reads `100%` below the limit, and a limit passed by any amount
//! reads above `100%`. A meter at `999%` or past it reads `999+`.
//!
//! Which limit a meter draws is the engine's call
//! (`hekma_engine::BudgetView::tightest`); the meter only draws numbers it
//! is given, in whatever unit both share (tokens, or micro-dollars).

use super::look::Look;
use super::palette::Role;

/// The meter's width in display columns.
#[cfg(test)]
const METER_WIDTH: usize = 17;

const TRACK_CELLS: u64 = 10;

/// What a meter shows, before it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    /// Filled track cells, 0 to 10.
    pub(crate) filled: usize,
    /// The use is past the limit: the overflow cell is filled.
    pub(crate) over: bool,
    /// The percent text, right-aligned in four columns.
    pub(crate) percent: String,
    /// The fill's role: plain, amber from 80%, red from 100%.
    pub(crate) role: Role,
}

/// Read `used` against `limit`. A zero limit allows nothing, so it reads
/// full at no use and over at any use.
pub(crate) fn reading(used: u64, limit: u64) -> Reading {
    let (used, limit) = (u128::from(used), u128::from(limit));
    if limit == 0 {
        return Reading {
            filled: TRACK_CELLS as usize,
            over: used > 0,
            percent: if used > 0 { "999+" } else { "100%" }.to_string(),
            role: Role::Bad,
        };
    }
    let over = used > limit;
    let filled = if used >= limit {
        TRACK_CELLS as usize
    } else {
        // Floor, then honest at both ends: any use shows a cell, and the
        // track is full only at the limit.
        let cells = (used * u128::from(TRACK_CELLS) / limit) as usize;
        cells.clamp(usize::from(used > 0), TRACK_CELLS as usize - 1)
    };
    let percent = if used == 0 {
        "0%".to_string()
    } else if used < limit {
        // Floor below the limit, so it never reads 100% early.
        match used * 100 / limit {
            0 => "<1%".to_string(),
            whole => format!("{whole}%"),
        }
    } else if used == limit {
        "100%".to_string()
    } else {
        // Ceiling past it, so any overrun reads above 100%.
        match (used * 100).div_ceil(limit) {
            whole if whole >= 999 => "999+".to_string(),
            whole => format!("{whole}%"),
        }
    };
    let role = if used >= limit {
        Role::Bad
    } else if used * 100 >= limit * 80 {
        Role::Warn
    } else {
        Role::Text
    };
    Reading {
        filled,
        over,
        percent: format!("{percent:>4}"),
        role,
    }
}

/// The meter for `used` of `limit`, drawn in `look`: the fill and the
/// percent in the reading's role, the empty track dim, the tick plain and
/// an overflow cell red.
pub(crate) fn meter(look: Look, used: u64, limit: u64) -> String {
    let reading = reading(used, limit);
    let glyphs = look.glyphs;
    let fill = glyphs.fill().repeat(reading.filled);
    let track = glyphs.track().repeat(TRACK_CELLS as usize - reading.filled);
    let overflow = if reading.over {
        look.paint(Role::Bad, glyphs.fill())
    } else {
        " ".to_string()
    };
    // An empty run of cells takes no escape codes at all.
    let paint = |role: Role, cells: String| {
        if cells.is_empty() {
            cells
        } else {
            look.paint(role, cells)
        }
    };
    format!(
        "{}{}{}{} {}",
        paint(reading.role, fill),
        paint(Role::Quiet, track),
        glyphs.tick(),
        overflow,
        look.paint(reading.role, &reading.percent)
    )
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::palette::Palette;
    use super::*;

    fn plain(used: u64, limit: u64) -> String {
        meter(
            Look::forced(false, Palette::Ansi, Glyphs::Unicode),
            used,
            limit,
        )
    }

    #[test]
    fn the_meter_reads_honestly_at_every_edge() {
        let cases: [(u64, u64, &str); 12] = [
            (0, 1000, "░░░░░░░░░░│    0%"),
            (1, 1000, "█░░░░░░░░░│   <1%"),
            (10, 1000, "█░░░░░░░░░│    1%"),
            (560, 1000, "█████░░░░░│   56%"),
            (790, 1000, "███████░░░│   79%"),
            (800, 1000, "████████░░│   80%"),
            (999, 1000, "█████████░│   99%"),
            (1000, 1000, "██████████│  100%"),
            (1001, 1000, "██████████│█ 101%"),
            (1040, 1000, "██████████│█ 104%"),
            (9_990, 1000, "██████████│█ 999+"),
            (u64::MAX, u64::MAX - 1, "██████████│█ 101%"),
        ];
        for (used, limit, expected) in cases {
            let drawn = plain(used, limit);
            assert_eq!(drawn, expected, "{used}/{limit}");
            assert_eq!(console::measure_text_width(&drawn), METER_WIDTH);
        }
    }

    #[test]
    fn the_role_is_plain_then_amber_from_80_then_red_from_100() {
        assert_eq!(reading(0, 100).role, Role::Text);
        assert_eq!(reading(79, 100).role, Role::Text);
        assert_eq!(reading(80, 100).role, Role::Warn);
        assert_eq!(reading(99, 100).role, Role::Warn);
        assert_eq!(reading(100, 100).role, Role::Bad);
        assert_eq!(reading(104, 100).role, Role::Bad);
        assert!(reading(104, 100).over);
        assert!(!reading(100, 100).over);
    }

    #[test]
    fn a_zero_limit_allows_nothing() {
        assert_eq!(plain(0, 0), "██████████│  100%");
        assert_eq!(plain(1, 0), "██████████│█ 999+");
        assert_eq!(reading(0, 0).role, Role::Bad);
    }

    #[test]
    fn the_track_is_never_full_and_the_percent_never_100_below_the_limit() {
        for limit in [1u64, 3, 7, 10, 99, 100, 1000, 1_000_003] {
            for used in [1, limit / 3, limit.saturating_sub(1)] {
                if used == 0 || used >= limit {
                    continue;
                }
                let read = reading(used, limit);
                assert!(read.filled >= 1 && read.filled <= 9, "{used}/{limit}");
                assert_ne!(read.percent.trim(), "100%", "{used}/{limit}");
                assert!(!read.over);
            }
        }
    }

    #[test]
    fn the_ascii_twin_and_the_colours() {
        let ascii = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(meter(ascii, 1040, 1000), "##########|# 104%");
        assert_eq!(meter(ascii, 300, 1000), "###.......|   30%");
        let colour = Look::forced(true, Palette::Ansi, Glyphs::Unicode);
        let drawn = meter(colour, 900, 1000);
        // Amber fill and percent, dim track, plain tick.
        assert!(
            drawn.starts_with("\u{1b}[33m█████████\u{1b}[0m"),
            "{drawn:?}"
        );
        assert!(drawn.contains("\u{1b}[2m░\u{1b}[0m│"), "{drawn:?}");
        assert!(drawn.ends_with("  \u{1b}[33m 90%\u{1b}[0m"), "{drawn:?}");
        let over = meter(colour, 1040, 1000);
        assert!(over.contains("│\u{1b}[31m█\u{1b}[0m"), "{over:?}");
        assert_eq!(console::measure_text_width(&over), METER_WIDTH);
    }
}
