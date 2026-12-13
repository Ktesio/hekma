//! The waiting line a slow verb shows while the Service Host works:
//!
//! ```text
//! … stopping echo1 · 12 s of 30 s
//! ```
//!
//! Only on a terminal's stderr, rewritten once a second on a plain thread
//! (no async), and cleared before the verb prints its result. A pipe, a log
//! file or a test never sees it.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use super::look::Look;
use super::palette::Role;

/// The waiting line after `elapsed` whole seconds of a wait bounded by
/// `bound` seconds, when it has one.
pub(crate) fn waiting_text(look: Look, doing: &str, elapsed: u64, bound: Option<u64>) -> String {
    let of = bound
        .map(|bound| format!(" of {bound} s"))
        .unwrap_or_default();
    look.paint(
        Role::Quiet,
        format!(
            "{} {doing} {} {elapsed} s{of}",
            look.glyphs.ellipsis(),
            look.glyphs.dot()
        ),
    )
}

/// A running waiting line; dropping it stops and clears the line.
pub(crate) struct Ticker {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Ticker {
    /// Show `… <doing> · N s[ of <bound> s]` on stderr once a second, when
    /// stderr is a terminal; otherwise a ticker that does nothing.
    pub(crate) fn start(doing: String, bound: Option<u64>) -> Self {
        let term = console::Term::stderr();
        if !term.is_term() {
            return Self::idle();
        }
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("waiting-line".to_string())
            .spawn(move || {
                let look = Look::stderr();
                let mut elapsed = 0u64;
                let mut drawn = false;
                while let Err(RecvTimeoutError::Timeout) =
                    stopped.recv_timeout(Duration::from_secs(1))
                {
                    elapsed += 1;
                    let _ = term.clear_line();
                    let _ = term.write_str(&waiting_text(look, &doing, elapsed, bound));
                    drawn = true;
                }
                if drawn {
                    let _ = term.clear_line();
                }
            })
            .ok();
        Self {
            stop: Some(stop),
            thread,
        }
    }

    /// A ticker that shows nothing.
    pub(crate) fn idle() -> Self {
        Self {
            stop: None,
            thread: None,
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::palette::Palette;
    use super::*;

    #[test]
    fn the_waiting_line_counts_seconds_against_its_bound() {
        let look = Look::forced(false, Palette::Ansi, Glyphs::Unicode);
        assert_eq!(
            waiting_text(look, "stopping echo1", 12, Some(30)),
            "… stopping echo1 · 12 s of 30 s"
        );
        assert_eq!(
            waiting_text(look, "starting echo1", 3, None),
            "… starting echo1 · 3 s"
        );
        let ascii = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(
            waiting_text(ascii, "draining a", 1, Some(5)),
            "... draining a - 1 s of 5 s"
        );
    }

    #[test]
    fn a_ticker_off_a_terminal_does_nothing_and_drops_cleanly() {
        // `cargo test` captures stderr, so this is the pipe case; the idle
        // ticker and a started one both drop without waiting.
        let started = std::time::Instant::now();
        drop(Ticker::start("stopping x".into(), Some(30)));
        drop(Ticker::idle());
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
