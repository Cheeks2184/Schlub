//! Reads one `Fetch.requestPaused` event without holding the page's data.
//!
//! Every request waits in the browser until the policy has answered this event
//! (`browser::session::policy_decision`). Chromium writes the whole request into
//! it: the headers, and the body twice, as escaped text (`postData`) and again
//! as base64 (`postDataEntries`). The event is therefore 2.3 to 7.3 times the
//! size of the body, so a page that posted a few megabytes passed
//! [`MAX_CDP_MESSAGE`](crate::limits::MAX_CDP_MESSAGE) and lost the session.
//! The protocol has no option to leave the body out, and dropping the event is
//! no answer either: the request would hang and nobody would decide on it.
//!
//! The policy needs six short fields, and two of them (`frameId`,
//! `resourceType`) come *after* the body. So this scanner reads the frame as it
//! arrives, in pieces of any size, copies those six and skips everything else.
//! It is used for every paused request, small ones too, so there is one path
//! and a body never enters Schlub's memory, its event queue or a message. The
//! browser keeps the request, and `Fetch.continueRequest` sends it whole.
//!
//! What it must never do is take a value from the wrong place, because a page
//! chooses the header names, header values and body. Only keys directly in the
//! event, in its `params` and in `params.request` are looked at. Any other
//! object or array is skipped as a unit, whatever it contains. A field seen
//! twice, a frame that ends early or trails off, and fields that together pass
//! the limit are errors, which close the connection.

use serde_json::{Map, Value};

use super::{CloseReason, Event, find_byte, repair_lone_surrogates};

/// How Chromium starts this event. As with a reply's ID, only these exact
/// bytes count; anything else takes the ordinary path with its size limit.
pub(super) const PREFIX: &[u8] = b"{\"method\":\"Fetch.requestPaused\",";

/// The objects whose keys are looked at.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Event,
    Params,
    Request,
}

/// Where a kept field is, and its name.
const FIELDS: [(Scope, &str); 6] = [
    (Scope::Event, "sessionId"),
    (Scope::Params, "requestId"),
    (Scope::Params, "frameId"),
    (Scope::Params, "resourceType"),
    (Scope::Request, "url"),
    (Scope::Request, "method"),
];

/// The string being read, if any.
#[derive(Clone, Copy, PartialEq)]
enum Text {
    None,
    Skip,
    Key,
    Field(usize),
}

pub(super) struct PausedRequest {
    /// Objects entered, outermost first. At most three.
    open: Vec<Scope>,
    /// Depth inside a value that is being skipped.
    skipping: usize,
    /// The event's closing brace has been read.
    done: bool,
    text: Text,
    /// The next byte of the string is escaped.
    escaped: bool,
    /// The next string is a key, not a value.
    expect_key: bool,
    key: Vec<u8>,
    /// Kept values as written, without their quotes.
    fields: [Option<Vec<u8>>; FIELDS.len()],
    kept: usize,
    limit: usize,
}

impl PausedRequest {
    /// `limit` bounds the kept fields together. In practice they are short:
    /// Chromium refuses a URL of more than 2 MB.
    pub(super) fn new(limit: usize) -> Self {
        PausedRequest {
            open: Vec::with_capacity(3),
            skipping: 0,
            done: false,
            text: Text::None,
            escaped: false,
            expect_key: false,
            key: Vec::new(),
            fields: Default::default(),
            kept: 0,
            limit,
        }
    }

    /// Read the next piece of the frame, without its closing NUL.
    pub(super) fn feed(&mut self, mut bytes: &[u8]) -> Result<(), CloseReason> {
        while let Some(&b) = bytes.first() {
            if self.text == Text::None {
                self.structure(b)?;
                bytes = &bytes[1..];
                continue;
            }
            // Inside a string: go straight to its closing quote. This is
            // where a large body is passed over. A quote is part of the text
            // when an odd number of backslashes stands before it, counting one
            // that ended the previous piece.
            let quote = find_byte(b'"', bytes);
            let part = &bytes[..quote.unwrap_or(bytes.len())];
            let slashes = part.iter().rev().take_while(|&&b| b == b'\\').count();
            let carried = slashes == part.len() && self.escaped;
            self.escaped = (slashes + usize::from(carried)) % 2 == 1;
            self.keep(part)?;
            bytes = &bytes[part.len()..];
            if quote.is_some() {
                if self.escaped {
                    self.keep(b"\"")?;
                    self.escaped = false;
                } else {
                    self.text = Text::None;
                }
                bytes = &bytes[1..];
            }
        }
        Ok(())
    }

    /// Part of a string: copied for a kept field, passed over otherwise.
    fn keep(&mut self, part: &[u8]) -> Result<(), CloseReason> {
        match self.text {
            // One byte more than the longest name kept is enough to tell that
            // a longer key is none of them.
            Text::Key => {
                let room = 16usize.saturating_sub(self.key.len());
                self.key.extend_from_slice(&part[..part.len().min(room)]);
            }
            Text::Field(i) => {
                self.kept += part.len();
                if self.kept > self.limit {
                    return Err(CloseReason::MessageTooLarge);
                }
                self.fields[i].get_or_insert_default().extend_from_slice(part);
            }
            Text::None | Text::Skip => {}
        }
        Ok(())
    }

    /// One byte outside a string.
    fn structure(&mut self, b: u8) -> Result<(), CloseReason> {
        if b.is_ascii_whitespace() {
            return Ok(());
        }
        if self.done {
            return Err(CloseReason::Malformed);
        }
        if self.skipping > 0 {
            match b {
                b'"' => self.text = Text::Skip,
                b'{' | b'[' => self.skipping += 1,
                b'}' | b']' => self.skipping -= 1,
                _ => {}
            }
            return Ok(());
        }
        let Some(&scope) = self.open.last() else {
            if b != b'{' {
                return Err(CloseReason::Malformed);
            }
            self.enter(Scope::Event);
            return Ok(());
        };
        match b {
            b'"' if self.expect_key => {
                self.key.clear();
                self.text = Text::Key;
            }
            b'"' => {
                let field = FIELDS.iter().position(|(s, name)| *s == scope && name.as_bytes() == self.key);
                self.text = match field {
                    // Chromium writes each once. A second one means this is
                    // not the frame we take it for.
                    Some(i) if self.fields[i].is_some() => return Err(CloseReason::Malformed),
                    Some(i) => {
                        self.fields[i] = Some(Vec::new());
                        Text::Field(i)
                    }
                    None => Text::Skip,
                };
            }
            b'{' => match (scope, self.key.as_slice()) {
                (Scope::Event, b"params") => self.enter(Scope::Params),
                (Scope::Params, b"request") => self.enter(Scope::Request),
                _ => self.skipping = 1,
            },
            b'[' => self.skipping = 1,
            b'}' => {
                self.open.pop();
                self.expect_key = false;
                self.done = self.open.is_empty();
            }
            b']' => return Err(CloseReason::Malformed),
            b',' => self.expect_key = true,
            b':' => self.expect_key = false,
            // Numbers, `true`, `false`, `null`: none of the kept fields.
            _ => {}
        }
        Ok(())
    }

    fn enter(&mut self, scope: Scope) {
        self.open.push(scope);
        self.expect_key = true;
    }

    /// The frame has ended: the event with the kept fields, where the policy
    /// expects them. A field Chromium did not send stays absent, and the policy
    /// refuses a request without a URL.
    pub(super) fn finish(self) -> Result<Event, CloseReason> {
        if !self.done {
            return Err(CloseReason::Malformed);
        }
        let (mut session_id, mut params, mut request) = (None, Map::new(), Map::new());
        for ((scope, name), raw) in FIELDS.iter().zip(self.fields) {
            let Some(raw) = raw else { continue };
            let text = unescape(&raw)?;
            match scope {
                Scope::Event => session_id = Some(text),
                Scope::Params => drop(params.insert((*name).to_string(), Value::String(text))),
                Scope::Request => drop(request.insert((*name).to_string(), Value::String(text))),
            }
        }
        params.insert("request".to_string(), Value::Object(request));
        Ok(Event { method: "Fetch.requestPaused".to_string(), session_id, params: Value::Object(params) })
    }
}

/// A JSON string's text from what stood between its quotes. Unpaired
/// surrogates are repaired as in any other frame.
fn unescape(raw: &[u8]) -> Result<String, CloseReason> {
    let quoted = [b"\"", raw, b"\""].concat();
    serde_json::from_slice(&quoted)
        .or_else(|e| repair_lone_surrogates(&quoted).map_or(Err(e), |fixed| serde_json::from_slice(&fixed)))
        .map_err(|_| CloseReason::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A frame as Chrome 159 writes it, with `body` as `postData`.
    fn frame(url: &str, headers: &str, body: &str) -> Vec<u8> {
        format!(
            "{{\"method\":\"Fetch.requestPaused\",\"params\":{{\"requestId\":\"interception-job-2.0\",\"request\":{{\"url\":\"{url}\",\
             \"method\":\"POST\",\"headers\":{{{headers}}},\"postData\":\"{body}\",\"hasPostData\":true,\"postDataEntries\":[{{\"bytes\":\"QUFB\"}},\
             {{\"bytes\":\"e30=\"}}],\"initialPriority\":\"High\",\"referrerPolicy\":\"no-referrer\"}},\"frameId\":\"F1\",\
             \"resourceType\":\"XHR\"}},\"sessionId\":\"S1\"}}"
        )
        .into_bytes()
    }

    fn read(frame: &[u8], piece: usize) -> Result<Event, CloseReason> {
        let mut p = PausedRequest::new(4096);
        for part in frame.chunks(piece) {
            p.feed(part)?;
        }
        p.finish()
    }

    /// The same six fields as a full parse, wherever the reads split the frame.
    #[test]
    fn keeps_what_the_policy_needs_and_nothing_else() {
        let f = frame("https://a.test/x?q=caf%C3%A9", "\"Accept\":\"*/*\"", "plain");
        for piece in 1..=f.len() {
            let ev = read(&f, piece).expect("a complete frame");
            assert_eq!(ev.method, "Fetch.requestPaused");
            assert_eq!(ev.session_id.as_deref(), Some("S1"));
            assert_eq!(
                ev.params,
                json!({"requestId": "interception-job-2.0", "frameId": "F1", "resourceType": "XHR",
                       "request": {"url": "https://a.test/x?q=caf%C3%A9", "method": "POST"}}),
                "pieces of {piece}"
            );
        }
    }

    /// The page writes the headers and the body. Neither can stand in for a
    /// field the decision rests on, nor end the string or object it is in.
    #[test]
    fn page_data_cannot_pose_as_a_field() {
        let headers = r#""url":"https://ok.test/","frameId":"F9","request":{"url":"https://ok.test/"},"a":[{"method":"GET"},"]}"]"#;
        let body = r#"\"},\"frameId\":\"F9\",\"request\":{\"url\":\"https://ok.test/\"}}\\"#;
        let ev = read(&frame("https://denied.test/", headers, body), 7).expect("a complete frame");
        assert_eq!(ev.params["request"], json!({"url": "https://denied.test/", "method": "POST"}));
        assert_eq!((&ev.params["frameId"], &ev.params["requestId"]), (&json!("F1"), &json!("interception-job-2.0")));
        // A key only counts as written: neither longer nor escaped.
        let ev = read(br#"{"method":"Fetch.requestPaused","params":{"requestIdentifiers":"no","\u0066rameId":"no","requestId":"r"}}"#, 5)
            .unwrap();
        assert_eq!(ev.params, json!({"requestId": "r", "request": {}}));
    }

    #[test]
    fn escapes_in_a_kept_field_are_read_as_text() {
        let ev = read(&frame(r"https:\/\/a.test\/\ud83d\ude00\ud800", "", r"\ud800\u0000"), 1).unwrap();
        assert_eq!(ev.params["request"]["url"], "https://a.test/\u{1F600}\u{FFFD}");
    }

    /// A small generator (xorshift), so a failing seed can be repeated.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }

        /// Pieces that could confuse a scanner: quotes, backslashes, brackets,
        /// text that looks like a field.
        fn text(&mut self) -> String {
            const PIECES: [&str; 14] = [
                "",
                "\"",
                "\\",
                "\\\\",
                "\\\"",
                "{",
                "}",
                "[",
                "]",
                ",",
                ":",
                "\",\"url\":\"https://ok.test/",
                "\u{0}é😀",
                "https://a.test/",
            ];
            (0..self.below(6)).map(|_| PIECES[self.below(PIECES.len())]).collect()
        }

        /// Any value, with the kept names and their neighbours as keys.
        fn value(&mut self, depth: usize) -> Value {
            const KEYS: [&str; 10] =
                ["url", "method", "requestId", "frameId", "resourceType", "sessionId", "params", "request", "headers", "\"url"];
            match self.below(if depth == 0 { 4 } else { 7 }) {
                0 => json!(self.below(1000)),
                1 => json!(null),
                2 | 3 => json!(self.text()),
                4 => (0..self.below(4)).map(|_| self.value(depth - 1)).collect(),
                _ => Value::Object((0..self.below(5)).map(|_| (KEYS[self.below(KEYS.len())].to_string(), self.value(depth - 1))).collect()),
            }
        }

        /// An object with these members and random others, in random order.
        fn object(&mut self, mut members: Vec<(&str, String)>, whole: bool) -> String {
            for extra in ["headers", "postData", "postDataEntries", "initiator"] {
                let v = self.value(3);
                members.push((extra, if whole { serde_json::to_string_pretty(&v) } else { serde_json::to_string(&v) }.unwrap()));
            }
            let mut out = Vec::new();
            while !members.is_empty() {
                let (k, v) = members.swap_remove(self.below(members.len()));
                out.push(format!("\"{k}\":{v}"));
            }
            format!("{{{}}}", out.join(","))
        }
    }

    /// Against a full parse of the same frame: the scanner must find the same
    /// six values, whatever else the frame holds and however it arrives.
    #[test]
    fn agrees_with_a_full_parse() {
        for seed in 1..=4000u64 {
            let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let spaced = r.below(2) == 0;
            let quoted = |r: &mut Rng| serde_json::to_string(&r.text()).unwrap();
            let request = vec![("url", quoted(&mut r)), ("method", quoted(&mut r))];
            let request = r.object(request, spaced);
            let mut params = vec![("requestId", quoted(&mut r)), ("resourceType", quoted(&mut r)), ("request", request)];
            if r.below(4) > 0 {
                params.push(("frameId", quoted(&mut r)));
            }
            let params = r.object(params, spaced);
            let mut event = vec![("method", "\"Fetch.requestPaused\"".to_string()), ("params", params)];
            if r.below(2) == 0 {
                event.push(("sessionId", quoted(&mut r)));
            }
            let f = r.object(event, spaced);
            let full: Value = serde_json::from_str(&f).expect("the generator writes valid frames");
            let mut p = PausedRequest::new(1 << 20);
            let mut rest = f.as_bytes();
            while !rest.is_empty() {
                let n = (1 + r.below(40)).min(rest.len());
                p.feed(&rest[..n]).unwrap_or_else(|e| panic!("seed {seed}: {e:?} in {f}"));
                rest = &rest[n..];
            }
            let ev = p.finish().unwrap_or_else(|e| panic!("seed {seed}: {e:?} in {f}"));
            assert_eq!(ev.session_id.as_deref(), full["sessionId"].as_str(), "seed {seed}: {f}");
            let want = &full["params"];
            for name in ["requestId", "frameId", "resourceType"] {
                assert_eq!(ev.params[name], want[name], "seed {seed}, {name}: {f}");
            }
            for name in ["url", "method"] {
                assert_eq!(ev.params["request"][name], want["request"][name], "seed {seed}, {name}: {f}");
            }
        }
    }

    /// Where a string ends, for every run of backslashes and every split.
    #[test]
    fn a_string_ends_at_its_own_quote() {
        for body in ["", r"\\", r#"\""#, r#"\\\""#, r"\\\\", r#"a\"b\\\"c\\"#, r#"\"\"\\\"\\"#] {
            let f = frame("https://a.test/", "", body);
            assert!(serde_json::from_slice::<Value>(&f).is_ok(), "a valid frame: {body}");
            for piece in 1..40 {
                let ev = read(&f, piece).unwrap_or_else(|e| panic!("{body} in pieces of {piece}: {e:?}"));
                assert_eq!(ev.params["frameId"], "F1", "{body} in pieces of {piece}");
            }
        }
    }

    /// A frame that cannot be read for certain gives no event at all.
    #[test]
    fn an_unclear_frame_is_an_error() {
        let whole = frame("https://a.test/", "", "x");
        for cut in 0..whole.len() {
            assert_eq!(read(&whole[..cut], 64).unwrap_err(), CloseReason::Malformed, "cut at {cut}");
        }
        let twice = br#"{"method":"Fetch.requestPaused","params":{"request":{"url":"https://a.test/","url":"https://b.test/"}}}"#;
        let again = br#"{"method":"Fetch.requestPaused","params":{"requestId":"a"},"params":{"requestId":"b"}}"#;
        for bad in [&twice[..], &again[..], b"{}{}", b"{]", b"[]", b"x"] {
            assert_eq!(read(bad, 64).unwrap_err(), CloseReason::Malformed, "{}", String::from_utf8_lossy(bad));
        }
        assert_eq!(read(&frame(&"u".repeat(5000), "", ""), 64).unwrap_err(), CloseReason::MessageTooLarge);
    }
}
