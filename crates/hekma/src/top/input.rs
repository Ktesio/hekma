//! Keys and mouse to actions (C4). Pure: a key event in, an action out.
//!
//! `top` is read-only in this release: there are no action keys yet, so no
//! key pauses, stops, holds or edits anything. Lower case moves and views;
//! the one capital, `Z`, only hides ended Runs from the board.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use super::data::Tab;

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// `↑`, `k`.
    Up,
    /// `↓`, `j`.
    Down,
    /// `PgUp`.
    PageUp,
    /// `PgDn`.
    PageDown,
    /// `g`, `Home`.
    First,
    /// `G`, `End`.
    Last,
    /// `enter`: open the selected Run.
    Open,
    /// `esc`: back, or cancel what is typed.
    Back,
    /// `1` to `5`.
    Tab(Tab),
    /// `f`: find by name or id among the loaded rows.
    Find,
    /// `/`: a Selector, as `--selector`.
    Selector,
    /// `s`: the next sort order.
    Sort,
    /// `x`: exceptions only, or every Run.
    Exceptions,
    /// `Z`: clear ended Runs from the board.
    ClearEnded,
    /// `?`: the key help.
    Help,
    /// `q`, `ctrl-c`.
    Quit,
    /// `ctrl-r`: read and reconnect now.
    Retry,
    /// `ctrl-l`: redraw the whole screen.
    Redraw,
    /// `m`: capture the mouse, or let it go.
    ToggleMouse,
    /// A character typed into find or the Selector.
    Type(char),
    /// `backspace` while typing.
    Erase,
    /// `enter` while typing.
    Submit,
}

/// Whether the keyboard is typing (find, Selector) or giving commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Keys are commands.
    Command,
    /// Keys type text; `enter` submits, `esc` cancels.
    Typing,
}

/// The action for one key event, if it has one.
pub(crate) fn key(event: KeyEvent, mode: Mode) -> Option<Action> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl {
        return match event.code {
            KeyCode::Char('c') => Some(Action::Quit),
            KeyCode::Char('r') => Some(Action::Retry),
            KeyCode::Char('l') => Some(Action::Redraw),
            _ => None,
        };
    }
    if mode == Mode::Typing {
        return match event.code {
            KeyCode::Enter => Some(Action::Submit),
            KeyCode::Esc => Some(Action::Back),
            KeyCode::Backspace => Some(Action::Erase),
            KeyCode::Char(c) => Some(Action::Type(c)),
            _ => None,
        };
    }
    Some(match event.code {
        KeyCode::Up | KeyCode::Char('k') => Action::Up,
        KeyCode::Down | KeyCode::Char('j') => Action::Down,
        KeyCode::PageUp => Action::PageUp,
        KeyCode::PageDown => Action::PageDown,
        KeyCode::Home | KeyCode::Char('g') => Action::First,
        KeyCode::End | KeyCode::Char('G') => Action::Last,
        KeyCode::Enter => Action::Open,
        KeyCode::Esc => Action::Back,
        KeyCode::Char('1') => Action::Tab(Tab::Runs),
        KeyCode::Char('2') => Action::Tab(Tab::Fleet),
        KeyCode::Char('3') => Action::Tab(Tab::Policies),
        KeyCode::Char('4') => Action::Tab(Tab::Calls),
        KeyCode::Char('5') => Action::Tab(Tab::Host),
        KeyCode::Char('f') => Action::Find,
        KeyCode::Char('/') => Action::Selector,
        KeyCode::Char('s') => Action::Sort,
        KeyCode::Char('x') => Action::Exceptions,
        KeyCode::Char('Z') => Action::ClearEnded,
        KeyCode::Char('?') => Action::Help,
        KeyCode::Char('q') => Action::Quit,
        KeyCode::Char('m') => Action::ToggleMouse,
        _ => return None,
    })
}

/// What the mouse asks for, when it is captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    /// A left click at this screen row.
    Click(u16),
    /// The wheel: up or down one row.
    Wheel(Action),
}

/// The pointer action for one mouse event, if it has one.
pub(crate) fn mouse(event: MouseEvent) -> Option<Pointer> {
    match event.kind {
        MouseEventKind::Down(ratatui::crossterm::event::MouseButton::Left) => {
            Some(Pointer::Click(event.row))
        }
        MouseEventKind::ScrollUp => Some(Pointer::Wheel(Action::Up)),
        MouseEventKind::ScrollDown => Some(Pointer::Wheel(Action::Down)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyEventState, MouseButton};

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn command_keys_map_to_their_actions() {
        let cases = [
            (KeyCode::Up, Action::Up),
            (KeyCode::Char('k'), Action::Up),
            (KeyCode::Down, Action::Down),
            (KeyCode::Char('j'), Action::Down),
            (KeyCode::PageUp, Action::PageUp),
            (KeyCode::PageDown, Action::PageDown),
            (KeyCode::Home, Action::First),
            (KeyCode::Char('g'), Action::First),
            (KeyCode::End, Action::Last),
            (KeyCode::Char('G'), Action::Last),
            (KeyCode::Enter, Action::Open),
            (KeyCode::Esc, Action::Back),
            (KeyCode::Char('1'), Action::Tab(Tab::Runs)),
            (KeyCode::Char('2'), Action::Tab(Tab::Fleet)),
            (KeyCode::Char('3'), Action::Tab(Tab::Policies)),
            (KeyCode::Char('4'), Action::Tab(Tab::Calls)),
            (KeyCode::Char('5'), Action::Tab(Tab::Host)),
            (KeyCode::Char('f'), Action::Find),
            (KeyCode::Char('/'), Action::Selector),
            (KeyCode::Char('s'), Action::Sort),
            (KeyCode::Char('x'), Action::Exceptions),
            (KeyCode::Char('Z'), Action::ClearEnded),
            (KeyCode::Char('?'), Action::Help),
            (KeyCode::Char('q'), Action::Quit),
            (KeyCode::Char('m'), Action::ToggleMouse),
        ];
        for (code, action) in cases {
            assert_eq!(key(press(code), Mode::Command), Some(action), "{code:?}");
        }
        // No action keys in the read-only release: these do nothing.
        for idle in ['p', 'h', 'S', 'X', 'C', 'b', 'd', 'r', 'z', 'X'] {
            assert_eq!(
                key(press(KeyCode::Char(idle)), Mode::Command),
                None,
                "{idle}"
            );
        }
        assert_eq!(key(press(KeyCode::Tab), Mode::Command), None);
    }

    #[test]
    fn control_keys_work_in_every_mode() {
        for mode in [Mode::Command, Mode::Typing] {
            let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
            assert_eq!(key(ctrl('c'), mode), Some(Action::Quit));
            assert_eq!(key(ctrl('r'), mode), Some(Action::Retry));
            assert_eq!(key(ctrl('l'), mode), Some(Action::Redraw));
            assert_eq!(key(ctrl('x'), mode), None);
        }
    }

    #[test]
    fn typing_keys_type_and_submit() {
        assert_eq!(
            key(press(KeyCode::Char('q')), Mode::Typing),
            Some(Action::Type('q'))
        );
        assert_eq!(
            key(press(KeyCode::Enter), Mode::Typing),
            Some(Action::Submit)
        );
        assert_eq!(key(press(KeyCode::Esc), Mode::Typing), Some(Action::Back));
        assert_eq!(
            key(press(KeyCode::Backspace), Mode::Typing),
            Some(Action::Erase)
        );
        assert_eq!(key(press(KeyCode::Left), Mode::Typing), None);
    }

    #[test]
    fn a_key_release_does_nothing() {
        let release = KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Release,
            state: KeyEventState::NONE,
        };
        assert_eq!(key(release, Mode::Command), None);
    }

    #[test]
    fn the_mouse_clicks_and_scrolls() {
        let at = |kind| MouseEvent {
            kind,
            column: 3,
            row: 7,
            modifiers: KeyModifiers::NONE,
        };
        assert_eq!(
            mouse(at(MouseEventKind::Down(MouseButton::Left))),
            Some(Pointer::Click(7))
        );
        assert_eq!(
            mouse(at(MouseEventKind::ScrollUp)),
            Some(Pointer::Wheel(Action::Up))
        );
        assert_eq!(
            mouse(at(MouseEventKind::ScrollDown)),
            Some(Pointer::Wheel(Action::Down))
        );
        assert_eq!(mouse(at(MouseEventKind::Moved)), None);
    }
}
