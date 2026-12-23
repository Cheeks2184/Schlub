//! Keyboard definitions: named keys, chords and per-character typing.
//!
//! Input goes to the page through browser input events (`Input.dispatchKeyEvent`),
//! the same path a physical keyboard takes inside the renderer. Nothing here
//! reaches the operating system or the browser's own shortcuts. Clipboard chords
//! are refused: the clipboard is denied by default (docs/security.md).

/// One physical key as the browser describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDef {
    /// DOM `key` value, e.g. `Enter`, `a`, `A`.
    pub key: String,
    /// DOM `code` value, e.g. `Enter`, `KeyA`.
    pub code: String,
    /// Windows virtual key code, which Chromium uses for default actions.
    pub key_code: u32,
    /// Text the key inserts (printable keys and Enter), if any.
    pub text: Option<String>,
}

/// A parsed chord: modifiers plus one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub alt: bool,
    pub control: bool,
    pub meta: bool,
    pub shift: bool,
    pub key: KeyDef,
}

impl Chord {
    /// CDP `modifiers` bits: Alt=1, Ctrl=2, Meta=4, Shift=8.
    pub fn bits(&self) -> u8 {
        u8::from(self.alt) | (u8::from(self.control) << 1) | (u8::from(self.meta) << 2) | (u8::from(self.shift) << 3)
    }

    /// Editing command Chromium should run for this chord, where the renderer
    /// needs it named explicitly (select all).
    pub fn command(&self) -> Option<&'static str> {
        let primary = self.control || self.meta;
        if primary && !self.alt && !self.shift && self.key.code == "KeyA" { Some("selectAll") } else { None }
    }
}

const NAMED: &[(&str, &str, u32)] = &[
    ("Enter", "Enter", 13),
    ("Tab", "Tab", 9),
    ("Escape", "Escape", 27),
    ("Backspace", "Backspace", 8),
    ("Delete", "Delete", 46),
    ("Insert", "Insert", 45),
    ("ArrowUp", "ArrowUp", 38),
    ("ArrowDown", "ArrowDown", 40),
    ("ArrowLeft", "ArrowLeft", 37),
    ("ArrowRight", "ArrowRight", 39),
    ("Home", "Home", 36),
    ("End", "End", 35),
    ("PageUp", "PageUp", 33),
    ("PageDown", "PageDown", 34),
    ("Space", "Space", 32),
    ("F1", "F1", 112),
    ("F2", "F2", 113),
    ("F3", "F3", 114),
    ("F4", "F4", 115),
    ("F5", "F5", 116),
    ("F6", "F6", 117),
    ("F7", "F7", 118),
    ("F8", "F8", 119),
    ("F9", "F9", 120),
    ("F10", "F10", 121),
    ("F11", "F11", 122),
    ("F12", "F12", 123),
];

/// US-layout punctuation: (unshifted, shifted, code, key code).
const PUNCT: &[(char, char, &str, u32)] = &[
    ('`', '~', "Backquote", 192),
    ('-', '_', "Minus", 189),
    ('=', '+', "Equal", 187),
    ('[', '{', "BracketLeft", 219),
    (']', '}', "BracketRight", 221),
    ('\\', '|', "Backslash", 220),
    (';', ':', "Semicolon", 186),
    ('\'', '"', "Quote", 222),
    (',', '<', "Comma", 188),
    ('.', '>', "Period", 190),
    ('/', '?', "Slash", 191),
];
const SHIFTED_DIGITS: &str = ")!@#$%^&*(";

/// The key for one character on a US layout, and whether it needs Shift.
/// `None` for characters no key produces directly (they are inserted as text).
pub fn char_key(c: char) -> Option<(KeyDef, bool)> {
    let def = |key: String, code: String, key_code: u32, text: Option<String>| KeyDef { key, code, key_code, text };
    match c {
        'a'..='z' => {
            Some((def(c.to_string(), format!("Key{}", c.to_ascii_uppercase()), c.to_ascii_uppercase() as u32, Some(c.to_string())), false))
        }
        'A'..='Z' => Some((def(c.to_string(), format!("Key{c}"), c as u32, Some(c.to_string())), true)),
        '0'..='9' => Some((def(c.to_string(), format!("Digit{c}"), c as u32, Some(c.to_string())), false)),
        ' ' => Some((def(" ".into(), "Space".into(), 32, Some(" ".into())), false)),
        '\n' => Some((def("Enter".into(), "Enter".into(), 13, Some("\r".into())), false)),
        '\t' => Some((def("Tab".into(), "Tab".into(), 9, None), false)),
        _ => {
            if let Some(i) = SHIFTED_DIGITS.find(c) {
                let d = char::from(b'0' + i as u8);
                return Some((def(c.to_string(), format!("Digit{d}"), d as u32, Some(c.to_string())), true));
            }
            PUNCT.iter().find_map(|&(lo, hi, code, kc)| {
                if c == lo {
                    Some((def(c.to_string(), code.into(), kc, Some(c.to_string())), false))
                } else if c == hi {
                    Some((def(c.to_string(), code.into(), kc, Some(c.to_string())), true))
                } else {
                    None
                }
            })
        }
    }
}

/// Parse `Enter`, `a`, `Control+A`, `Shift+Tab`, ... Exactly one non-modifier key.
pub fn parse_chord(s: &str) -> Result<Chord, String> {
    if s.is_empty() || s.len() > crate::limits::MAX_KEY_BYTES {
        return Err("`key` must be a key name such as \"Enter\" or a chord such as \"Control+A\".".into());
    }
    let parts: Vec<&str> = if s == "+" { vec!["+"] } else { s.split('+').collect() };
    let (mods, last) = parts.split_at(parts.len() - 1);
    let mut c = Chord {
        alt: false,
        control: false,
        meta: false,
        shift: false,
        key: KeyDef { key: String::new(), code: String::new(), key_code: 0, text: None },
    };
    for m in mods {
        let slot = match *m {
            "Alt" => &mut c.alt,
            "Control" => &mut c.control,
            "Meta" => &mut c.meta,
            "Shift" => &mut c.shift,
            other => return Err(format!("Unknown modifier {other:?} in {s:?}; use Alt, Control, Meta or Shift.")),
        };
        if *slot {
            return Err(format!("Modifier {m} appears twice in {s:?}."));
        }
        *slot = true;
    }
    let name = last[0];
    if let Some(&(key, code, kc)) = NAMED.iter().find(|(k, _, _)| *k == name) {
        let key = if key == "Space" { " " } else { key };
        let text = match name {
            "Enter" => Some("\r".to_string()),
            "Space" => Some(" ".to_string()),
            _ => None,
        };
        c.key = KeyDef { key: key.into(), code: code.into(), key_code: kc, text };
    } else {
        let mut chars = name.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            return Err(format!("Unknown key {name:?}. Use a single character or a name such as Enter, Tab, Escape or ArrowDown."));
        };
        let Some((mut def, needs_shift)) = char_key(ch) else {
            return Err(format!("{name:?} is not on a standard keyboard; use `type` to enter it as text."));
        };
        // Shortcut names write letters in upper case ("Control+A") without
        // meaning Shift: with a command modifier, a letter is the plain key.
        let command = c.control || c.alt || c.meta;
        if command && ch.is_ascii_alphabetic() && !c.shift {
            def.key = ch.to_ascii_lowercase().to_string();
        } else {
            // With Shift held, a letter key reports its upper-case form.
            if c.shift && ch.is_ascii_lowercase() {
                def.key = ch.to_ascii_uppercase().to_string();
                def.text = Some(def.key.clone());
            }
            c.shift |= needs_shift;
        }
        c.key = def;
    }
    // Text is not inserted while a command modifier is held.
    if c.control || c.alt || c.meta {
        c.key.text = None;
    }
    let primary = c.control || c.meta;
    if primary && matches!(c.key.code.as_str(), "KeyC" | "KeyX" | "KeyV") {
        return Err("Clipboard shortcuts are not available: the clipboard is closed to agents.".into());
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_parse_strictly() {
        let c = parse_chord("Control+A").unwrap();
        assert!(c.control && !c.shift && c.key.code == "KeyA" && c.key.key == "a" && c.key.text.is_none());
        let cs = parse_chord("Control+Shift+A").unwrap();
        assert!(cs.control && cs.shift && cs.command().is_none());
        assert_eq!(c.command(), Some("selectAll"));
        assert_eq!(c.bits(), 2);
        let e = parse_chord("Enter").unwrap();
        assert_eq!((e.key.key.as_str(), e.key.key_code, e.key.text.as_deref()), ("Enter", 13, Some("\r")));
        let q = parse_chord("?").unwrap();
        assert!(q.shift && q.key.code == "Slash");
        let s = parse_chord("Shift+a").unwrap();
        assert_eq!(s.key.key, "A");
        assert_eq!(parse_chord("+").unwrap().key.code, "Equal");
        assert!(parse_chord("Control+V").is_err());
        assert!(parse_chord("Control+Control+A").is_err());
        assert!(parse_chord("Hyper+A").is_err());
        assert!(parse_chord("Enterr").is_err());
        assert!(parse_chord("é").is_err());
        assert!(parse_chord("").is_err());
    }

    #[test]
    fn characters_map_to_us_keys() {
        assert_eq!(char_key('a').unwrap().0.code, "KeyA");
        assert!(char_key('A').unwrap().1);
        assert_eq!(char_key('!').unwrap().0.code, "Digit1");
        assert_eq!(char_key('"').unwrap().0.code, "Quote");
        assert!(char_key('é').is_none());
        assert!(char_key('😀').is_none());
    }
}
