//! When `hekma` colours its output.
//!
//! One decision per stream, made once at startup before any output, in this
//! order (the first rule that speaks wins):
//!
//! 1. `--color always` or `--color never`;
//! 2. `NO_COLOR` set (to any value): no colour;
//! 3. `CLICOLOR_FORCE` set to anything but empty or `0`: colour;
//! 4. `TERM=dumb`: no colour;
//! 5. `CLICOLOR=0`: no colour;
//! 6. otherwise colour exactly when that stream is a colour terminal.
//!
//! Rules 1 to 5 rule both streams alike; only rule 6 tells stdout and stderr
//! apart, so a `✗` on a terminal's stderr is red while stdout is piped.
//! The decision is applied through `console`'s two process-wide switches,
//! once, by the binary: tests never flip them (they pass a forced
//! `console::Style` instead), because `cargo test` runs tests on parallel
//! threads that would see the flip.
//!
//! clap's own output (usage errors, `--help`) follows the same decision, and
//! clap's errors print before the parsed `--color` exists, so the binary
//! first pre-scans argv for the flag ([`scan_color_flag`]).

use std::ffi::{OsStr, OsString};

use clap::builder::styling::{Effects, Style, Styles};
use clap::ValueEnum;
use console::Term;

use super::palette::{Palette, Role};

/// The `--color` flag's values. (Plain comments on the variants, not doc
/// comments: clap would print each one as a line of `--help`, and the flag's
/// own help already says what they mean.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(crate) enum ColorWhen {
    // Colour a stream that is a colour terminal, unless the environment says
    // otherwise.
    #[default]
    Auto,
    // Colour stdout and stderr, piped or not, whatever the environment says.
    Always,
    // Never colour.
    Never,
}

/// The environment variables that rule on colour, read once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ColorEnv {
    /// `NO_COLOR` is set, whatever its value (as `console` read it before).
    no_color: bool,
    /// `CLICOLOR_FORCE` is set to something other than empty or `0`.
    clicolor_force: bool,
    /// `TERM` is `dumb`.
    term_dumb: bool,
    /// `CLICOLOR` is `0`.
    clicolor_off: bool,
}

impl ColorEnv {
    /// Read the process environment.
    pub(crate) fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var_os(name))
    }

    /// Read through `lookup`, so tests never touch the process environment.
    fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let is = |name: &str, value: &str| lookup(name).is_some_and(|set| set == value);
        Self {
            no_color: lookup("NO_COLOR").is_some(),
            clicolor_force: lookup("CLICOLOR_FORCE")
                .is_some_and(|set| !set.is_empty() && set != "0"),
            term_dumb: is("TERM", "dumb"),
            clicolor_off: is("CLICOLOR", "0"),
        }
    }

    /// What rules 1 to 5 say for both streams, or `None` when neither the
    /// flag nor the environment speaks and the terminal decides.
    fn ruling(self, when: ColorWhen) -> Option<bool> {
        match when {
            ColorWhen::Always => Some(true),
            ColorWhen::Never => Some(false),
            ColorWhen::Auto if self.no_color => Some(false),
            ColorWhen::Auto if self.clicolor_force => Some(true),
            ColorWhen::Auto if self.term_dumb || self.clicolor_off => Some(false),
            ColorWhen::Auto => None,
        }
    }
}

/// Whether stdout and stderr get colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColorChoice {
    pub(crate) stdout: bool,
    pub(crate) stderr: bool,
}

impl ColorChoice {
    /// The decision for `when` under `env`, given whether each stream is a
    /// colour terminal.
    pub(crate) fn decide(
        when: ColorWhen,
        env: ColorEnv,
        stdout_is_colour_terminal: bool,
        stderr_is_colour_terminal: bool,
    ) -> Self {
        match env.ruling(when) {
            Some(both) => Self {
                stdout: both,
                stderr: both,
            },
            None => Self {
                stdout: stdout_is_colour_terminal,
                stderr: stderr_is_colour_terminal,
            },
        }
    }

    /// The decision for this process. Both terminal probes always run: on
    /// Windows the probe is what switches a console into ANSI mode, which
    /// `--color always` needs as much as the terminal rule does. (`console`
    /// skips that switch when `NO_COLOR` is set, so `--color always` with
    /// `NO_COLOR` set may print raw escapes in an old Windows console.)
    pub(crate) fn detect(when: ColorWhen) -> Self {
        let stdout = Term::stdout().features().colors_supported();
        let stderr = Term::stderr().features().colors_supported();
        Self::decide(when, ColorEnv::from_env(), stdout, stderr)
    }

    /// Set `console`'s switches, so every `style(..)` (stdout) and
    /// `style(..).for_stderr()` follows this decision.
    pub(crate) fn apply(self) {
        console::set_colors_enabled(self.stdout);
        console::set_colors_enabled_stderr(self.stderr);
    }

    /// clap's colour setting. clap has one setting for help (stdout) and
    /// errors (stderr), so it is explicit when both streams agree and left
    /// to clap's own per-stream detection, which reads the same variables in
    /// the same order, only when they differ.
    pub(crate) fn for_clap(self) -> clap::ColorChoice {
        match (self.stdout, self.stderr) {
            (true, true) => clap::ColorChoice::Always,
            (false, false) => clap::ColorChoice::Never,
            _ => clap::ColorChoice::Auto,
        }
    }
}

/// The `--color` value in `args` (the program name first), read before clap
/// parses them, so clap's own usage errors can obey it. It mirrors clap:
/// `--color <when>` or `--color=<when>` anywhere before a bare `--`, the last
/// one counting. A missing or unknown value is clap's error to report, so it
/// counts as `auto` here.
pub(crate) fn scan_color_flag(args: &[impl AsRef<OsStr>]) -> ColorWhen {
    let mut when = ColorWhen::Auto;
    let mut rest = args.iter().skip(1).map(AsRef::as_ref);
    while let Some(arg) = rest.next() {
        if arg == "--" {
            break;
        }
        let value = if arg == "--color" {
            rest.next()
        } else {
            arg.to_str()
                .and_then(|text| text.strip_prefix("--color="))
                .map(OsStr::new)
        };
        if let Some(value) = value {
            when = value
                .to_str()
                .and_then(|text| ColorWhen::from_str(text, false).ok())
                .unwrap_or_default();
        }
    }
    when
}

/// clap's help and error styles in the CLI's roles, drawn from `palette`
/// (`ui::palette`): things you can type are the handle colour (cyan),
/// placeholders and context quiet (dim), errors bad (red) and bold like `✗`,
/// a valid suggestion ok (green), a rejected value warn (yellow), and section
/// headings bold.
pub(crate) fn clap_styles(palette: Palette) -> Styles {
    let heading = Style::new().effects(Effects::BOLD);
    Styles::styled()
        .header(heading)
        .usage(heading)
        .literal(palette.clap_style(Role::Handle))
        .placeholder(palette.clap_style(Role::Quiet))
        .context(palette.clap_style(Role::Quiet))
        .error(palette.clap_style(Role::Bad).effects(Effects::BOLD))
        .valid(palette.clap_style(Role::Ok))
        .invalid(palette.clap_style(Role::Warn))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> ColorEnv {
        ColorEnv::from_lookup(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    fn both(on: bool) -> ColorChoice {
        ColorChoice {
            stdout: on,
            stderr: on,
        }
    }

    #[test]
    fn the_flag_beats_every_variable() {
        let loud = env(&[("NO_COLOR", "1"), ("TERM", "dumb"), ("CLICOLOR", "0")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Always, loud, false, false),
            both(true)
        );
        let forced = env(&[("CLICOLOR_FORCE", "1")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Never, forced, true, true),
            both(false)
        );
    }

    #[test]
    fn no_color_beats_clicolor_force_which_beats_term_dumb() {
        let both_set = env(&[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Auto, both_set, true, true),
            both(false)
        );
        let dumb_forced = env(&[("CLICOLOR_FORCE", "1"), ("TERM", "dumb")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Auto, dumb_forced, false, false),
            both(true)
        );
        let dumb = env(&[("TERM", "dumb")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Auto, dumb, true, true),
            both(false)
        );
        let clicolor_off = env(&[("CLICOLOR", "0")]);
        assert_eq!(
            ColorChoice::decide(ColorWhen::Auto, clicolor_off, true, true),
            both(false)
        );
    }

    #[test]
    fn variables_are_read_as_documented() {
        assert!(
            env(&[("NO_COLOR", "")]).no_color,
            "NO_COLOR counts at any value"
        );
        assert!(!env(&[("CLICOLOR_FORCE", "")]).clicolor_force);
        assert!(!env(&[("CLICOLOR_FORCE", "0")]).clicolor_force);
        assert!(env(&[("CLICOLOR_FORCE", "yes")]).clicolor_force);
        assert!(!env(&[("TERM", "xterm-256color")]).term_dumb);
        assert!(!env(&[("CLICOLOR", "1")]).clicolor_off);
        assert_eq!(env(&[]), ColorEnv::default());
        // The real environment reads without panicking, whatever it holds.
        let _ = ColorEnv::from_env();
    }

    #[test]
    fn with_nothing_set_each_stream_follows_its_own_terminal() {
        let quiet = env(&[]);
        let piped_stdout = ColorChoice::decide(ColorWhen::Auto, quiet, false, true);
        assert_eq!(
            piped_stdout,
            ColorChoice {
                stdout: false,
                stderr: true
            }
        );
        assert_eq!(piped_stdout.for_clap(), clap::ColorChoice::Auto);
        assert_eq!(both(true).for_clap(), clap::ColorChoice::Always);
        assert_eq!(both(false).for_clap(), clap::ColorChoice::Never);
        // `detect` runs both probes; under `never` the answer is fixed.
        assert_eq!(ColorChoice::detect(ColorWhen::Never), both(false));
    }

    #[test]
    fn the_pre_scan_reads_the_flag_as_clap_does() {
        let scan = |line: &str| scan_color_flag(&line.split(' ').collect::<Vec<_>>());
        assert_eq!(scan("hekma agent list"), ColorWhen::Auto);
        assert_eq!(scan("hekma --color never bogus"), ColorWhen::Never);
        assert_eq!(scan("hekma agent list --color=always"), ColorWhen::Always);
        assert_eq!(
            scan("hekma --color never ps --color always"),
            ColorWhen::Always
        );
        // An unknown or missing value is clap's error; the scan says auto.
        assert_eq!(scan("hekma --color sometimes ps"), ColorWhen::Auto);
        assert_eq!(scan("hekma ps --color"), ColorWhen::Auto);
        assert_eq!(scan("hekma --color=Never ps"), ColorWhen::Auto);
        // Nothing after a bare `--` is a flag.
        assert_eq!(scan("hekma agent send a -- --color never"), ColorWhen::Auto);
        // The program name is never read as a flag.
        assert_eq!(scan("--color=never"), ColorWhen::Auto);
    }

    #[test]
    fn clap_styles_use_the_sixteen_colour_roles() {
        use clap::builder::styling::{Ansi256Color, AnsiColor};
        let brand = clap_styles(Palette::Brand256);
        assert_eq!(
            brand.get_literal().get_fg_color(),
            Some(Ansi256Color(81).into())
        );
        assert!(brand.get_error().get_effects().contains(Effects::BOLD));
        let styles = clap_styles(Palette::Ansi);
        assert_eq!(
            styles.get_error().get_fg_color(),
            Some(AnsiColor::Red.into())
        );
        assert_eq!(
            styles.get_literal().get_fg_color(),
            Some(AnsiColor::Cyan.into())
        );
        assert_eq!(
            styles.get_valid().get_fg_color(),
            Some(AnsiColor::Green.into())
        );
        assert_eq!(
            styles.get_invalid().get_fg_color(),
            Some(AnsiColor::Yellow.into())
        );
        assert!(styles.get_header().get_effects().contains(Effects::BOLD));
        assert!(styles
            .get_placeholder()
            .get_effects()
            .contains(Effects::DIMMED));
    }
}
