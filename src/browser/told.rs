//! What a line of the page view tells an element by, as digests (S13b, R5).
//!
//! A handle means what its line said. The line writer (`page.rs`) therefore
//! makes the digest itself, from the same words and in the same step as the
//! line, and a handle is checked by writing that one element again with the
//! same code (`page::still_says`). An earlier version digested the layout
//! snapshot by rules of its own; four reviews in a row found a place where the
//! two disagreed, and each was a handle that outlived its line.

/// What an element's line says. A handle holds those digests that matter for
/// what its line said, and a fresh reading has all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Told {
    /// Of the text that the line shows for it.
    pub text: Option<u64>,
    /// The same, but any text without a letter or digit counts as none: beside
    /// a name, a tick that comes and goes is a state and not another control.
    pub words: Option<u64>,
    /// Of its own `aria-label` or `title`, where the line tells a symbol or an
    /// empty box by it. A tooltip that no line shows may change ("2 unread") and
    /// the element is still what its line said.
    pub label: Option<u64>,
    /// Role and name, which every use of a handle compares, are all that the line
    /// says: the element need not be read again for it.
    pub named: bool,
}

impl Told {
    /// Do two lines tell an element by the same?
    pub fn same(self, o: Told) -> bool {
        (self.text, self.words, self.label) == (o.text, o.words, o.label)
    }

    /// Does a fresh reading, which has all digests, say the same?
    pub fn fits(self, o: Told) -> bool {
        let same = |a: Option<u64>, b: Option<u64>| a.zip(b).is_none_or(|(a, b)| a == b);
        same(self.text, o.text) && same(self.words, o.words) && same(self.label, o.label)
    }
}

/// A polynomial digest of words that can be put together from the digests of
/// its parts, so the text in nested elements is digested once. Not
/// cryptographic, like `index::digest`. Spaces count as one space between words,
/// wherever they stand: `Invoice 1 23` is not `Invoice 12 3`, and a text is the
/// same one however it is split.
#[derive(Debug, Clone, Copy)]
pub struct Words {
    hash: u64,
    /// The base to the power of the number of characters.
    power: u64,
    any: bool,
    /// Is there a letter or a digit?
    worded: bool,
    /// A space before the first character, and after the last. Without any
    /// characters both say whether there was a space.
    lead: bool,
    trail: bool,
}

impl Default for Words {
    fn default() -> Words {
        Words::NONE
    }
}

impl Words {
    pub const NONE: Words = Words { hash: 0, power: 1, any: false, worded: false, lead: false, trail: false };
    /// Nothing but a space: the edge of a block, a mark.
    pub const SPACE: Words = Words { lead: true, trail: true, ..Words::NONE };
    /// A prime, 2^61 - 1.
    const PRIME: u64 = (1 << 61) - 1;
    const BASE: u64 = 0x0f0f_3c3c_5a5a_9669;

    /// `a * b` modulo the prime, for both below it. What stands above bit 61
    /// counts once more, as 2^61 is 1.
    fn times(a: u64, b: u64) -> u64 {
        let x = u128::from(a) * u128::from(b);
        Words::add((x as u64) & Words::PRIME, (x >> 61) as u64)
    }

    fn add(a: u64, b: u64) -> u64 {
        let s = a + b;
        if s >= Words::PRIME { s - Words::PRIME } else { s }
    }

    fn push(&mut self, c: char) {
        self.hash = Words::add(Words::times(self.hash, Words::BASE), u64::from(u32::from(c)) + 1);
        self.power = Words::times(self.power, Words::BASE);
        self.any = true;
        self.worded |= c.is_alphanumeric();
    }

    pub fn of(s: &str) -> Words {
        let mut w = Words::NONE;
        for c in s.chars() {
            if c.is_whitespace() {
                w.lead |= !w.any;
                w.trail = true;
                continue;
            }
            if std::mem::take(&mut w.trail) && w.any {
                w.push(' ');
            }
            w.push(c);
        }
        w
    }

    pub fn then(self, o: Words) -> Words {
        if !self.any {
            return Words { lead: o.lead || self.lead, trail: o.trail || (!o.any && self.lead), ..o };
        }
        if !o.any {
            return Words { trail: self.trail || o.lead, ..self };
        }
        let mut w = self;
        if self.trail || o.lead {
            w.push(' ');
        }
        Words {
            hash: Words::add(Words::times(w.hash, o.power), o.hash),
            power: Words::times(w.power, o.power),
            any: true,
            worded: w.worded || o.worded,
            lead: self.lead,
            trail: o.trail,
        }
    }

    /// With a space on either side.
    pub fn apart(self) -> Words {
        Words::SPACE.then(self).then(Words::SPACE)
    }

    pub fn told(self) -> Told {
        Told { text: Some(self.hash), words: Some(if self.worded { self.hash } else { 0 }), label: None, named: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_do_not_depend_on_how_they_are_split() {
        let of = Words::of;
        let whole = of("Order 17, 3 May");
        let parts = of("Or").then(of("der ")).then(Words::NONE).then(of(" 17, 3 M").then(of("ay")));
        assert_eq!(whole.hash, parts.hash);
        for other in ["Order 71, 3 May", "Order 17, 3 Ma", "rOder 17, 3 May", "Order 1 7, 3 May", "Order17, 3 May", ""] {
            assert_ne!(whole.hash, of(other).hash, "{other:?}");
        }
        // A change far beyond any cap on names is a change.
        let long = "é".repeat(5_000);
        assert_ne!(of(&format!("{long}17")).hash, of(&format!("{long}42")).hash);
        // A space counts wherever it stands, once, and in any grouping.
        let (a, b, gap) = (of("1"), of("23"), Words::SPACE);
        for w in [
            a.then(gap).then(b),
            a.then(gap.then(b)),
            a.then(gap.then(gap)).then(of(" 23")),
            of("1\n\t 23"),
            gap.then(a).then(gap).then(b).then(gap),
            a.apart().then(b.apart()),
        ] {
            assert_eq!(w.hash, of("1 23").hash);
        }
        assert_eq!(a.then(b).hash, of("12").then(of("3")).hash);
        assert!(of("✓").told().words == Some(0) && of("✓").told().text != of("").told().text);
    }

    /// The fast reduction against the plain one.
    #[test]
    fn the_digest_is_a_polynomial_over_its_prime() {
        let p = u128::from(Words::PRIME);
        let mut a = Words::BASE;
        for _ in 0..1_000 {
            let plain = (u128::from(a) * u128::from(Words::BASE) % p) as u64;
            assert_eq!(Words::times(a, Words::BASE), plain);
            a = plain;
        }
        assert_eq!(Words::times(Words::PRIME - 1, Words::PRIME - 1), 1);
    }
}
