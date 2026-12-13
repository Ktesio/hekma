//! What each colour means, and which shades draw it.
//!
//! Colour means a state, or something you can type, and nothing else (D1,
//! `dec-fvdj5v`). Every coloured piece of human output names a [`Role`] and
//! goes through `ui::Look::paint` (or `paint_bold` for the one subject a line has),
//! so a role's shade is decided here and nowhere else:
//!
//! | Role | Means | `ansi` (default) | `brand` |
//! |---|---|---|---|
//! | [`Role::Ok`] | working as asked | green | `#39ff88` (256: 84) |
//! | [`Role::Warn`] | needs a look | yellow | `#ffb000` (256: 214) |
//! | [`Role::Bad`] | broken | red | `#ff4d5e` (256: 203) |
//! | [`Role::Handle`] | something you can type | cyan | `#3ee6ff` (256: 81) |
//! | [`Role::Quiet`] | structure: headers, rules, counts | dim | dim |
//! | [`Role::Text`] | a value | the terminal's own | the terminal's own |
//!
//! The default palette is the terminal's own 16 colour names, so its theme
//! picks the shades and a light profile stays readable. `HEKMA_THEME=brand`
//! opts into the site's shades: truecolour when `COLORTERM` is `truecolor`
//! or `24bit`, the nearest of the 256 xterm colours otherwise. The brand
//! shades are drawn for dark terminals, as the site is.
//!
//! Whether a stream is coloured at all is `ui::color`'s decision; the
//! palette only picks the shade once it is. The palette is read from the
//! environment once per process and never changed after: tests pass a
//! [`Palette`] and a forced `console::Style` to [`paint_on`] instead.

use std::ffi::OsString;
use std::fmt::Display;
use std::sync::OnceLock;

use clap::builder::styling::{Ansi256Color, AnsiColor, Color, Effects, RgbColor};
use console::Style;

/// What a piece of output means, and so the colour it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Working as asked: `running`, `active`, `guaranteed`, the `✓` of a
    /// success line.
    Ok,
    /// Needs a look: parked, quiet or degraded (`paused`, `held`, `silent`,
    /// `stale`, `best-effort`), the `!` of a warning.
    Warn,
    /// Broken: `failed`, the `✗` of an error.
    Bad,
    /// Something you can type: an agent's name, a capability or a config key
    /// in a table, a command or a flag in help.
    Handle,
    /// Structure, or at rest: column headers, rules, row counts, the `▸` and
    /// `•` markers, and `registered`, `stopped`, `ended`, `unsupported`.
    Quiet,
    /// A plain value, in the terminal's own colour: `starting`, `stopping`
    /// and every word no role claims.
    Text,
}

/// Which stream a painted piece is written to, so it follows that stream's
/// colour decision (`ui::color`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Stdout,
    Stderr,
}

impl Stream {
    /// The unstyled base for this stream: `console` reads its colour switch
    /// when the text is formatted.
    pub(crate) fn base(self) -> Style {
        match self {
            Self::Stdout => Style::new(),
            Self::Stderr => Style::new().for_stderr(),
        }
    }
}

/// The shades a role is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Palette {
    /// The terminal's own 16 colour names (the default, D1).
    #[default]
    Ansi,
    /// `HEKMA_THEME=brand` on a terminal that does not advertise truecolour:
    /// the nearest xterm-256 index to each brand shade.
    Brand256,
    /// `HEKMA_THEME=brand` with `COLORTERM=truecolor` or `24bit`: the brand
    /// shades exactly.
    BrandTruecolor,
}

/// A brand shade: the site token's hex, and the xterm-256 index nearest it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shade {
    rgb: (u8, u8, u8),
    xterm: u8,
}

/// The site's shades (`--ok`, `--warn`, `--bad`, `--link`), with the 256
/// index nearest each; the test pins each index to its hex.
const BRAND_OK: Shade = Shade {
    rgb: (0x39, 0xff, 0x88),
    xterm: 84,
};
const BRAND_WARN: Shade = Shade {
    rgb: (0xff, 0xb0, 0x00),
    xterm: 214,
};
const BRAND_BAD: Shade = Shade {
    rgb: (0xff, 0x4d, 0x5e),
    xterm: 203,
};
const BRAND_HANDLE: Shade = Shade {
    rgb: (0x3e, 0xe6, 0xff),
    xterm: 81,
};

/// A role's colour in one palette. `Quiet` (dim) and `Text` (the terminal's
/// own) carry none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    /// One of the terminal's 16 colours, as `console` and clap name it.
    Named(console::Color, AnsiColor),
    Shade(Shade),
}

impl Palette {
    /// The palette `HEKMA_THEME` and `COLORTERM` ask for, and the value of
    /// `HEKMA_THEME` when it names no theme (so the caller can say so; the
    /// palette is then the default).
    fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> (Self, Option<String>) {
        let Some(theme) = lookup("HEKMA_THEME") else {
            return (Self::Ansi, None);
        };
        match theme.to_str() {
            Some("" | "ansi") => (Self::Ansi, None),
            Some("brand") => {
                let truecolor = lookup("COLORTERM")
                    .is_some_and(|value| value == "truecolor" || value == "24bit");
                let palette = if truecolor {
                    Self::BrandTruecolor
                } else {
                    Self::Brand256
                };
                (palette, None)
            }
            _ => (Self::Ansi, Some(theme.to_string_lossy().into_owned())),
        }
    }

    fn ink(self, role: Role) -> Option<Ink> {
        let (named, clap_named, shade) = match role {
            Role::Ok => (console::Color::Green, AnsiColor::Green, BRAND_OK),
            Role::Warn => (console::Color::Yellow, AnsiColor::Yellow, BRAND_WARN),
            Role::Bad => (console::Color::Red, AnsiColor::Red, BRAND_BAD),
            Role::Handle => (console::Color::Cyan, AnsiColor::Cyan, BRAND_HANDLE),
            Role::Quiet | Role::Text => return None,
        };
        Some(match self {
            Self::Ansi => Ink::Named(named, clap_named),
            Self::Brand256 | Self::BrandTruecolor => Ink::Shade(shade),
        })
    }

    /// `base` with `role`'s colour (or dim, for `Quiet`).
    fn style(self, role: Role, base: Style) -> Style {
        if role == Role::Quiet {
            return base.dim();
        }
        match self.ink(role) {
            None => base,
            Some(Ink::Named(color, _)) => base.fg(color),
            Some(Ink::Shade(shade)) if self == Self::BrandTruecolor => {
                let (r, g, b) = shade.rgb;
                base.true_color(r, g, b)
            }
            Some(Ink::Shade(shade)) => base.color256(shade.xterm),
        }
    }

    /// `role` as a clap style, for clap's own help and errors.
    pub(crate) fn clap_style(self, role: Role) -> clap::builder::styling::Style {
        let plain = clap::builder::styling::Style::new();
        if role == Role::Quiet {
            return plain.effects(Effects::DIMMED);
        }
        let color = match self.ink(role) {
            None => return plain,
            Some(Ink::Named(_, named)) => Color::Ansi(named),
            Some(Ink::Shade(shade)) if self == Self::BrandTruecolor => {
                let (r, g, b) = shade.rgb;
                Color::Rgb(RgbColor(r, g, b))
            }
            Some(Ink::Shade(shade)) => Color::Ansi256(Ansi256Color(shade.xterm)),
        };
        plain.fg_color(Some(color))
    }
}

/// The palette for this process and a `HEKMA_THEME` value it rejected, read
/// from the environment the first time it is asked for.
fn theme() -> &'static (Palette, Option<String>) {
    static THEME: OnceLock<(Palette, Option<String>)> = OnceLock::new();
    THEME.get_or_init(|| Palette::from_lookup(|name| std::env::var_os(name)))
}

/// A role's colour for a renderer that draws cells rather than escape
/// codes (`hekma top`): one of the terminal's 16 colours by its index, an
/// xterm-256 index, or a truecolour shade. `None` for `Quiet` (drawn dim)
/// and `Text` (the terminal's own colour).
#[cfg(feature = "top")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellInk {
    /// One of the 16 ANSI colours (`1` red, `2` green, `3` yellow, `6`
    /// cyan).
    Ansi(u8),
    /// An xterm-256 index.
    Xterm(u8),
    /// A truecolour shade.
    Rgb(u8, u8, u8),
}

#[cfg(feature = "top")]
impl Palette {
    /// `role`'s colour as a [`CellInk`]: the same shade [`paint_on`] draws.
    pub(crate) fn cell_ink(self, role: Role) -> Option<CellInk> {
        Some(match self.ink(role)? {
            Ink::Named(color, _) => CellInk::Ansi(match color {
                console::Color::Red => 1,
                console::Color::Green => 2,
                console::Color::Yellow => 3,
                _ => 6,
            }),
            Ink::Shade(shade) if self == Self::BrandTruecolor => {
                let (r, g, b) = shade.rgb;
                CellInk::Rgb(r, g, b)
            }
            Ink::Shade(shade) => CellInk::Xterm(shade.xterm),
        })
    }
}

/// The palette this process paints with.
pub(crate) fn palette() -> Palette {
    theme().0
}

/// The `note:` text for a `HEKMA_THEME` value that names no theme, if the
/// environment holds one: the binary prints it once, at startup.
pub(crate) fn rejected_theme_note() -> Option<String> {
    theme().1.as_deref().map(rejected_theme_text)
}

fn rejected_theme_text(value: &str) -> String {
    format!("HEKMA_THEME={value:?} is not a theme (ansi or brand); using ansi")
}

/// `text` in `role`'s colour in `palette`, on `base`. The text never
/// changes: with colour off it is exactly `text`, and `Text` adds no escape
/// at all. `base` carries the stream and any
/// weight; a test passes `Style::new().force_styling(true)` or `(false)`
/// instead of flipping colour for the whole process, which `cargo test`'s
/// parallel threads would see.
pub(crate) fn paint_on(palette: Palette, role: Role, text: impl Display, base: Style) -> String {
    palette.style(role, base).apply_to(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "top")]
    #[test]
    fn cell_inks_are_the_shades_paint_draws() {
        assert_eq!(Palette::Ansi.cell_ink(Role::Ok), Some(CellInk::Ansi(2)));
        assert_eq!(Palette::Ansi.cell_ink(Role::Warn), Some(CellInk::Ansi(3)));
        assert_eq!(Palette::Ansi.cell_ink(Role::Bad), Some(CellInk::Ansi(1)));
        assert_eq!(Palette::Ansi.cell_ink(Role::Handle), Some(CellInk::Ansi(6)));
        assert_eq!(Palette::Ansi.cell_ink(Role::Quiet), None);
        assert_eq!(Palette::Ansi.cell_ink(Role::Text), None);
        assert_eq!(
            Palette::Brand256.cell_ink(Role::Ok),
            Some(CellInk::Xterm(84))
        );
        assert_eq!(
            Palette::BrandTruecolor.cell_ink(Role::Bad),
            Some(CellInk::Rgb(0xff, 0x4d, 0x5e))
        );
    }

    const ROLES: [Role; 6] = [
        Role::Ok,
        Role::Warn,
        Role::Bad,
        Role::Handle,
        Role::Quiet,
        Role::Text,
    ];

    fn colour() -> Style {
        Style::new().force_styling(true)
    }

    fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    /// The xterm-256 index nearest `rgb` among the 6×6×6 cube (16-231) and
    /// the grey ramp (232-255), by squared distance.
    fn nearest_xterm(rgb: (u8, u8, u8)) -> u8 {
        const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
        let distance = |(r, g, b): (i32, i32, i32)| {
            let (dr, dg, db) = (
                r - i32::from(rgb.0),
                g - i32::from(rgb.1),
                b - i32::from(rgb.2),
            );
            dr * dr + dg * dg + db * db
        };
        let cube = (0..216).map(|index: i32| {
            let shade = (
                LEVELS[(index / 36) as usize],
                LEVELS[(index / 6 % 6) as usize],
                LEVELS[(index % 6) as usize],
            );
            (16 + index, distance(shade))
        });
        let grey = (0..24).map(|step: i32| {
            let level = 8 + 10 * step;
            (232 + step, distance((level, level, level)))
        });
        let (index, _) = cube
            .chain(grey)
            .min_by_key(|(_, distance)| *distance)
            .expect("256 candidates");
        u8::try_from(index).expect("an xterm index")
    }

    #[test]
    fn each_brand_shade_is_the_site_hex_and_its_nearest_256_index() {
        for (shade, hex, index) in [
            (BRAND_OK, 0x39ff88, 84),
            (BRAND_WARN, 0xffb000, 214),
            (BRAND_BAD, 0xff4d5e, 203),
            (BRAND_HANDLE, 0x3ee6ff, 81),
        ] {
            let (r, g, b) = shade.rgb;
            assert_eq!(
                (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
                hex,
                "{shade:?}"
            );
            assert_eq!(shade.xterm, index, "{hex:06x}");
            assert_eq!(nearest_xterm(shade.rgb), index, "{hex:06x}");
        }
    }

    #[test]
    fn the_sixteen_colour_palette_is_the_default() {
        assert_eq!(Palette::default(), Palette::Ansi);
        assert_eq!(Palette::from_lookup(lookup(&[])), (Palette::Ansi, None));
        assert_eq!(
            Palette::from_lookup(lookup(&[("COLORTERM", "truecolor")])),
            (Palette::Ansi, None),
            "truecolour alone is no opt-in"
        );
        for pairs in [&[("HEKMA_THEME", "")], &[("HEKMA_THEME", "ansi")]] {
            assert_eq!(Palette::from_lookup(lookup(pairs)), (Palette::Ansi, None));
        }
    }

    #[test]
    fn brand_is_truecolour_only_when_colorterm_advertises_it() {
        assert_eq!(
            Palette::from_lookup(lookup(&[("HEKMA_THEME", "brand")])),
            (Palette::Brand256, None)
        );
        assert_eq!(
            Palette::from_lookup(lookup(&[
                ("HEKMA_THEME", "brand"),
                ("COLORTERM", "truecolor")
            ])),
            (Palette::BrandTruecolor, None)
        );
        assert_eq!(
            Palette::from_lookup(lookup(&[("HEKMA_THEME", "brand"), ("COLORTERM", "24bit")])),
            (Palette::BrandTruecolor, None)
        );
        assert_eq!(
            Palette::from_lookup(lookup(&[("HEKMA_THEME", "brand"), ("COLORTERM", "yes")])),
            (Palette::Brand256, None)
        );
    }

    #[test]
    fn an_unknown_theme_is_named_and_the_default_kept() {
        assert_eq!(
            Palette::from_lookup(lookup(&[("HEKMA_THEME", "Brand")])),
            (Palette::Ansi, Some("Brand".to_string()))
        );
        assert_eq!(
            rejected_theme_text("neon"),
            "HEKMA_THEME=\"neon\" is not a theme (ansi or brand); using ansi"
        );
        // The real environment reads without panicking, whatever it holds.
        let _ = palette();
        let _ = rejected_theme_note();
    }

    #[test]
    fn each_role_paints_in_every_tier() {
        let painted = |palette, role| paint_on(palette, role, "x", colour());
        let expect = [
            (Role::Ok, "32", "38;5;84", "38;2;57;255;136"),
            (Role::Warn, "33", "38;5;214", "38;2;255;176;0"),
            (Role::Bad, "31", "38;5;203", "38;2;255;77;94"),
            (Role::Handle, "36", "38;5;81", "38;2;62;230;255"),
            (Role::Quiet, "2", "2", "2"),
        ];
        for (role, ansi, xterm, rgb) in expect {
            for (palette, sgr) in [
                (Palette::Ansi, ansi),
                (Palette::Brand256, xterm),
                (Palette::BrandTruecolor, rgb),
            ] {
                assert_eq!(
                    painted(palette, role),
                    format!("\u{1b}[{sgr}mx\u{1b}[0m"),
                    "{role:?} in {palette:?}"
                );
            }
        }
        // Text carries no escape in any palette, even with colour forced on.
        for palette in [Palette::Ansi, Palette::Brand256, Palette::BrandTruecolor] {
            assert_eq!(painted(palette, Role::Text), "x");
        }
    }

    #[test]
    fn bold_adds_weight_without_changing_the_colour() {
        assert_eq!(
            paint_on(Palette::Ansi, Role::Ok, "✓", colour().bold()),
            "\u{1b}[32m\u{1b}[1m✓\u{1b}[0m"
        );
        assert_eq!(
            paint_on(Palette::Brand256, Role::Handle, "demo", colour().bold()),
            "\u{1b}[38;5;81m\u{1b}[1mdemo\u{1b}[0m"
        );
        assert_eq!(
            paint_on(Palette::Ansi, Role::Text, "Fleet", colour().bold()),
            "\u{1b}[1mFleet\u{1b}[0m"
        );
    }

    #[test]
    fn with_colour_off_every_role_is_exactly_its_text() {
        let off = Style::new().force_styling(false);
        for palette in [Palette::Ansi, Palette::Brand256, Palette::BrandTruecolor] {
            for role in ROLES {
                assert_eq!(paint_on(palette, role, "held (3)", off.clone()), "held (3)");
                assert_eq!(
                    paint_on(palette, role, "held (3)", off.clone().bold()),
                    "held (3)"
                );
            }
        }
        // The stream bases follow the runner's decision; the words never
        // change.
        for role in ROLES {
            for stream in [Stream::Stdout, Stream::Stderr] {
                let painted = paint_on(Palette::Ansi, role, "w", stream.base());
                assert_eq!(console::strip_ansi_codes(&painted), "w");
            }
        }
    }

    #[test]
    fn clap_styles_take_the_same_shades() {
        let fg = |palette: Palette, role| palette.clap_style(role).get_fg_color();
        assert_eq!(fg(Palette::Ansi, Role::Ok), Some(AnsiColor::Green.into()));
        assert_eq!(
            fg(Palette::Ansi, Role::Warn),
            Some(AnsiColor::Yellow.into())
        );
        assert_eq!(fg(Palette::Ansi, Role::Bad), Some(AnsiColor::Red.into()));
        assert_eq!(
            fg(Palette::Ansi, Role::Handle),
            Some(AnsiColor::Cyan.into())
        );
        assert_eq!(
            fg(Palette::Brand256, Role::Handle),
            Some(Ansi256Color(81).into())
        );
        assert_eq!(
            fg(Palette::BrandTruecolor, Role::Bad),
            Some(RgbColor(255, 77, 94).into())
        );
        assert_eq!(fg(Palette::Ansi, Role::Text), None);
        assert_eq!(fg(Palette::Brand256, Role::Quiet), None);
        assert!(Palette::BrandTruecolor
            .clap_style(Role::Quiet)
            .get_effects()
            .contains(Effects::DIMMED));
    }
}
