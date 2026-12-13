//! `hekma top`: a live, read-only terminal view of the Fleet (D2: a module
//! of the CLI behind the default-on `top` cargo feature).
//!
//! * [`data`]: what is shown, as plain data, and the messages between the
//!   threads.
//! * [`source`]: the data thread. With no Service Host it reads the state
//!   directory read-only every 2 s; with one it reads the Control API and
//!   follows `GET /v0/events`. It never starts a host.
//! * [`model`]: the screen's state, changed only by keys and data.
//! * [`view`]: the drawing, a pure function of the model and the size.
//! * [`input`]: keys and mouse to actions.
//! * [`term`]: raw mode and the alternate screen, restored on exit and on
//!   panic.
//!
//! `top` changes nothing: it has no action keys in this release (C6 adds
//! them). It is exempt from `--json`, `--dry-run` and `--yes` (D6): an
//! interactive view has no document to print and nothing to confirm.

pub(crate) mod data;
#[cfg(test)]
mod fixtures;
mod input;
mod model;
mod source;
mod term;
mod theme;
mod view;

use std::error::Error;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event};

use self::data::{Feed, Request};
use self::input::{Action, Mode, Pointer};
use self::model::{Model, Msg, Typing};
use self::source::{Feeder, Inbox};
use self::theme::Theme;
use self::view::Geometry;
use crate::error::{RunInvalid, TopNeedsTerminal};

/// The healthy Runs' page size when `--limit` is not given.
pub(crate) const DEFAULT_LIMIT: usize = 200;

/// Two clicks on the same row this close together open it.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// `hekma top`'s flags.
#[derive(Clone, Debug, Default)]
pub struct TopArgs {
    /// Only Runs carrying every `key=value` term.
    pub selector: Option<String>,
    /// The healthy Runs' page size (exceptions are always read in full).
    pub limit: Option<u64>,
    /// Hide the agent log pane (agents print secrets), for a wall screen
    /// or a screen share.
    pub read_only: bool,
    /// Capture the mouse: click selects, the wheel scrolls, a double-click
    /// opens.
    pub mouse: bool,
}

/// Run `hekma top` until `q` or `ctrl-c`.
pub fn run(args: TopArgs) -> Result<(), Box<dyn Error>> {
    let selector = canonical_selector(args.selector.as_deref())?;
    refuse_without_terminal(
        std::io::stdin().is_terminal(),
        std::io::stdout().is_terminal(),
        ci(),
    )?;
    let root = crate::cli::agent::state_root()?;
    let limit = page_size(args.limit);
    let theme = Theme::from_env();
    let (feed_tx, feed_rx) = mpsc::channel();
    let (inbox_tx, inbox_rx) = mpsc::channel();
    spawn_feeder(
        root,
        args.read_only,
        limit,
        selector.clone(),
        feed_tx,
        inbox_rx,
        inbox_tx.clone(),
    )?;
    let mut screen = term::Screen::open(args.mouse)?;
    let mut model = Model::new(args.read_only, args.mouse, selector);
    let result = event_loop(&mut screen, &mut model, &theme, &feed_rx, &inbox_tx);
    drop(screen);
    // The data thread notices the closed channel at its next wait and
    // stops; the stream thread ends with the process.
    result
}

fn spawn_feeder(
    root: PathBuf,
    read_only: bool,
    limit: usize,
    selector: Option<String>,
    out: Sender<Feed>,
    inbox: Receiver<Inbox>,
    inbox_tx: Sender<Inbox>,
) -> std::io::Result<()> {
    let feeder = Feeder::new(root, read_only, limit, selector, out, inbox, inbox_tx);
    std::thread::Builder::new()
        .name("hekma-top-data".into())
        .spawn(move || feeder.run())
        .map(drop)
}

/// The page size for `--limit`: `0` and anything above the cap take the
/// cap, as `hekma ps --limit` does.
fn page_size(limit: Option<u64>) -> usize {
    match limit {
        None => DEFAULT_LIMIT,
        Some(0) => hekma_engine::LISTING_MAX_LIMIT,
        Some(n) => usize::try_from(n)
            .unwrap_or(usize::MAX)
            .min(hekma_engine::LISTING_MAX_LIMIT),
    }
}

/// The Selector in its canonical form, refused (exit 2) when it does not
/// parse.
fn canonical_selector(raw: Option<&str>) -> Result<Option<String>, Box<dyn Error>> {
    raw.map(|raw| {
        raw.parse::<hekma_engine::Selector>()
            .map(|selector| selector.to_string())
            .map_err(|err| {
                Box::new(RunInvalid {
                    message: format!("--selector: {err}"),
                    ..Default::default()
                }) as Box<dyn Error>
            })
    })
    .transpose()
}

/// Whether `CI` is set to anything but an empty or false-like value.
fn ci() -> bool {
    std::env::var("CI").is_ok_and(|value| {
        let value = value.trim().to_ascii_lowercase();
        !value.is_empty() && !matches!(value.as_str(), "0" | "false" | "no" | "off")
    })
}

/// Refuse (exit 2) unless both stdin and stdout are terminals and `CI` is
/// not set: a full-screen view in a pipe or a CI log is noise.
fn refuse_without_terminal(stdin: bool, stdout: bool, ci: bool) -> Result<(), TopNeedsTerminal> {
    let why = if ci {
        "CI is set"
    } else if !stdout {
        "stdout is not a terminal"
    } else if !stdin {
        "stdin is not a terminal"
    } else {
        return Ok(());
    };
    Err(TopNeedsTerminal::split_why(
        "hekma top draws a full-screen view and needs a terminal",
        ", but ",
        why,
        "; for the same data in a script or a log, use ",
        "hekma ps --json (the Runs) or hekma events (the live events)",
    ))
}

fn send(inbox: &Sender<Inbox>, requests: Vec<Request>) {
    for request in requests {
        let _ = inbox.send(Inbox::Request(request));
    }
}

fn event_loop(
    screen: &mut term::Screen,
    model: &mut Model,
    theme: &Theme,
    feed: &Receiver<Feed>,
    inbox: &Sender<Inbox>,
) -> Result<(), Box<dyn Error>> {
    let mut dirty = true;
    let mut geometry = Geometry::default();
    let mut last_click: Option<(Instant, usize)> = None;
    loop {
        loop {
            match feed.try_recv() {
                Ok(item) => {
                    let requests = model.update(Msg::Feed(item));
                    send(inbox, requests);
                    dirty = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return Err("hekma top's data thread stopped".into());
                }
            }
        }
        if dirty {
            screen
                .terminal()
                .draw(|frame| geometry = view::draw(frame, model, theme))?;
            dirty = false;
            if geometry.board_rows > 0 && geometry.board_rows != model.page {
                let requests = model.update(Msg::Page(geometry.board_rows));
                send(inbox, requests);
                dirty = true;
                continue;
            }
        }
        if model.quit {
            return Ok(());
        }
        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        let requests = match event::read()? {
            Event::Key(key) => {
                let mode = if model.typing == Typing::Nothing {
                    Mode::Command
                } else {
                    Mode::Typing
                };
                match input::key(key, mode) {
                    Some(Action::Redraw) => {
                        screen.terminal().clear()?;
                        Vec::new()
                    }
                    Some(action) => model.update(Msg::Action(action)),
                    None => continue,
                }
            }
            Event::Mouse(mouse) if model.mouse => match input::mouse(mouse) {
                Some(Pointer::Wheel(action)) => model.update(Msg::Action(action)),
                Some(Pointer::Click(row)) => {
                    let Some(index) = clicked_row(&geometry, row) else {
                        continue;
                    };
                    let mut requests = model.update(Msg::ClickRow(index));
                    let now = Instant::now();
                    if last_click
                        .is_some_and(|(at, last)| last == index && now - at <= DOUBLE_CLICK)
                    {
                        requests.extend(model.update(Msg::Action(Action::Open)));
                        last_click = None;
                    } else {
                        last_click = Some((now, index));
                    }
                    requests
                }
                None => continue,
            },
            Event::Resize(..) => Vec::new(),
            _ => continue,
        };
        send(inbox, requests);
        screen.set_mouse(model.mouse)?;
        dirty = true;
    }
}

/// The board row (counted from the first on screen) a click on screen row
/// `row` lands on.
fn clicked_row(geometry: &Geometry, row: u16) -> Option<usize> {
    let top = geometry.board_top?;
    let height = geometry.row_height.max(1);
    let index = usize::from(row.checked_sub(top)? / height);
    (index < geometry.board_rows).then_some(index)
}

/// What the integration test drives: the real data thread against a real
/// state root, rendered into a fixed-size text frame, with no terminal.
#[doc(hidden)]
pub mod headless {
    use std::path::PathBuf;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::{Duration, Instant};

    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    use super::data::{Feed, Request, Tab};
    use super::model::{Model, Msg};
    use super::source::Inbox;
    use super::theme::Theme;

    /// A `top` without a terminal: its data thread reads `root`, and
    /// [`Headless::frame`] draws what it has so far.
    pub struct Headless {
        model: Model,
        feed: Receiver<Feed>,
        inbox: Sender<Inbox>,
        size: (u16, u16),
    }

    impl Headless {
        /// Start reading `root` (no Selector, the default page size), drawn
        /// at `width` x `height`.
        pub fn start(root: PathBuf, width: u16, height: u16) -> std::io::Result<Self> {
            let (feed_tx, feed) = mpsc::channel();
            let (inbox, inbox_rx) = mpsc::channel();
            super::spawn_feeder(
                root,
                false,
                super::DEFAULT_LIMIT,
                None,
                feed_tx,
                inbox_rx,
                inbox.clone(),
            )?;
            Ok(Self {
                model: Model::new(false, false, None),
                feed,
                inbox,
                size: (width, height),
            })
        }

        /// Show tab `n` (1 to 5).
        pub fn tab(&mut self, n: usize) {
            let tab = Tab::ALL[n.clamp(1, 5) - 1];
            let requests = self
                .model
                .update(Msg::Action(super::input::Action::Tab(tab)));
            self.send(requests);
        }

        fn send(&self, requests: Vec<Request>) {
            super::send(&self.inbox, requests);
        }

        /// Take what the data thread sent so far and draw it as text, one
        /// line per screen row.
        pub fn frame(&mut self) -> String {
            while let Ok(item) = self.feed.try_recv() {
                let requests = self.model.update(Msg::Feed(item));
                self.send(requests);
            }
            let (width, height) = self.size;
            let area = Rect::new(0, 0, width, height);
            let mut buf = Buffer::empty(area);
            super::view::draw_on(&mut buf, area, &self.model, &Theme::monochrome());
            super::view::text_of(&buf)
        }

        /// Draw until a frame contains `needle` or `within` passes; the
        /// last frame either way.
        pub fn wait_for(&mut self, needle: &str, within: Duration) -> (bool, String) {
            let deadline = Instant::now() + within;
            loop {
                let frame = self.frame();
                if frame.contains(needle) {
                    return (true, frame);
                }
                if Instant::now() >= deadline {
                    return (false, frame);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_refuses_without_a_terminal_and_under_ci() {
        assert!(refuse_without_terminal(true, true, false).is_ok());
        for (stdin, stdout, ci, why) in [
            (true, true, true, "CI is set"),
            (true, false, false, "stdout is not a terminal"),
            (false, true, false, "stdin is not a terminal"),
        ] {
            let err = refuse_without_terminal(stdin, stdout, ci).unwrap_err();
            assert!(err.message.contains(why), "{}", err.message);
            assert!(err.message.contains("hekma ps --json"));
            assert!(err.message.contains("hekma events"));
            let boxed: Box<dyn Error> = Box::new(err);
            assert_eq!(
                crate::exit_code::classify(boxed.as_ref()),
                crate::exit_code::ExitCode::Usage
            );
        }
    }

    #[test]
    fn a_selector_is_checked_and_made_canonical() {
        assert_eq!(canonical_selector(None).unwrap(), None);
        assert_eq!(
            canonical_selector(Some("team=pay,env=prod")).unwrap(),
            Some(
                "team=pay,env=prod"
                    .parse::<hekma_engine::Selector>()
                    .unwrap()
                    .to_string()
            )
        );
        assert!(canonical_selector(Some("not a selector")).is_err());
    }

    #[test]
    fn the_page_size_follows_ps() {
        assert_eq!(page_size(None), DEFAULT_LIMIT);
        assert_eq!(page_size(Some(0)), hekma_engine::LISTING_MAX_LIMIT);
        assert_eq!(page_size(Some(5)), 5);
        assert_eq!(page_size(Some(u64::MAX)), hekma_engine::LISTING_MAX_LIMIT);
    }

    #[test]
    fn a_click_lands_on_the_row_under_it() {
        let table = Geometry {
            board_top: Some(5),
            board_rows: 10,
            row_height: 1,
        };
        assert_eq!(clicked_row(&table, 4), None);
        assert_eq!(clicked_row(&table, 5), Some(0));
        assert_eq!(clicked_row(&table, 14), Some(9));
        assert_eq!(clicked_row(&table, 15), None);
        let cards = Geometry {
            row_height: 2,
            ..table
        };
        assert_eq!(clicked_row(&cards, 8), Some(1));
        assert_eq!(clicked_row(&Geometry::default(), 3), None);
    }
}
