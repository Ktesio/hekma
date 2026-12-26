//! Incremental streaming SSE relay body, sliding-window custody redaction,
//! and multi-provider SSE usage tap (Phase 2A: PR 2.1 + PR 2.2).
//!
//! * [`SlidingRedactor`] holds back only the longest trailing suffix of
//!   unredacted bytes that is a proper prefix of any secret needle (at most
//!   `max_needle_len - 1` bytes). That preserves `<1ms` chunk-1 TTFT even for
//!   long custodied keys, keeps the zero-copy fast path active across chunks
//!   2..N whenever no prefix matches, and guarantees a secret split across
//!   arbitrary TCP frames (raw, JSON-escaped, slash/HTML JSON-escaped, or
//!   upper/lowercase percent-encoded) cannot leak. Already-emitted mask bytes
//!   never enter the holdback buffer.
//! * [`StreamingRelayBody`] implements [`hyper::body::Body`] directly over the
//!   upstream [`Incoming`] stream with a per-frame idle timeout — zero extra
//!   tasks, zero `Handle::current()`, natural backpressure, `<1ms` chunk-1
//!   TTFT, concurrency `slot` held until `Drop` (after the final tail frame is
//!   written), and guaranteed usage/outcome finalization on clean EOF, error,
//!   timeout, or early client disconnect.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use hyper::body::{Body, Frame, Incoming};
use tokio::sync::OwnedSemaphorePermit;

use crate::metering::parse::SseUsageTap;
use crate::metering::proxy::wire::REDACTION_MASK;

/// Build the set of byte needles to redact for a custodied `secret`:
/// 1. raw bytes (`secret`),
/// 2. JSON-string-escaped bytes (standard `serde_json` escaping),
/// 3. JSON-escaped with `/` -> `\/` (PHP/Ruby/Java encoders),
/// 4. JSON-escaped with `<`, `>`, `&` -> `\u003c`, `\u003e`, `\u0026` (Go `encoding/json`),
/// 5. uppercase percent-encoded bytes (RFC 3986 unreserved kept),
/// 6. lowercase percent-encoded bytes (RFC 3986 unreserved kept).
///
/// Deduplicated and sorted longest-first so tie-breaking at the same start
/// offset matches the longest encoded variant.
pub(crate) fn redaction_needles(secret: &[u8]) -> Vec<Vec<u8>> {
    if secret.is_empty() {
        return Vec::new();
    }
    let mut needles = vec![secret.to_vec()];
    let mut push_unique = |cand: Vec<u8>| {
        if !cand.is_empty() && !needles.iter().any(|n| n.as_slice() == cand.as_slice()) {
            needles.push(cand);
        }
    };
    if let Ok(as_str) = std::str::from_utf8(secret) {
        if let Ok(json_quoted) = serde_json::to_string(as_str) {
            let escaped = json_quoted
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(&json_quoted);
            push_unique(escaped.as_bytes().to_vec());
            if escaped.contains('/') {
                push_unique(escaped.replace('/', r"\/").into_bytes());
            }
            if escaped.contains(['<', '>', '&']) {
                let html = escaped
                    .replace('<', r"\u003c")
                    .replace('>', r"\u003e")
                    .replace('&', r"\u0026");
                if html.contains('/') {
                    push_unique(html.replace('/', r"\/").into_bytes());
                }
                push_unique(html.into_bytes());
            }
        }
    }
    push_unique(percent_encode_secret(secret, true));
    push_unique(percent_encode_secret(secret, false));
    needles.sort_by_key(|a| std::cmp::Reverse(a.len()));
    needles
}

fn percent_encode_secret(raw: &[u8], uppercase: bool) -> Vec<u8> {
    let hex: &[u8; 16] = if uppercase {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut out = Vec::with_capacity(raw.len());
    for &b in raw {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b);
        } else {
            out.push(b'%');
            out.push(hex[(b >> 4) as usize]);
            out.push(hex[(b & 0x0f) as usize]);
        }
    }
    out
}

/// Find the earliest match of any needle in `haystack` (breaking ties by
/// longest needle). Returns `(start_index, match_len)`.
fn find_earliest_needle(haystack: &[u8], needles: &[Vec<u8>]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for needle in needles {
        let limit = match best {
            Some((best_pos, _)) => (best_pos + needle.len()).min(haystack.len()),
            None => haystack.len(),
        };
        if let Some(pos) = find_bytes(&haystack[..limit], needle) {
            match best {
                None => best = Some((pos, needle.len())),
                Some((best_pos, best_len))
                    if pos < best_pos || (pos == best_pos && needle.len() > best_len) =>
                {
                    best = Some((pos, needle.len()));
                }
                _ => {}
            }
        }
    }
    best
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    let first = needle[0];
    let last = haystack.len() - needle.len();
    let mut i = 0;
    while i <= last {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Longest suffix of `bytes` that is a proper prefix of any needle in
/// `needles` (strictly shorter than that needle, at most `max_needle_len - 1`).
fn longest_needle_prefix_suffix(bytes: &[u8], needles: &[Vec<u8>]) -> usize {
    let mut best = 0usize;
    for needle in needles {
        let max_k = needle.len().saturating_sub(1).min(bytes.len());
        if max_k <= best {
            continue;
        }
        let first = needle[0];
        let start_floor = bytes.len() - max_k;
        for pos in start_floor..bytes.len() {
            let k = bytes.len() - pos;
            if k <= best {
                break;
            }
            if bytes[pos] == first && bytes[pos..] == needle[..k] {
                best = k;
                break;
            }
        }
    }
    best
}

/// Single-pass replacement of every needle in `haystack` with `mask`.
///
/// Returns `None` with ZERO allocation when no needle matches. Because every
/// match advances past its original bytes without re-scanning `mask`, even a
/// needle that is a substring of `mask` is replaced exactly once.
pub(crate) fn redact_all_opt(haystack: &[u8], needles: &[Vec<u8>], mask: &[u8]) -> Option<Vec<u8>> {
    if needles.is_empty() || haystack.is_empty() {
        return None;
    }
    let (first_pos, first_len) = find_earliest_needle(haystack, needles)?;
    let mut out = Vec::with_capacity(haystack.len());
    out.extend_from_slice(&haystack[..first_pos]);
    out.extend_from_slice(mask);
    let mut cursor = first_pos + first_len;
    while cursor < haystack.len() {
        if let Some((rel, len)) = find_earliest_needle(&haystack[cursor..], needles) {
            out.extend_from_slice(&haystack[cursor..cursor + rel]);
            out.extend_from_slice(mask);
            cursor += rel + len;
        } else {
            out.extend_from_slice(&haystack[cursor..]);
            break;
        }
    }
    Some(out)
}

/// Prefix-aware sliding-window byte redactor for streaming custodied responses.
///
/// Holds back only the longest trailing suffix of UNREDACTED bytes that is a
/// proper prefix of any needle (so ordinary SSE chunks emit immediately with
/// zero holdback and zero copy, preserving `<1ms` TTFT even for long keys),
/// while guaranteeing any secret split across arbitrary TCP frames is redacted
/// before reaching the agent.
pub(crate) struct SlidingRedactor {
    needles: Vec<Vec<u8>>,
    tail: Vec<u8>,
}

impl SlidingRedactor {
    /// A pass-through redactor (zero allocations, zero holdback).
    pub(crate) fn none() -> Self {
        Self {
            needles: Vec::new(),
            tail: Vec::new(),
        }
    }

    /// Build a sliding redactor for `secret` (including JSON-escaped and
    /// upper/lowercase percent-encoded variants).
    pub(crate) fn for_secret(secret: &[u8]) -> Self {
        let needles = redaction_needles(secret);
        Self {
            needles,
            tail: Vec::new(),
        }
    }

    /// Feed one upstream chunk and return the safe-to-emit redacted prefix.
    pub(crate) fn push(&mut self, chunk: Bytes) -> Bytes {
        if self.needles.is_empty() {
            return chunk;
        }
        if chunk.is_empty() {
            return Bytes::new();
        }

        // Zero-copy fast path when there is no held tail and no needle matches.
        if self.tail.is_empty() && find_earliest_needle(&chunk, &self.needles).is_none() {
            let holdback = longest_needle_prefix_suffix(&chunk, &self.needles);
            if holdback == 0 {
                return chunk;
            }
            if holdback == chunk.len() {
                self.tail.extend_from_slice(&chunk);
                return Bytes::new();
            }
            let split = chunk.len() - holdback;
            self.tail.extend_from_slice(&chunk[split..]);
            return chunk.slice(..split);
        }

        let mut combined = Vec::with_capacity(self.tail.len() + chunk.len());
        combined.extend_from_slice(&self.tail);
        combined.extend_from_slice(&chunk);
        self.tail.clear();

        let mask = REDACTION_MASK.as_bytes();
        let mut out = Vec::with_capacity(combined.len());
        let mut cursor = 0usize;
        while cursor < combined.len() {
            if let Some((rel, len)) = find_earliest_needle(&combined[cursor..], &self.needles) {
                out.extend_from_slice(&combined[cursor..cursor + rel]);
                out.extend_from_slice(mask);
                cursor += rel + len;
            } else {
                break;
            }
        }
        let remainder = &combined[cursor..];
        let holdback = longest_needle_prefix_suffix(remainder, &self.needles);
        let safe_len = remainder.len() - holdback;
        if safe_len > 0 {
            out.extend_from_slice(&remainder[..safe_len]);
        }
        if holdback > 0 {
            self.tail.extend_from_slice(&remainder[safe_len..]);
        }
        Bytes::from(out)
    }

    /// Flush the remaining buffered unredacted tail bytes at EOF, applying one
    /// final redaction pass.
    pub(crate) fn finish(&mut self) -> Bytes {
        if self.tail.is_empty() {
            return Bytes::new();
        }
        let remaining = std::mem::take(&mut self.tail);
        match redact_all_opt(&remaining, &self.needles, REDACTION_MASK.as_bytes()) {
            Some(redacted) => Bytes::from(redacted),
            None => Bytes::from(remaining),
        }
    }
}

/// Outcome delivered to the proxy call-record closer when a streaming response
/// terminates (clean EOF, upstream error/timeout, or early client disconnect).
pub(crate) struct StreamOutcome {
    /// `true` when the upstream stream reached clean EOF.
    pub completed: bool,
    /// `true` when the stream terminated due to an upstream error or idle
    /// frame timeout (as opposed to early client disconnect on `Drop`).
    pub upstream_error: bool,
    /// Usage observed before stream termination (present even on late client
    /// disconnects once the terminal usage frame arrived).
    pub usage: Option<(u64, u64, u64)>,
    /// Extended pricing tiers observed in SSE frames (Anthropic cache write,
    /// OpenAI/Gemini reasoning tokens — AI-55 H3).
    pub cache_write: Option<u64>,
    pub reasoning: Option<u64>,
    /// Model name observed in the response stream, if any.
    pub model: Option<String>,
}

/// Callback invoked at most once when [`StreamingRelayBody`] finishes or drops.
pub(crate) type StreamFinishCallback = Box<dyn FnOnce(StreamOutcome) + Send + 'static>;

/// Streaming SSE response body that forwards upstream chunks incrementally
/// while tapping usage/model metadata and applying sliding-window custody
/// redaction.
///
/// Owns `_slot` (the proxy's in-flight concurrency permit) until `Drop` so
/// graceful host shutdown waits until hyper finishes flushing the final tail
/// chunk and chunked terminator before aborting connections.
pub(crate) struct StreamingRelayBody {
    upstream: Incoming,
    tap: SseUsageTap,
    redactor: SlidingRedactor,
    idle_timeout: Duration,
    idle_sleep: Pin<Box<tokio::time::Sleep>>,
    on_finish: Option<StreamFinishCallback>,
    _slot: OwnedSemaphorePermit,
    eof: bool,
}

impl StreamingRelayBody {
    pub(crate) fn new(
        upstream: Incoming,
        redactor: SlidingRedactor,
        idle_timeout: Duration,
        slot: OwnedSemaphorePermit,
        on_finish: StreamFinishCallback,
    ) -> Self {
        Self {
            upstream,
            tap: SseUsageTap::new(),
            redactor,
            idle_timeout,
            idle_sleep: Box::pin(tokio::time::sleep(idle_timeout)),
            on_finish: Some(on_finish),
            _slot: slot,
            eof: false,
        }
    }

    fn finalize(&mut self, completed: bool, upstream_error: bool) {
        if let Some(cb) = self.on_finish.take() {
            self.tap.finish();
            let (cache_write, reasoning) = self.tap.extended_tiers();
            cb(StreamOutcome {
                completed,
                upstream_error,
                usage: self.tap.usage(),
                cache_write,
                reasoning,
                model: self.tap.model().map(str::to_string),
            });
        }
    }
}

impl Drop for StreamingRelayBody {
    fn drop(&mut self) {
        // Early client disconnect (or shutdown) before EOF: still commit
        // whatever usage was already observed before the drop.
        self.finalize(false, false);
    }
}

impl Body for StreamingRelayBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        if this.eof {
            return Poll::Ready(None);
        }
        loop {
            match Pin::new(&mut this.upstream).poll_frame(cx) {
                Poll::Ready(Some(Ok(frame))) => {
                    if let Ok(data) = frame.into_data() {
                        if data.is_empty() {
                            continue;
                        }
                        // Reset idle deadline only when real payload bytes arrive
                        // (empty H2 DATA frames or trailers cannot extend it).
                        this.idle_sleep
                            .as_mut()
                            .reset(tokio::time::Instant::now() + this.idle_timeout);
                        this.tap.feed(&data);
                        let safe = this.redactor.push(data);
                        if safe.is_empty() {
                            // Trailing prefix of a secret is held in the sliding
                            // window; keep polling upstream for the next chunk.
                            continue;
                        }
                        return Poll::Ready(Some(Ok(Frame::data(safe))));
                    }
                    // Trailers or non-data frame: keep polling until EOF.
                    continue;
                }
                Poll::Ready(Some(Err(err))) => {
                    this.eof = true;
                    this.finalize(false, true);
                    return Poll::Ready(Some(Err(std::io::Error::other(err))));
                }
                Poll::Ready(None) => {
                    this.eof = true;
                    let tail = this.redactor.finish();
                    this.finalize(true, false);
                    if !tail.is_empty() {
                        return Poll::Ready(Some(Ok(Frame::data(tail))));
                    }
                    return Poll::Ready(None);
                }
                Poll::Pending => {
                    if this.idle_sleep.as_mut().poll(cx).is_ready() {
                        this.eof = true;
                        this.finalize(false, true);
                        return Poll::Ready(Some(Err(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            "upstream streaming response timed out while idle",
                        ))));
                    }
                    return Poll::Pending;
                }
            }
        }
    }
}

/// Response body enum served by the Metering Proxy: buffered `Full<Bytes>` for
/// JSON/refusal responses, or incremental `StreamingRelayBody` for SSE.
pub(crate) enum ProxyBody {
    Full(http_body_util::Full<Bytes>),
    Stream(Box<StreamingRelayBody>),
}

impl Body for ProxyBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.get_mut() {
            ProxyBody::Full(full) => match Pin::new(full).poll_frame(cx) {
                Poll::Ready(Some(Ok(frame))) => Poll::Ready(Some(Ok(frame))),
                Poll::Ready(Some(Err(never))) => match never {},
                Poll::Ready(None) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            },
            ProxyBody::Stream(stream) => Pin::new(&mut **stream).poll_frame(cx),
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            ProxyBody::Full(full) => full.is_end_stream(),
            ProxyBody::Stream(stream) => stream.eof,
        }
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        match self {
            ProxyBody::Full(full) => full.size_hint(),
            ProxyBody::Stream(_) => hyper::body::SizeHint::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_redactor_catches_secrets_split_across_1_byte_chunks() {
        let secret = b"sk-super-secret-999";
        let payload =
            b"data: {\"err\":\"bad key sk-super-secret-999 and sk-super-secret-999\"}\n\n";
        let mut redactor = SlidingRedactor::for_secret(secret);
        let mut out = Vec::new();
        for b in payload {
            out.extend_from_slice(&redactor.push(Bytes::copy_from_slice(&[*b])));
        }
        out.extend_from_slice(&redactor.finish());
        let text = String::from_utf8(out).unwrap();
        assert!(!text.contains("sk-super-secret-999"), "{text}");
        assert_eq!(text.matches(REDACTION_MASK).count(), 2, "{text}");
    }

    #[test]
    fn sliding_redactor_redacts_json_html_slash_and_upper_lower_percent_variants() {
        let secret = b"sk+a\"b/c<d>&e";
        let needles = redaction_needles(secret);
        assert!(
            needles.len() >= 5,
            "expected all encoded variants: {needles:?}"
        );

        let payload = concat!(
            r#"raw=sk+a"b/c<d>&e "#,
            r#"json=sk+a\"b/c<d>&e "#,
            r#"slash=sk+a\"b\/c<d>&e "#,
            r#"go=sk+a\"b/c\u003cd\u003e\u0026e "#,
            r#"upper=sk%2Ba%22b%2Fc%3Cd%3E%26e "#,
            r#"lower=sk%2ba%22b%2fc%3cd%3e%26e"#,
        );
        let mut redactor = SlidingRedactor::for_secret(secret);
        let mut out = Vec::new();
        for chunk in payload.as_bytes().chunks(3) {
            out.extend_from_slice(&redactor.push(Bytes::copy_from_slice(chunk)));
        }
        out.extend_from_slice(&redactor.finish());
        let text = String::from_utf8(out).unwrap();
        assert_eq!(
            text,
            format!(
                "raw={REDACTION_MASK} json={REDACTION_MASK} slash={REDACTION_MASK} \
                 go={REDACTION_MASK} upper={REDACTION_MASK} lower={REDACTION_MASK}"
            )
        );
    }

    #[test]
    fn sliding_redactor_emits_ordinary_chunks_immediately_with_zero_holdback() {
        // Even with a 164-byte sk-proj secret, an ordinary 20-byte SSE chunk
        // that does not end with a prefix of the secret emits immediately.
        let long_secret = format!("sk-proj-{}", "A".repeat(156));
        let mut redactor = SlidingRedactor::for_secret(long_secret.as_bytes());
        let chunk1 = Bytes::from_static(b"data: {\"t\":\"hi\"}\n\n");
        let chunk2 = Bytes::from_static(b"data: {\"t\":\"!\"}\n\n");
        assert_eq!(redactor.push(chunk1.clone()), chunk1);
        assert_eq!(redactor.push(chunk2.clone()), chunk2);
        assert!(redactor.finish().is_empty());
    }

    #[test]
    fn sliding_redactor_does_not_re_redact_mask_substring_secrets_or_one_byte_secrets() {
        // Secret that is a literal substring of REDACTION_MASK ("hekma_redacted_key").
        let mut redactor = SlidingRedactor::for_secret(b"key");
        let mut out = Vec::new();
        for chunk in b"prefix key middle key suffix".chunks(2) {
            out.extend_from_slice(&redactor.push(Bytes::copy_from_slice(chunk)));
        }
        out.extend_from_slice(&redactor.finish());
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("prefix {REDACTION_MASK} middle {REDACTION_MASK} suffix")
        );

        // One-byte secret (holdback == 0): emits immediately without stalling in tail.
        let mut one_byte = SlidingRedactor::for_secret(b"X");
        let emitted = one_byte.push(Bytes::from_static(b"aXb"));
        assert_eq!(
            String::from_utf8(emitted.to_vec()).unwrap(),
            format!("a{REDACTION_MASK}b")
        );
        assert!(one_byte.finish().is_empty());
    }

    #[test]
    fn sliding_redactor_none_is_zero_copy_passthrough() {
        let mut redactor = SlidingRedactor::none();
        let chunk = Bytes::from_static(b"hello streaming world");
        assert_eq!(redactor.push(chunk.clone()), chunk);
        assert!(redactor.finish().is_empty());
    }

    #[test]
    fn redaction_helpers_cover_empty_tie_breaks_and_tail_flush_paths() {
        assert!(redaction_needles(b"").is_empty());
        assert_eq!(find_bytes(b"abc", b""), None);
        assert_eq!(find_bytes(b"ab", b"abc"), None);

        // Tie-break: when a shorter needle and longer needle start at the same
        // offset (even if the shorter needle appears first), the longer match wins.
        let needles = vec![b"sk".to_vec(), b"sk-long".to_vec()];
        assert_eq!(
            find_earliest_needle(b"prefix sk-long suffix", &needles),
            Some((7, 7))
        );
        // Earlier offset still wins over a later longer needle.
        assert_eq!(
            find_earliest_needle(b"sk and sk-long", &needles),
            Some((0, 2))
        );

        // Empty chunk push on active redactor returns empty without corrupting state.
        let mut redactor = SlidingRedactor::for_secret(b"sk-secret");
        assert!(redactor.push(Bytes::new()).is_empty());
        // Holdback of a partial prefix that never completes: finish() flushes it intact.
        assert!(redactor.push(Bytes::from_static(b"sk-sec")).is_empty());
        assert_eq!(redactor.finish(), Bytes::from_static(b"sk-sec"));

        // ProxyBody::Full implements Body::poll_frame, is_end_stream, and size_hint.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            use http_body_util::BodyExt;
            let body = ProxyBody::Full(http_body_util::Full::new(Bytes::from_static(b"hello")));
            assert!(!body.is_end_stream());
            assert_eq!(body.size_hint().exact(), Some(5));
            let collected = body.collect().await.unwrap().to_bytes();
            assert_eq!(collected, Bytes::from_static(b"hello"));
        });
    }
}
