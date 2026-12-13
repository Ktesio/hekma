//! The glyphs `hekma` draws with, and their ASCII twins.
//!
//! Every state is a mark beside its word (`● running`, `‖ held`), so colour
//! is never the only signal. Every glyph has an ASCII twin, used when the
//! terminal may not draw the Unicode one:
//!
//! | Glyph | ASCII | Where |
//! |---|---|---|
//! | `●` | `*` | `running`, `active` |
//! | `~` | `~` | `starting`, `stopping` |
//! | `‖` | `=` | `paused`, `held` |
//! | `?` | `?` | `silent`, `stale` |
//! | `✗` | `x` | `failed`, and an error line |
//! | `■` | `#` | `stopped`, `ended` |
//! | `○` | `o` | `registered` |
//! | `▴` | `!` | an Anomaly on a row |
//! | `✓` | `ok` | a success line |
//! | `▸` | `>` | a title |
//! | `•` | `-` | a note |
//! | `—` | `-` | an empty cell |
//! | `…` | `...` | a cut cell |
//! | `█ ░ │` | `# . \|` | the budget meter |
//!
//! The ASCII set is chosen, first rule wins, by:
//!
//! 1. `HEKMA_ASCII=1` (ASCII) or `HEKMA_ASCII=0` (Unicode);
//! 2. `TERM=dumb`: ASCII;
//! 3. the locale (`LC_ALL`, else `LC_CTYPE`, else `LANG`, the first one set
//!    and not empty): ASCII when it names a character set other than UTF-8
//!    (`C`, `POSIX`, `en_US.ISO-8859-1`), and ASCII for a Chinese, Japanese
//!    or Korean UTF-8 locale, whose terminals draw the East-Asian-ambiguous
//!    glyphs above (`● ○ ■ ‖ █ ░ │ ▸ — …`) two columns wide and so break
//!    every column after them;
//! 4. otherwise Unicode. An unset locale means Unicode: Windows sets none,
//!    and its terminals draw these glyphs.
//!
//! Like the palette, the choice is read from the environment once per
//! process; tests pass a [`Glyphs`] instead.

use std::ffi::OsString;
use std::sync::OnceLock;

/// Which glyph set a piece of output is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Glyphs {
    /// The Unicode glyphs (the default).
    #[default]
    Unicode,
    /// The ASCII twins.
    Ascii,
}

impl Glyphs {
    /// Read through `lookup`, so tests never touch the process environment.
    pub(crate) fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let value = |name: &str| {
            lookup(name)
                .map(|set| set.to_string_lossy().into_owned())
                .filter(|set| !set.is_empty())
        };
        match value("HEKMA_ASCII").as_deref() {
            Some("0") => return Self::Unicode,
            Some(_) => return Self::Ascii,
            None => {}
        }
        if value("TERM").as_deref() == Some("dumb") {
            return Self::Ascii;
        }
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(value);
        match locale {
            Some(locale) if !locale_is_utf8(&locale) || locale_is_east_asian(&locale) => {
                Self::Ascii
            }
            _ => Self::Unicode,
        }
    }

    fn pick(self, unicode: &'static str, ascii: &'static str) -> &'static str {
        match self {
            Self::Unicode => unicode,
            Self::Ascii => ascii,
        }
    }

    /// The mark of a success line.
    pub(crate) fn check(self) -> &'static str {
        self.pick("✓", "ok")
    }

    /// The mark of an error line, and of a `failed` state.
    pub(crate) fn cross(self) -> &'static str {
        self.pick("✗", "x")
    }

    /// The marker before a title.
    pub(crate) fn title(self) -> &'static str {
        self.pick("▸", ">")
    }

    /// The marker of a note.
    pub(crate) fn bullet(self) -> &'static str {
        self.pick("•", "-")
    }

    /// The honest empty cell.
    pub(crate) fn dash(self) -> &'static str {
        self.pick("—", "-")
    }

    /// The end of a cut cell.
    pub(crate) fn ellipsis(self) -> &'static str {
        self.pick("…", "...")
    }

    /// The separator between the parts of a line (`3 agents · 1 running`).
    pub(crate) fn dot(self) -> &'static str {
        self.pick("·", "-")
    }

    /// The meter's filled cell.
    pub(crate) fn fill(self) -> &'static str {
        self.pick("█", "#")
    }

    /// The meter's empty cell.
    pub(crate) fn track(self) -> &'static str {
        self.pick("░", ".")
    }

    /// The meter's ceiling tick.
    pub(crate) fn tick(self) -> &'static str {
        self.pick("│", "|")
    }

    /// A state's mark.
    pub(crate) fn mark(self, mark: Mark) -> &'static str {
        match mark {
            Mark::Live => self.pick("●", "*"),
            Mark::Moving => "~",
            Mark::Parked => self.pick("‖", "="),
            Mark::Quiet => "?",
            Mark::Failed => self.cross(),
            Mark::Ended => self.pick("■", "#"),
            Mark::Registered => self.pick("○", "o"),
            Mark::Anomaly => self.pick("▴", "!"),
        }
    }

    /// `text` with its separators in this set: under the ASCII twins `·`,
    /// `—` and `…` become `-`, `-` and `...`, and `≈` becomes `~`; Unicode
    /// keeps the text as it is. For a summary line beside a table (the
    /// Fleet total), so the whole table reads in one set.
    pub(crate) fn fold(self, text: &str) -> String {
        match self {
            Self::Unicode => text.to_string(),
            Self::Ascii => text
                .replace(['·', '—'], "-")
                .replace('…', "...")
                .replace('≈', "~"),
        }
    }
}

/// The shape a state is drawn with, beside its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// `running`, `active`.
    Live,
    /// `starting`, `stopping`: on the way somewhere.
    Moving,
    /// `paused`, `held`.
    Parked,
    /// `silent`, `stale`: not heard from.
    Quiet,
    /// `failed`.
    Failed,
    /// `stopped`, `ended`.
    Ended,
    /// `registered`: never started.
    Registered,
    /// An Anomaly on a row.
    Anomaly,
}

/// Whether a locale names UTF-8 (`en_US.UTF-8`, `C.utf8`, or macOS's bare
/// `LC_CTYPE=UTF-8`).
fn locale_is_utf8(locale: &str) -> bool {
    let without_modifier = locale.split('@').next().unwrap_or(locale);
    let codeset = without_modifier
        .split_once('.')
        .map_or(without_modifier, |(_, codeset)| codeset);
    let codeset = codeset.to_ascii_lowercase().replace(['-', '_'], "");
    codeset == "utf8"
}

/// Whether a locale's language is Chinese, Japanese or Korean, whose
/// terminals draw East-Asian-ambiguous glyphs two columns wide.
fn locale_is_east_asian(locale: &str) -> bool {
    let language = locale
        .split(['_', '.', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(language.as_str(), "zh" | "ja" | "ko")
}

/// The glyph set for this process, read from the environment once.
pub(crate) fn glyphs() -> Glyphs {
    static GLYPHS: OnceLock<Glyphs> = OnceLock::new();
    *GLYPHS.get_or_init(|| Glyphs::from_lookup(|name| std::env::var_os(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(pairs: &'static [(&'static str, &'static str)]) -> Glyphs {
        Glyphs::from_lookup(move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    #[test]
    fn an_unset_locale_means_unicode() {
        // Windows sets no locale at all.
        assert_eq!(with(&[]), Glyphs::Unicode);
        assert_eq!(with(&[("LANG", "")]), Glyphs::Unicode);
        assert_eq!(with(&[("LANG", "en_US.UTF-8")]), Glyphs::Unicode);
        assert_eq!(with(&[("LC_ALL", "C.utf8")]), Glyphs::Unicode);
        assert_eq!(with(&[("LANG", "de_DE.utf-8@euro")]), Glyphs::Unicode);
        // macOS Terminal sets a bare codeset.
        assert_eq!(with(&[("LC_CTYPE", "UTF-8")]), Glyphs::Unicode);
    }

    #[test]
    fn an_explicit_non_utf8_locale_means_ascii() {
        for locale in ["C", "POSIX", "en_US.ISO-8859-1", "en_US"] {
            let pairs: &'static [(&'static str, &'static str)] =
                Box::leak(Box::new([("LANG", locale)]));
            assert_eq!(with(pairs), Glyphs::Ascii, "{locale}");
        }
        // LC_ALL outranks LC_CTYPE, which outranks LANG.
        assert_eq!(
            with(&[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")]),
            Glyphs::Ascii
        );
        assert_eq!(
            with(&[("LC_CTYPE", "en_US.UTF-8"), ("LANG", "C")]),
            Glyphs::Unicode
        );
        // An empty LC_ALL does not count as set.
        assert_eq!(
            with(&[("LC_ALL", ""), ("LANG", "en_US.UTF-8")]),
            Glyphs::Unicode
        );
    }

    #[test]
    fn a_cjk_locale_means_ascii_because_ambiguous_glyphs_draw_double_width() {
        for locale in ["ja_JP.UTF-8", "zh_CN.UTF-8", "ko_KR.UTF-8", "zh_TW.utf8"] {
            let pairs: &'static [(&'static str, &'static str)] =
                Box::leak(Box::new([("LANG", locale)]));
            assert_eq!(with(pairs), Glyphs::Ascii, "{locale}");
        }
        // HEKMA_ASCII=0 is the way back to Unicode on such a terminal.
        assert_eq!(
            with(&[("HEKMA_ASCII", "0"), ("LANG", "ja_JP.UTF-8")]),
            Glyphs::Unicode
        );
        // Every ASCII twin is one column per character, so it is safe there.
        for mark in ALL_MARKS {
            assert!(Glyphs::Ascii.mark(mark).is_ascii(), "{mark:?}");
        }
    }

    #[test]
    fn hekma_ascii_and_term_dumb_rule_first() {
        assert_eq!(with(&[("HEKMA_ASCII", "1")]), Glyphs::Ascii);
        assert_eq!(with(&[("HEKMA_ASCII", "yes")]), Glyphs::Ascii);
        assert_eq!(
            with(&[("HEKMA_ASCII", "0"), ("TERM", "dumb")]),
            Glyphs::Unicode
        );
        assert_eq!(
            with(&[("HEKMA_ASCII", ""), ("TERM", "dumb")]),
            Glyphs::Ascii
        );
        assert_eq!(with(&[("TERM", "xterm-256color")]), Glyphs::Unicode);
    }

    const ALL_MARKS: [Mark; 8] = [
        Mark::Live,
        Mark::Moving,
        Mark::Parked,
        Mark::Quiet,
        Mark::Failed,
        Mark::Ended,
        Mark::Registered,
        Mark::Anomaly,
    ];

    #[test]
    fn every_glyph_has_a_one_column_unicode_form_and_an_ascii_twin() {
        let unicode: Vec<&str> = ALL_MARKS
            .iter()
            .map(|mark| Glyphs::Unicode.mark(*mark))
            .collect();
        assert_eq!(unicode, ["●", "~", "‖", "?", "✗", "■", "○", "▴"]);
        let ascii: Vec<&str> = ALL_MARKS
            .iter()
            .map(|mark| Glyphs::Ascii.mark(*mark))
            .collect();
        assert_eq!(ascii, ["*", "~", "=", "?", "x", "#", "o", "!"]);
        for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
            for mark in ALL_MARKS {
                assert_eq!(console::measure_text_width(glyphs.mark(mark)), 1);
            }
            for meter in [glyphs.fill(), glyphs.track(), glyphs.tick()] {
                assert_eq!(console::measure_text_width(meter), 1);
            }
        }
        let twins = [
            (Glyphs::Unicode.check(), Glyphs::Ascii.check()),
            (Glyphs::Unicode.title(), Glyphs::Ascii.title()),
            (Glyphs::Unicode.bullet(), Glyphs::Ascii.bullet()),
            (Glyphs::Unicode.dash(), Glyphs::Ascii.dash()),
            (Glyphs::Unicode.ellipsis(), Glyphs::Ascii.ellipsis()),
            (Glyphs::Unicode.dot(), Glyphs::Ascii.dot()),
        ];
        assert_eq!(
            twins,
            [
                ("✓", "ok"),
                ("▸", ">"),
                ("•", "-"),
                ("—", "-"),
                ("…", "..."),
                ("·", "-")
            ]
        );
    }

    #[test]
    fn fold_turns_the_separators_into_their_twins() {
        let line = "in 0 / out 0 · ≈ $1.00 — more…";
        assert_eq!(Glyphs::Unicode.fold(line), line);
        assert_eq!(Glyphs::Ascii.fold(line), "in 0 / out 0 - ~ $1.00 - more...");
    }
}
