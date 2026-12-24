//! `hekma top`: a live terminal view of the Fleet, with actions that ask
//! first (D2: a module of the CLI behind the default-on `top` cargo
//! feature).
//!
//! * [`data`]: what is shown, as plain data, and the messages between the
//!   threads.
//! * [`source`]: the data thread. With no Service Host it reads the state
//!   directory read-only every 2 s; with one it reads the Control API and
//!   follows `GET /v0/events`. It never starts a host. With `--host` it
//!   reads a remote host's Control API over HTTPS instead.
//! * [`action`]: the verbs, the rule that says which ask first (D4), and
//!   the words of their dialogs. Pure.
//! * [`worker`]: one thread per action in flight: plan, re-check on `y`,
//!   act.
//! * [`model`]: the screen's state, changed only by keys and data.
//! * [`view`]: the drawing, a pure function of the model and the size.
//! * [`input`]: keys and mouse to actions.
//! * [`term`]: raw mode and the alternate screen, restored on exit and on
//!   panic.
//!
//! Its actions (C6) ask first, with the host's dry-run plan, unless they
//! only undo a parking (resume, release) or edit labels; `--read-only`
//! turns every action key off and never starts a host. `top` is exempt
//! from `--json`, `--dry-run` and `--yes` (D6): an interactive view has no
//! document to print, and its own dialogs are its confirmation.

mod action;
pub(crate) mod data;
#[cfg(test)]
mod fixtures;
mod input;
mod model;
mod source;
mod term;
mod theme;
mod view;
mod worker;

use std::error::Error;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event};

use self::data::{Feed, Request};
use self::input::{Action, Pointer};
use self::model::{Model, Msg};
use self::source::{Feeder, Inbox};
use self::theme::Theme;
use self::view::Geometry;
use self::worker::Connector;
use crate::cli::host_client::RemoteHost;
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
    /// Only read: every action key is off, no host is ever started, and
    /// the agent log pane is hidden (agents print secrets), for a wall
    /// screen or a screen share.
    pub read_only: bool,
    /// Capture the mouse: click selects, the wheel scrolls, a double-click
    /// opens.
    pub mouse: bool,
    /// `--host`: a remote Service Host's URL (https, or http on loopback).
    pub host: Option<String>,
    /// `--bearer-secret`: the secret holding the remote host's bearer
    /// token, resolved as `serve` does (the environment, then
    /// `secrets.toml`).
    pub bearer_secret: Option<String>,
    /// `--ca-cert`: a PEM file of extra roots to trust for the remote host,
    /// tried after the built-in web roots.
    pub ca_cert: Option<PathBuf>,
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
    let remote = remote_host(&args, &root)?;
    let limit = page_size(args.limit);
    let theme = Theme::from_env();
    let (feed_tx, feed_rx) = mpsc::channel();
    let (inbox_tx, inbox_rx) = mpsc::channel();
    let remote_shared = remote.map(|spec| std::sync::Arc::new(std::sync::Mutex::new(spec)));
    let connector = match &remote_shared {
        Some(spec) => Connector::Remote(std::sync::Arc::clone(spec)),
        None => Connector::Local(root.clone()),
    };
    let mut model = Model::new(args.read_only, args.mouse, selector.clone());
    model = match &remote_shared {
        Some(spec) => model.with_remote(spec.lock().unwrap_or_else(|p| p.into_inner()).url.clone()),
        None => model.with_state_dir(root.display().to_string()),
    };
    spawn_feeder(
        root,
        args.read_only,
        limit,
        selector,
        remote_shared,
        feed_tx.clone(),
        inbox_rx,
        inbox_tx.clone(),
    )?;
    let dispatch = Dispatch {
        inbox: inbox_tx,
        feed: feed_tx,
        connector,
    };
    let mut screen = term::Screen::open(args.mouse)?;
    let result = event_loop(&mut screen, &mut model, &theme, &feed_rx, &dispatch);
    drop(screen);
    // The data thread notices the closed channel at its next wait and
    // stops; the stream thread ends with the process.
    result
}

/// The remote host `--host` names, with its token and extra roots, or
/// `None` for the state root's own host.
fn remote_host(
    args: &TopArgs,
    root: &std::path::Path,
) -> Result<Option<RemoteHost>, Box<dyn Error>> {
    let usage = |message: String| -> Box<dyn Error> {
        Box::new(RunInvalid {
            message,
            ..Default::default()
        })
    };
    let Some(raw) = args.host.as_deref() else {
        if args.bearer_secret.is_some() || args.ca_cert.is_some() {
            return Err(usage(
                "--bearer-secret and --ca-cert go with --host <https://…>; without it top reads \
                 this state directory's own host"
                    .to_string(),
            ));
        }
        return Ok(None);
    };
    let url = crate::cli::host_client::remote_url(raw).map_err(usage)?;
    let Some(name) = args.bearer_secret.as_deref() else {
        return Err(usage(
            "--host needs --bearer-secret <NAME>: the secret holding the host's bearer token \
             (resolved from the environment, then secrets.toml)"
                .to_string(),
        ));
    };
    let secrets = hekma_engine::paths::EnginePaths::new(Some(root.to_path_buf()))
        .map_err(|err| usage(err.to_string()))?
        .secrets_file();
    let token = hekma_engine::ports::CompositeSecretResolver::env_then_file(secrets.clone())
        .require(name)
        .map_err(|err| usage(format!("--bearer-secret {name}: {err}")))?;
    let ca_certs = match &args.ca_cert {
        None => Vec::new(),
        Some(file) => {
            let pem = std::fs::read(file)
                .map_err(|err| usage(format!("--ca-cert {}: {err}", file.display())))?;
            crate::cli::host_client::ca_certs_of(&pem, &file.display().to_string())
                .map_err(usage)?
        }
    };
    Ok(Some(RemoteHost {
        url,
        token: std::sync::Arc::new(token),
        ca_certs,
        bearer_secret_ref: Some((name.to_string(), secrets)),
    }))
}

/// Where the screen's requests go: reads to the data thread, actions to a
/// thread of their own each.
struct Dispatch {
    inbox: Sender<Inbox>,
    feed: Sender<Feed>,
    connector: Connector,
}

#[allow(clippy::too_many_arguments)]
fn spawn_feeder(
    root: PathBuf,
    read_only: bool,
    limit: usize,
    selector: Option<String>,
    remote: Option<std::sync::Arc<std::sync::Mutex<RemoteHost>>>,
    out: Sender<Feed>,
    inbox: Receiver<Inbox>,
    inbox_tx: Sender<Inbox>,
) -> std::io::Result<()> {
    let feeder = Feeder::new(root, read_only, limit, selector, out, inbox, inbox_tx).remote(remote);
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

fn send(dispatch: &Dispatch, requests: Vec<Request>) {
    for request in requests {
        match request {
            Request::Action(request) => {
                worker::spawn(dispatch.connector.clone(), *request, dispatch.feed.clone())
            }
            request => {
                let _ = dispatch.inbox.send(Inbox::Request(request));
            }
        }
    }
}

fn event_loop(
    screen: &mut term::Screen,
    model: &mut Model,
    theme: &Theme,
    feed: &Receiver<Feed>,
    inbox: &Dispatch,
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
            Event::Key(key) => match input::key(key, model.mode()) {
                Some(Action::Redraw) => {
                    screen.terminal().clear()?;
                    Vec::new()
                }
                Some(action) => model.update(Msg::Action(action)),
                None => continue,
            },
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

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::data::{Feed, Request, Tab};
    use super::model::{Model, Msg};
    use super::theme::Theme;
    use super::worker::Connector;
    use super::Dispatch;

    /// A `top` without a terminal: its data thread reads `root`, and
    /// [`Headless::frame`] draws what it has so far.
    pub struct Headless {
        model: Model,
        feed: Receiver<Feed>,
        dispatch: Dispatch,
        size: (u16, u16),
    }

    impl Headless {
        /// Start reading `root` (no Selector, the default page size), drawn
        /// at `width` x `height`.
        pub fn start(root: PathBuf, width: u16, height: u16) -> std::io::Result<Self> {
            let (feed_tx, feed): (Sender<Feed>, Receiver<Feed>) = mpsc::channel();
            let (inbox, inbox_rx) = mpsc::channel();
            super::spawn_feeder(
                root.clone(),
                false,
                super::DEFAULT_LIMIT,
                None,
                None,
                feed_tx.clone(),
                inbox_rx,
                inbox.clone(),
            )?;
            Ok(Self {
                model: Model::new(false, false, None).with_state_dir("<state>"),
                feed,
                dispatch: Dispatch {
                    inbox,
                    feed: feed_tx,
                    connector: Connector::Local(root),
                },
                size: (width, height),
            })
        }

        /// Press a key, as the terminal would send it (`'p'`, `'y'`, `'\n'`
        /// for enter, `'\x1b'` for esc).
        pub fn press(&mut self, key: char) {
            self.frame();
            let code = match key {
                '\n' => KeyCode::Enter,
                '\x1b' => KeyCode::Esc,
                c => KeyCode::Char(c),
            };
            let event = KeyEvent::new(code, KeyModifiers::NONE);
            if let Some(action) = super::input::key(event, self.model.mode()) {
                let requests = self.model.update(Msg::Action(action));
                self.send(requests);
            }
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
            super::send(&self.dispatch, requests);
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

    fn args(host: Option<&str>, bearer: Option<&str>, ca: Option<PathBuf>) -> TopArgs {
        TopArgs {
            selector: None,
            limit: None,
            read_only: false,
            mouse: false,
            host: host.map(str::to_string),
            bearer_secret: bearer.map(str::to_string),
            ca_cert: ca,
        }
    }

    fn usage_message(result: Result<Option<RemoteHost>, Box<dyn Error>>) -> String {
        let err = result.expect_err("a usage error");
        assert_eq!(
            crate::exit_code::classify(err.as_ref()),
            crate::exit_code::ExitCode::Usage
        );
        err.to_string()
    }

    #[test]
    fn host_flags_are_checked_before_the_screen_opens() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(remote_host(&args(None, None, None), root)
            .unwrap()
            .is_none());
        let alone = usage_message(remote_host(&args(None, Some("T"), None), root));
        assert!(alone.contains("go with --host"), "{alone}");
        let clear = usage_message(remote_host(
            &args(Some("http://fleet.example:7420"), Some("T"), None),
            root,
        ));
        assert!(clear.contains("use https://"), "{clear}");
        let no_bearer = usage_message(remote_host(
            &args(Some("https://fleet.example:7420"), None, None),
            root,
        ));
        assert!(no_bearer.contains("--bearer-secret <NAME>"), "{no_bearer}");
        let unknown = usage_message(remote_host(
            &args(
                Some("https://fleet.example:7420"),
                Some("HEKMA_TOP_TEST_NO_SUCH_SECRET_8C1F"),
                None,
            ),
            root,
        ));
        assert!(
            unknown.contains("--bearer-secret HEKMA_TOP_TEST_NO_SUCH_SECRET_8C1F"),
            "{unknown}"
        );
        // A name the environment holds resolves; the CA file is read.
        std::env::set_var("HEKMA_TOP_TEST_BEARER_8C1F", "secret-token");
        let missing = usage_message(remote_host(
            &args(
                Some("https://fleet.example:7420/"),
                Some("HEKMA_TOP_TEST_BEARER_8C1F"),
                Some(root.join("absent.pem")),
            ),
            root,
        ));
        assert!(missing.contains("--ca-cert"), "{missing}");
        let empty = root.join("empty.pem");
        std::fs::write(&empty, "no certificate here").unwrap();
        let none = usage_message(remote_host(
            &args(
                Some("https://fleet.example:7420"),
                Some("HEKMA_TOP_TEST_BEARER_8C1F"),
                Some(empty),
            ),
            root,
        ));
        assert!(none.contains("no PEM certificate"), "{none}");
        let ca = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../hekma-host/tests/fixtures/tls/ec-p256.crt");
        let spec = remote_host(
            &args(
                Some("https://fleet.example:7420/"),
                Some("HEKMA_TOP_TEST_BEARER_8C1F"),
                Some(ca),
            ),
            root,
        )
        .unwrap()
        .unwrap();
        assert_eq!(spec.url, "https://fleet.example:7420");
        assert_eq!(spec.token.expose_secret(), "secret-token");
        assert_eq!(spec.ca_certs.len(), 1);
        // The token never shows in a debug print.
        assert!(!format!("{spec:?}").contains("secret-token"));
    }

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
