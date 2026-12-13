//! How `hekma top` draws: the same colour roles, shades and glyphs as line
//! mode (`ui::palette`, `ui::marks`), turned into cell styles.
//!
//! Colour follows stdout's decision (`--color`, `NO_COLOR`, `TERM=dumb`, …).
//! With colour off the screen is monochrome: only bold, dim and reverse
//! remain, and every state still carries its mark and word (C7).

use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;

use crate::ui::marks::{glyphs, Glyphs, Mark};
use crate::ui::palette::{palette, CellInk, Palette, Role};

/// The ASCII twin of the box-drawing border.
const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

/// The colour decision, the palette and the glyphs one screen draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Theme {
    /// Whether colour is drawn at all.
    pub(crate) colour: bool,
    /// Which shades draw the roles.
    pub(crate) palette: Palette,
    /// Unicode glyphs or their ASCII twins.
    pub(crate) glyphs: Glyphs,
}

impl Theme {
    /// This process's theme: stdout's colour decision, `HEKMA_THEME`,
    /// `HEKMA_ASCII` and the locale.
    pub(crate) fn from_env() -> Self {
        Self {
            colour: console::colors_enabled(),
            palette: palette(),
            glyphs: glyphs(),
        }
    }

    /// A monochrome Unicode theme (layout measuring, tests, snapshots).
    pub(crate) fn monochrome() -> Self {
        Self {
            colour: false,
            palette: Palette::Ansi,
            glyphs: Glyphs::Unicode,
        }
    }

    /// `role`'s style: its colour, or dim for `Quiet`; with colour off only
    /// `Quiet` keeps a look (dim).
    pub(crate) fn role(&self, role: Role) -> Style {
        if role == Role::Quiet {
            return Style::new().add_modifier(Modifier::DIM);
        }
        if !self.colour {
            return Style::new();
        }
        match self.palette.cell_ink(role) {
            None => Style::new(),
            Some(CellInk::Ansi(index)) => Style::new().fg(ansi(index)),
            Some(CellInk::Xterm(index)) => Style::new().fg(Color::Indexed(index)),
            Some(CellInk::Rgb(r, g, b)) => Style::new().fg(Color::Rgb(r, g, b)),
        }
    }

    /// The one subject of a line: bold in `role`'s style.
    pub(crate) fn strong(&self, role: Role) -> Style {
        self.role(role).add_modifier(Modifier::BOLD)
    }

    /// The selected row: reverse video (beside its `▸`).
    pub(crate) fn selected(&self) -> Style {
        Style::new().add_modifier(Modifier::REVERSED)
    }

    /// The border set: box drawing, or its ASCII twin.
    pub(crate) fn border(&self) -> border::Set<'static> {
        match self.glyphs {
            Glyphs::Unicode => border::PLAIN,
            Glyphs::Ascii => ASCII_BORDER,
        }
    }

    /// The rule character (`─`, or `-`).
    pub(crate) fn rule(&self) -> &'static str {
        self.border().horizontal_top
    }

    /// A state's mark.
    pub(crate) fn mark(&self, mark: Mark) -> &'static str {
        self.glyphs.mark(mark)
    }

    /// The separator between the parts of a line (`·`, or `-`).
    pub(crate) fn dot(&self) -> &'static str {
        self.glyphs.dot()
    }

    /// The honest empty cell (`—`, or `-`).
    pub(crate) fn dash(&self) -> &'static str {
        self.glyphs.dash()
    }

    /// `≈`, or its ASCII twin `~`.
    pub(crate) fn approx(&self) -> &'static str {
        match self.glyphs {
            Glyphs::Unicode => "≈",
            Glyphs::Ascii => "~",
        }
    }

    /// The selected row's marker (`▸`, or `>`).
    pub(crate) fn pointer(&self) -> &'static str {
        self.glyphs.title()
    }

    /// `text` with its separators in this glyph set (`·` and `—` become
    /// `-` under the ASCII twins, `→` becomes `->`).
    pub(crate) fn fold(&self, text: &str) -> String {
        match self.glyphs {
            Glyphs::Unicode => text.to_string(),
            Glyphs::Ascii => self.glyphs.fold(text).replace('→', "->").replace('›', ">"),
        }
    }
}

/// One of the 16 ANSI colours by index.
fn ansi(index: u8) -> Color {
    match index {
        1 => Color::Red,
        2 => Color::Green,
        3 => Color::Yellow,
        _ => Color::Cyan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_are_the_line_mode_shades_and_monochrome_keeps_only_dim() {
        let colour = Theme {
            colour: true,
            ..Theme::monochrome()
        };
        assert_eq!(colour.role(Role::Ok), Style::new().fg(Color::Green));
        assert_eq!(colour.role(Role::Warn), Style::new().fg(Color::Yellow));
        assert_eq!(colour.role(Role::Bad), Style::new().fg(Color::Red));
        assert_eq!(colour.role(Role::Handle), Style::new().fg(Color::Cyan));
        assert_eq!(colour.role(Role::Text), Style::new());
        let dim = Style::new().add_modifier(Modifier::DIM);
        assert_eq!(colour.role(Role::Quiet), dim);
        let mono = Theme::monochrome();
        assert_eq!(mono.role(Role::Bad), Style::new());
        assert_eq!(mono.role(Role::Quiet), dim);
        assert_eq!(
            mono.strong(Role::Ok),
            Style::new().add_modifier(Modifier::BOLD)
        );
        assert_eq!(
            mono.selected(),
            Style::new().add_modifier(Modifier::REVERSED)
        );
        let brand = Theme {
            colour: true,
            palette: Palette::Brand256,
            glyphs: Glyphs::Unicode,
        };
        assert_eq!(brand.role(Role::Ok), Style::new().fg(Color::Indexed(84)));
        let truecolor = Theme {
            palette: Palette::BrandTruecolor,
            ..brand
        };
        assert_eq!(
            truecolor.role(Role::Warn),
            Style::new().fg(Color::Rgb(0xff, 0xb0, 0x00))
        );
    }

    #[test]
    fn every_glyph_has_an_ascii_twin() {
        let unicode = Theme::monochrome();
        let ascii = Theme {
            glyphs: Glyphs::Ascii,
            ..unicode
        };
        assert_eq!(
            (unicode.rule(), unicode.dot(), unicode.dash()),
            ("─", "·", "—")
        );
        assert_eq!((ascii.rule(), ascii.dot(), ascii.dash()), ("-", "-", "-"));
        assert_eq!((unicode.approx(), ascii.approx()), ("≈", "~"));
        assert_eq!((unicode.pointer(), ascii.pointer()), ("▸", ">"));
        assert_eq!(ascii.border().top_left, "+");
        assert_eq!(unicode.border().top_left, "┌");
        assert_eq!(ascii.mark(Mark::Parked), "=");
        assert_eq!(ascii.fold("a · b → c — d"), "a - b -> c - d");
        assert_eq!(unicode.fold("a · b"), "a · b");
        assert_eq!(ansi(9), Color::Cyan);
    }
}
