//! Keys and mouse to actions (C4). Pure: a key event in, an action out.
//!
//! **No key has a harmless meaning in one case and a destructive one in
//! the other** (Appendix C #18). Every action key is a lower-case letter
//! whose capital does nothing; the only capitals, `G` and `Z`, move and
//! hide, and their lower cases (`g`, nothing) are harmless too. So caps
//! lock never turns a view key into an action. No action key acts without
//! asking unless it only undoes a parking (`r` resume, `u` release) or
//! edits labels (`e`); everything else opens a dialog that only `y`
//! confirms.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use super::action::Verb;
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
    /// `enter` while typing, or in a dialog (which it never confirms).
    Submit,
    /// An action key: `p r h u d t w c v b e`.
    Verb(Verb),
    /// `space`: mark the selected Run, or unmark it.
    Mark,
    /// `*`: the next set verb acts on every Run the Selector matches.
    WholeSelector,
    /// `y` in a dialog: the only key that confirms.
    Yes,
    /// `n` in a dialog.
    No,
    /// `tab` in an editor: the next field.
    NextField,
    /// `shift-tab` in an editor: the field before.
    PrevField,
    /// `←` in an editor.
    Left,
    /// `→` in an editor.
    Right,
}

/// Whether the keyboard is typing (find, Selector) or giving commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Keys are commands.
    Command,
    /// Keys type text; `enter` submits, `esc` cancels.
    Typing,
    /// A yes-or-no dialog: `y` confirms, `n` and `esc` cancel, `enter`
    /// never confirms.
    Dialog,
    /// An editor dialog (budget, labels, route): keys type, `tab` and the
    /// arrows move between fields, `enter` submits, `esc` cancels.
    Editor,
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
    if mode == Mode::Dialog {
        return match event.code {
            KeyCode::Char('y') => Some(Action::Yes),
            KeyCode::Char('n') => Some(Action::No),
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Esc => Some(Action::Back),
            KeyCode::Enter => Some(Action::Submit),
            KeyCode::Char(c @ ('-' | '+')) => Some(Action::Type(c)),
            _ => None,
        };
    }
    if mode == Mode::Editor {
        return match event.code {
            KeyCode::Enter => Some(Action::Submit),
            KeyCode::Esc => Some(Action::Back),
            KeyCode::Backspace => Some(Action::Erase),
            KeyCode::Tab => Some(Action::NextField),
            KeyCode::BackTab => Some(Action::PrevField),
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Left => Some(Action::Left),
            KeyCode::Right => Some(Action::Right),
            KeyCode::Char(c) => Some(Action::Type(c)),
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
        KeyCode::Char(' ') => Action::Mark,
        KeyCode::Char('*') => Action::WholeSelector,
        KeyCode::Char(c) => Action::Verb(Verb::of_key(c)?),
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
        assert_eq!(
            key(press(KeyCode::Char(' ')), Mode::Command),
            Some(Action::Mark)
        );
        assert_eq!(
            key(press(KeyCode::Char('*')), Mode::Command),
            Some(Action::WholeSelector)
        );
        for verb in Verb::ALL {
            assert_eq!(
                key(press(KeyCode::Char(verb.key())), Mode::Command),
                Some(Action::Verb(verb)),
                "{verb:?}"
            );
        }
        assert_eq!(key(press(KeyCode::Tab), Mode::Command), None);
    }

    /// Appendix C #18: no key is harmless in one case and destructive in
    /// the other. Every action key's capital does nothing, and the only
    /// capitals that do something (`G`, `Z`) are not actions, nor are
    /// their lower cases.
    #[test]
    fn caps_lock_never_turns_a_key_into_an_action() {
        for c in 'a'..='z' {
            let lower = key(press(KeyCode::Char(c)), Mode::Command);
            let upper = key(press(KeyCode::Char(c.to_ascii_uppercase())), Mode::Command);
            let acts = |a: Option<Action>| matches!(a, Some(Action::Verb(_)));
            if acts(lower) {
                assert_eq!(upper, None, "{c}: an action key's capital must do nothing");
            }
            assert!(!acts(upper), "{c}: no capital is an action");
        }
    }

    #[test]
    fn a_dialog_confirms_only_on_y() {
        let at = |code| key(press(code), Mode::Dialog);
        assert_eq!(at(KeyCode::Char('y')), Some(Action::Yes));
        assert_eq!(at(KeyCode::Char('Y')), None);
        assert_eq!(at(KeyCode::Char('n')), Some(Action::No));
        assert_eq!(at(KeyCode::Esc), Some(Action::Back));
        // `enter` never confirms: it is its own action, which the model
        // answers with a hint.
        assert_eq!(at(KeyCode::Enter), Some(Action::Submit));
        assert_eq!(at(KeyCode::Char('-')), Some(Action::Type('-')));
        assert_eq!(at(KeyCode::Char('+')), Some(Action::Type('+')));
        // An action key in a dialog does nothing (no second action stacks
        // behind the first).
        assert_eq!(at(KeyCode::Char('t')), None);
        assert_eq!(at(KeyCode::Char(' ')), None);
    }

    #[test]
    fn an_editor_types_and_moves_between_fields() {
        let at = |code| key(press(code), Mode::Editor);
        assert_eq!(at(KeyCode::Char('y')), Some(Action::Type('y')));
        assert_eq!(at(KeyCode::Char('q')), Some(Action::Type('q')));
        assert_eq!(at(KeyCode::Tab), Some(Action::NextField));
        assert_eq!(at(KeyCode::BackTab), Some(Action::PrevField));
        assert_eq!(at(KeyCode::Left), Some(Action::Left));
        assert_eq!(at(KeyCode::Right), Some(Action::Right));
        assert_eq!(at(KeyCode::Enter), Some(Action::Submit));
        assert_eq!(at(KeyCode::Esc), Some(Action::Back));
    }

    #[test]
    fn control_keys_work_in_every_mode() {
        for mode in [Mode::Command, Mode::Typing, Mode::Dialog, Mode::Editor] {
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
