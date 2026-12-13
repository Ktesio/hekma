//! How a piece of human output looks: whether it is coloured, in which
//! shades, and in which glyph set.
//!
//! Every renderer takes a [`Look`] instead of reading process-wide switches,
//! so a test renders with colour on or off, in either glyph set, on its own
//! thread, without seeing another test's choice (`cargo test` runs tests on
//! parallel threads). The binary's renderers use [`Look::stdout`] or
//! [`Look::stderr`], which follow that stream's colour decision
//! (`ui::color`), the palette (`ui::palette`) and the glyph set
//! (`ui::marks`).

use std::fmt::Display;

use console::Style;

use super::marks::{glyphs, Glyphs};
use super::palette::{paint_on, palette, Palette, Role, Stream};

/// Whether output is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Colour {
    /// As the stream's colour decision says.
    Stream(Stream),
    /// On or off, whatever any stream says (tests).
    #[cfg(test)]
    Forced(bool),
}

/// How a renderer draws: the colour decision, the palette and the glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    colour: Colour,
    palette: Palette,
    pub(crate) glyphs: Glyphs,
}

impl Look {
    /// The look of this process's stdout.
    pub(crate) fn stdout() -> Self {
        Self {
            colour: Colour::Stream(Stream::Stdout),
            palette: palette(),
            glyphs: glyphs(),
        }
    }

    /// The look of this process's stderr.
    pub(crate) fn stderr() -> Self {
        Self {
            colour: Colour::Stream(Stream::Stderr),
            ..Self::stdout()
        }
    }

    /// A look with colour forced on or off, whatever the streams say.
    #[cfg(test)]
    pub(crate) fn forced(colour: bool, palette: Palette, glyphs: Glyphs) -> Self {
        Self {
            colour: Colour::Forced(colour),
            palette,
            glyphs,
        }
    }

    fn base(self) -> Style {
        match self.colour {
            Colour::Stream(stream) => stream.base(),
            #[cfg(test)]
            Colour::Forced(on) => Style::new().force_styling(on),
        }
    }

    /// `text` in `role`'s colour. With colour off it is exactly `text`.
    pub(crate) fn paint(self, role: Role, text: impl Display) -> String {
        paint_on(self.palette, role, text, self.base())
    }

    /// [`Look::paint`] in bold, for the one subject a line has.
    pub(crate) fn paint_bold(self, role: Role, text: impl Display) -> String {
        paint_on(self.palette, role, text, self.base().bold())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forced_look_paints_whatever_the_streams_say() {
        let on = Look::forced(true, Palette::Ansi, Glyphs::Unicode);
        assert_eq!(on.paint(Role::Ok, "x"), "\u{1b}[32mx\u{1b}[0m");
        assert_eq!(
            on.paint_bold(Role::Bad, "x"),
            "\u{1b}[31m\u{1b}[1mx\u{1b}[0m"
        );
        let off = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(off.paint_bold(Role::Ok, "x"), "x");
        assert_eq!(off.glyphs, Glyphs::Ascii);
        // The process looks follow the streams; their text never changes.
        assert_eq!(
            console::strip_ansi_codes(&Look::stdout().paint(Role::Warn, "w")),
            "w"
        );
        assert_eq!(
            console::strip_ansi_codes(&Look::stderr().paint(Role::Warn, "w")),
            "w"
        );
    }
}
