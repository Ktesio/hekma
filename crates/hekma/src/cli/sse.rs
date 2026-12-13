//! A blocking reader for a `text/event-stream` body (the Control API's
//! `GET /v0/events`), shared by `hekma events` and the live views that follow
//! it. Synchronous by design: the CLI carries no async (the embed-clean audit
//! pins that), so a thread reads the stream and hands each item on.
//!
//! The parse follows the HTML Living Standard's event-stream rules:
//!
//! * a line ends at `\n`, `\r\n` or a lone `\r`;
//! * a line that starts with `:` is a comment (the host's keep-alive);
//! * `field: value` sets a field, with one space after the colon dropped; a
//!   line with no colon is a field with an empty value;
//! * `data` lines are joined with `\n`; `id` sets the frame's id (a value
//!   holding a NUL is ignored); `event` names the frame's type; `retry` and
//!   unknown fields are ignored;
//! * an empty line ends the frame. A frame with no `data` line dispatches
//!   nothing, and a frame still open when the stream ends is dropped (the
//!   standard's rule: it was never completed).
//!
//! Unlike a browser's `EventSource`, the id here is the frame's OWN `id:`
//! line, not the last one seen: the host's gap and error markers (`lagged`,
//! `filter-error`, `replay-error`) carry none on purpose, and a reader must
//! not give them the previous event's position.
//!
//! A half-open TCP connection (a host machine that slept, a dropped route)
//! never errors on its own, so a reader that only blocks would wait for
//! ever. [`TimedReader`] reads on its own thread and gives up when nothing,
//! not even the host's keep-alive comment, has arrived for
//! [`SILENCE_LIMIT`]: three missed keep-alives read as a lost host.

use std::io::{self, BufRead};
use std::sync::mpsc;
use std::time::Duration;

/// How long a stream may stay silent before it reads as lost: three of the
/// host's keep-alive intervals ([`hekma_host::SSE_KEEP_ALIVE`], 15 s).
pub(crate) const SILENCE_LIMIT: Duration =
    Duration::from_secs(hekma_host::SSE_KEEP_ALIVE.as_secs() * 3);

/// One dispatched event-stream frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SseFrame {
    /// The frame's own `id:` value, when it carried one.
    pub(crate) id: Option<String>,
    /// The frame's `event:` type, when it named one.
    pub(crate) event: Option<String>,
    /// The `data:` lines, joined with `\n`.
    pub(crate) data: String,
}

/// One item read from the stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SseItem {
    /// A complete frame.
    Frame(SseFrame),
    /// A comment line (without its leading `:`): the host's keep-alive. It
    /// proves the connection is alive and carries nothing else.
    Comment(String),
}

/// The frame being built from field lines.
#[derive(Default)]
struct Pending {
    id: Option<String>,
    event: Option<String>,
    data: Option<String>,
}

/// A blocking event-stream reader over any [`BufRead`].
pub(crate) struct SseReader<R> {
    inner: R,
    pending: Pending,
    /// The previous line ended in `\r`: a `\n` that starts the next read is
    /// the second half of a `\r\n`, not an empty line.
    after_cr: bool,
}

impl<R: BufRead> SseReader<R> {
    /// A reader over `inner`.
    pub(crate) fn new(inner: R) -> Self {
        Self {
            inner,
            pending: Pending::default(),
            after_cr: false,
        }
    }

    /// The next frame or comment; `Ok(None)` when the stream has ended.
    pub(crate) fn next_item(&mut self) -> io::Result<Option<SseItem>> {
        loop {
            let Some(line) = self.next_line()? else {
                return Ok(None);
            };
            if line.is_empty() {
                let pending = std::mem::take(&mut self.pending);
                if let Some(data) = pending.data {
                    return Ok(Some(SseItem::Frame(SseFrame {
                        id: pending.id,
                        event: pending.event,
                        data,
                    })));
                }
                continue;
            }
            if let Some(comment) = line.strip_prefix(':') {
                return Ok(Some(SseItem::Comment(comment.to_string())));
            }
            let (field, value) = match line.split_once(':') {
                Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
                None => (line.as_str(), ""),
            };
            match field {
                "data" => match &mut self.pending.data {
                    Some(data) => {
                        data.push('\n');
                        data.push_str(value);
                    }
                    None => self.pending.data = Some(value.to_string()),
                },
                "id" if !value.contains('\0') => self.pending.id = Some(value.to_string()),
                "event" => self.pending.event = Some(value.to_string()),
                _ => {}
            }
        }
    }

    /// The next line without its ending; `Ok(None)` at the end of the
    /// stream (a last line with no ending is returned first).
    fn next_line(&mut self) -> io::Result<Option<String>> {
        let mut line = Vec::new();
        loop {
            let buf = match self.inner.fill_buf() {
                Ok(buf) => buf,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err),
            };
            if buf.is_empty() {
                if line.is_empty() {
                    return Ok(None);
                }
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if self.after_cr {
                self.after_cr = false;
                if buf[0] == b'\n' {
                    self.inner.consume(1);
                    continue;
                }
            }
            match buf.iter().position(|b| *b == b'\n' || *b == b'\r') {
                Some(at) => {
                    line.extend_from_slice(&buf[..at]);
                    self.after_cr = buf[at] == b'\r';
                    self.inner.consume(at + 1);
                    return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
                }
                None => {
                    let len = buf.len();
                    line.extend_from_slice(buf);
                    self.inner.consume(len);
                }
            }
        }
    }
}

/// What [`TimedReader::next`] read.
#[derive(Debug)]
pub(crate) enum Timed {
    /// A frame or a comment.
    Item(SseItem),
    /// The stream ended (the host closed it).
    End,
    /// Nothing arrived within the silence limit: the connection is treated
    /// as lost (the reading thread is left to end on its own).
    Silent(Duration),
    /// The read failed.
    Broken(io::Error),
}

/// An [`SseReader`] read on its own thread, with a limit on silence.
pub(crate) struct TimedReader {
    items: mpsc::Receiver<io::Result<Option<SseItem>>>,
    limit: Duration,
    finished: bool,
}

impl TimedReader {
    /// Start reading `inner` on a thread of its own. A blocking read cannot
    /// be cancelled, so the thread is never joined: it ends when the stream
    /// does, or at its next item once this reader is dropped.
    pub(crate) fn spawn<R: BufRead + Send + 'static>(inner: R, limit: Duration) -> Self {
        let (tx, items) = mpsc::sync_channel(256);
        let failed = tx.clone();
        let spawned = std::thread::Builder::new()
            .name("hekma-sse".into())
            .spawn(move || {
                let mut reader = SseReader::new(inner);
                loop {
                    let item = reader.next_item();
                    let last = !matches!(item, Ok(Some(_)));
                    if tx.send(item).is_err() || last {
                        break;
                    }
                }
            });
        if let Err(err) = spawned {
            // No thread to read with: the first item says why.
            let _ = failed.send(Err(err));
        }
        Self {
            items,
            limit,
            finished: false,
        }
    }

    /// The next item, or why there is none.
    pub(crate) fn next(&mut self) -> Timed {
        if self.finished {
            return Timed::End;
        }
        match self.items.recv_timeout(self.limit) {
            Ok(Ok(Some(item))) => Timed::Item(item),
            Ok(Ok(None)) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.finished = true;
                Timed::End
            }
            Ok(Err(err)) => {
                self.finished = true;
                Timed::Broken(err)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.finished = true;
                Timed::Silent(self.limit)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(raw: &[u8]) -> Vec<SseItem> {
        let mut reader = SseReader::new(raw);
        let mut out = Vec::new();
        while let Some(item) = reader.next_item().unwrap() {
            out.push(item);
        }
        out
    }

    fn frame(id: Option<&str>, data: &str) -> SseItem {
        SseItem::Frame(SseFrame {
            id: id.map(str::to_string),
            event: None,
            data: data.to_string(),
        })
    }

    #[test]
    fn an_event_frame_carries_its_id_and_data() {
        let raw = b"id: 8\ndata: {\"kind\":\"usage_update\"}\n\n";
        assert_eq!(
            items(raw),
            vec![frame(Some("8"), "{\"kind\":\"usage_update\"}")]
        );
    }

    #[test]
    fn multi_line_data_is_joined_with_newlines() {
        let raw = b"data: one\ndata:two\ndata:  three\n\n";
        assert_eq!(items(raw), vec![frame(None, "one\ntwo\n three")]);
    }

    #[test]
    fn comments_are_items_of_their_own_and_do_not_end_a_frame() {
        let raw = b":keep-alive\nid: 3\n: hi\ndata: x\n\n";
        assert_eq!(
            items(raw),
            vec![
                SseItem::Comment("keep-alive".into()),
                SseItem::Comment(" hi".into()),
                frame(Some("3"), "x"),
            ]
        );
    }

    #[test]
    fn a_marker_without_an_id_does_not_inherit_the_previous_one() {
        // The host's lagged and filter-error frames carry no id: they are a
        // gap and a dropped event, never a resume point.
        let raw =
            b"id: 4\ndata: {\"kind\":\"run\"}\n\ndata: {\"kind\":\"lagged\",\"skipped\":3}\n\n\
data: {\"kind\":\"filter-error\",\"detail\":\"d\"}\n\n";
        assert_eq!(
            items(raw),
            vec![
                frame(Some("4"), "{\"kind\":\"run\"}"),
                frame(None, "{\"kind\":\"lagged\",\"skipped\":3}"),
                frame(None, "{\"kind\":\"filter-error\",\"detail\":\"d\"}"),
            ]
        );
    }

    #[test]
    fn every_line_ending_is_accepted() {
        let raw = b"id: 1\r\ndata: a\r\n\r\nid: 2\rdata: b\r\rdata: c\n\n";
        assert_eq!(
            items(raw),
            vec![
                frame(Some("1"), "a"),
                frame(Some("2"), "b"),
                frame(None, "c")
            ]
        );
    }

    #[test]
    fn a_crlf_split_across_reads_is_one_line_ending() {
        // A one-byte buffer splits every `\r\n`.
        let raw: &[u8] = b"data: a\r\n\r\ndata: b\r\n\r\n";
        let reader = io::BufReader::with_capacity(1, raw);
        let mut sse = SseReader::new(reader);
        assert_eq!(sse.next_item().unwrap(), Some(frame(None, "a")));
        assert_eq!(sse.next_item().unwrap(), Some(frame(None, "b")));
        assert_eq!(sse.next_item().unwrap(), None);
    }

    #[test]
    fn event_types_and_ignored_fields() {
        let raw = b"event: note\nretry: 10\nmystery: x\ndata\n\nid: a\0b\ndata: y\n\n";
        assert_eq!(
            items(raw),
            vec![
                SseItem::Frame(SseFrame {
                    id: None,
                    event: Some("note".into()),
                    data: String::new(),
                }),
                // An id holding a NUL is ignored.
                frame(None, "y"),
            ]
        );
    }

    #[test]
    fn a_frame_without_data_dispatches_nothing_and_an_unfinished_one_is_dropped() {
        let raw = b"id: 9\n\ndata: done\n\ndata: never finished";
        assert_eq!(items(raw), vec![frame(None, "done")]);
        assert!(items(b"").is_empty());
    }

    #[test]
    fn an_interrupted_read_is_retried_and_another_error_surfaces() {
        struct Flaky(u8);
        impl io::Read for Flaky {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 => {
                        let chunk = b"data: z\n\n";
                        buf[..chunk.len()].copy_from_slice(chunk);
                        Ok(chunk.len())
                    }
                    _ => Err(io::ErrorKind::ConnectionReset.into()),
                }
            }
        }
        let mut sse = SseReader::new(io::BufReader::new(Flaky(0)));
        assert_eq!(sse.next_item().unwrap(), Some(frame(None, "z")));
        assert_eq!(
            sse.next_item().unwrap_err().kind(),
            io::ErrorKind::ConnectionReset
        );
    }

    #[test]
    fn the_silence_limit_is_three_keep_alives() {
        assert_eq!(SILENCE_LIMIT, hekma_host::SSE_KEEP_ALIVE * 3);
    }

    #[test]
    fn a_timed_reader_hands_on_items_then_the_end() {
        let raw: &'static [u8] = b":ka\ndata: x\n\n";
        let mut timed = TimedReader::spawn(raw, Duration::from_secs(5));
        assert!(matches!(timed.next(), Timed::Item(SseItem::Comment(_))));
        assert!(matches!(timed.next(), Timed::Item(SseItem::Frame(_))));
        assert!(matches!(timed.next(), Timed::End));
        // Once finished it stays finished.
        assert!(matches!(timed.next(), Timed::End));
    }

    /// A body that never sends a byte (a half-open connection).
    struct Stalled(std::sync::mpsc::Receiver<()>);
    impl io::Read for Stalled {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            let _ = self.0.recv();
            Ok(0)
        }
    }

    #[test]
    fn a_silent_stream_reads_as_lost_after_the_limit() {
        let (release, wait) = std::sync::mpsc::channel();
        let mut timed =
            TimedReader::spawn(io::BufReader::new(Stalled(wait)), Duration::from_millis(50));
        match timed.next() {
            Timed::Silent(limit) => assert_eq!(limit, Duration::from_millis(50)),
            other => panic!("{other:?}"),
        }
        assert!(matches!(timed.next(), Timed::End));
        drop(release);
    }

    #[test]
    fn a_broken_read_is_handed_on() {
        struct Reset;
        impl io::Read for Reset {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::ConnectionReset.into())
            }
        }
        let mut timed = TimedReader::spawn(io::BufReader::new(Reset), Duration::from_secs(5));
        match timed.next() {
            Timed::Broken(err) => assert_eq!(err.kind(), io::ErrorKind::ConnectionReset),
            other => panic!("{other:?}"),
        }
        assert!(matches!(timed.next(), Timed::End));
    }
}
