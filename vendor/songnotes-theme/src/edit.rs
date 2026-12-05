//! The caret of a one-line edit field, shared by every SongNotes app so the fields behave alike: Left and Right move it (with Ctrl or
//! Cmd by word, with Shift they select), Home and End go to the ends, Backspace and Delete remove the selection or a character, text
//! is typed or pasted at the caret in place of a selection, Ctrl or Cmd+A selects all. No dependencies and no window: the app keeps
//! a [`Caret`] beside its text, passes keys to [`key`], draws the caret and selection, and calls [`Caret::set`] on a click.
//!
//! Keys are named as the apps name them (`"left"`, `"home"`, `"delete"`, `"backspace"`, `"enter"`, `"escape"`, or the character), with
//! modifiers in front as a chord: `"shift+left"`, `"ctrl+a"`, `"ctrl+shift+right"` (`"cmd+"` counts as `"ctrl+"`).

/// Where the caret is in a text, in characters, and the other end of the selection (the same when nothing is selected).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    pub at: usize,
    pub anchor: usize,
}

/// What a field takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The most characters.
    pub max_len: usize,
    /// One decimal point.
    pub point: bool,
    /// A leading minus sign.
    pub minus: bool,
    /// A leading plus sign.
    pub plus: bool,
    /// Letters, spaces and `- _ . '` as well as digits (a name).
    pub text: bool,
    /// Any printable character (a chat message, a link).
    pub any: bool,
}

impl Rules {
    /// A whole number of up to `max_len` digits.
    pub const fn digits(max_len: usize) -> Rules {
        Rules { max_len, point: false, minus: false, plus: false, text: false, any: false }
    }

    /// A number with a point, and a sign when `signed`.
    pub const fn number(max_len: usize, signed: bool) -> Rules {
        Rules { max_len, point: true, minus: signed, plus: signed, text: false, any: false }
    }

    /// Any text of up to `max_len` characters.
    pub const fn text(max_len: usize) -> Rules {
        Rules { max_len, point: false, minus: false, plus: false, text: true, any: false }
    }

    /// Any printable text of up to `max_len` characters.
    pub const fn any(max_len: usize) -> Rules {
        Rules { max_len, point: false, minus: false, plus: false, text: false, any: true }
    }
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The text or the caret changed (or the key was taken and did nothing).
    Edited,
    /// Enter: apply the field.
    Enter,
    /// Escape: leave it.
    Escape,
    /// Not a key of a field.
    Ignored,
}

impl Caret {
    /// The caret at the end of `text`.
    pub fn end_of(text: &str) -> Caret {
        let n = text.chars().count();
        Caret { at: n, anchor: n }
    }

    /// Puts the caret at character `at` (a click); `extend` keeps the selection's other end (a Shift-click).
    pub fn set(&mut self, text: &str, at: usize, extend: bool) {
        let at = at.min(text.chars().count());
        *self = Caret { at, anchor: if extend { self.anchor.min(text.chars().count()) } else { at } };
    }

    /// The selected range in characters, low to high (empty when nothing is selected).
    pub fn range(&self, text: &str) -> (usize, usize) {
        let n = text.chars().count();
        let (a, b) = (self.at.min(n), self.anchor.min(n));
        (a.min(b), a.max(b))
    }

    /// The selected text, for copy and cut.
    pub fn selection(&self, text: &str) -> Option<String> {
        let (lo, hi) = self.range(text);
        (lo != hi).then(|| text.chars().skip(lo).take(hi - lo).collect())
    }

    /// Removes the selection (for cut). Returns whether there was one.
    pub fn delete_selection(&mut self, text: &mut String) -> bool {
        let (lo, hi) = self.range(text);
        if lo == hi {
            *self = Caret { at: lo, anchor: lo };
            return false;
        }
        let kept: String = text.chars().take(lo).chain(text.chars().skip(hi)).collect();
        *text = kept;
        *self = Caret { at: lo, anchor: lo };
        true
    }

    /// Types `c` at the caret in place of the selection, if the field takes it there. Returns whether it did.
    pub fn insert(&mut self, text: &mut String, c: char, rules: &Rules) -> bool {
        let (lo, hi) = self.range(text);
        let mut chars: Vec<char> = text.chars().collect();
        chars.drain(lo..hi);
        if chars.len() >= rules.max_len {
            return false;
        }
        let sign = |s: char| lo == 0 && !chars.first().is_some_and(|f| *f == '-' || *f == '+') && c == s;
        let ok = (rules.any && !c.is_control())
            || c.is_ascii_digit()
            || (c == '.' && rules.point && !chars.contains(&'.'))
            || (sign('-') && rules.minus)
            || (sign('+') && rules.plus)
            || (rules.text && (c == ' ' || c.is_alphanumeric() || "-_.'".contains(c)));
        if !ok {
            return false;
        }
        chars.insert(lo, c);
        *text = chars.into_iter().collect();
        *self = Caret { at: lo + 1, anchor: lo + 1 };
        true
    }

    /// Types pasted text at the caret: what the field takes, a character at a time (line breaks and the rest left out).
    pub fn paste(&mut self, text: &mut String, pasted: &str, rules: &Rules) {
        for c in pasted.chars() {
            self.insert(text, c, rules);
        }
    }
}

/// The start of the word the caret is in or after.
fn word_start(chars: &[char], at: usize) -> usize {
    let mut i = at.min(chars.len());
    while i > 0 && !chars[i - 1].is_alphanumeric() {
        i -= 1;
    }
    while i > 0 && chars[i - 1].is_alphanumeric() {
        i -= 1;
    }
    i
}

/// The end of the word the caret is in or before.
fn word_end(chars: &[char], at: usize) -> usize {
    let mut i = at.min(chars.len());
    while i < chars.len() && !chars[i].is_alphanumeric() {
        i += 1;
    }
    while i < chars.len() && chars[i].is_alphanumeric() {
        i += 1;
    }
    i
}

/// Splits a chord such as `"ctrl+shift+left"` into its modifiers (shift, ctrl-or-cmd, alt) and the key. A lone `"+"` or `"-"` is a key.
pub fn split_chord(chord: &str) -> (bool, bool, bool, &str) {
    let (mut shift, mut ctrl, mut alt) = (false, false, false);
    let mut rest = chord;
    loop {
        if let Some(r) = rest.strip_prefix("shift+").filter(|r| !r.is_empty()) {
            shift = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("ctrl+").or_else(|| rest.strip_prefix("cmd+")).filter(|r| !r.is_empty()) {
            ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt+").filter(|r| !r.is_empty()) {
            alt = true;
            rest = r;
        } else {
            return (shift, ctrl, alt, rest);
        }
    }
}

/// Handles one key chord in a field holding `text`.
pub fn key(text: &mut String, caret: &mut Caret, chord: &str, rules: &Rules) -> Outcome {
    let (shift, ctrl, alt, k) = split_chord(chord);
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let (at, anchor) = (caret.at.min(len), caret.anchor.min(len));
    let go = |caret: &mut Caret, to: usize| *caret = Caret { at: to.min(len), anchor: if shift { anchor } else { to.min(len) } };
    match k {
        "escape" => Outcome::Escape,
        "enter" => Outcome::Enter,
        "a" if ctrl && !alt => {
            *caret = Caret { at: len, anchor: 0 };
            Outcome::Edited
        }
        "left" => {
            let to = if ctrl {
                word_start(&chars, at)
            } else if at != anchor && !shift {
                at.min(anchor)
            } else {
                at.saturating_sub(1)
            };
            go(caret, to);
            Outcome::Edited
        }
        "right" => {
            let to = if ctrl {
                word_end(&chars, at)
            } else if at != anchor && !shift {
                at.max(anchor)
            } else {
                at + 1
            };
            go(caret, to);
            Outcome::Edited
        }
        "home" => {
            go(caret, 0);
            Outcome::Edited
        }
        "end" => {
            go(caret, len);
            Outcome::Edited
        }
        "backspace" | "delete" if !ctrl && !alt => {
            if at == anchor {
                let (from, to) = if k == "backspace" { (at.saturating_sub(1), at) } else { (at, (at + 1).min(len)) };
                *caret = Caret { at: to, anchor: from };
            }
            caret.delete_selection(text);
            Outcome::Edited
        }
        _ if ctrl || alt => Outcome::Ignored,
        "space" => {
            caret.insert(text, ' ', rules);
            Outcome::Edited
        }
        k if k.chars().count() == 1 => {
            let c = k.chars().next().unwrap_or(' ');
            caret.insert(text, c, rules);
            Outcome::Edited
        }
        _ => Outcome::Ignored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str, chords: &[&str], rules: Rules) -> (String, Caret) {
        let mut t = text.to_string();
        let mut c = Caret::end_of(&t);
        for k in chords {
            key(&mut t, &mut c, k, &rules);
        }
        (t, c)
    }

    #[test]
    fn the_caret_moves_inserts_and_deletes() {
        let (t, c) = typed("100", &["left", "left", "5"], Rules::number(7, false));
        assert_eq!((t.as_str(), c.at), ("1500", 2));
        let (t, c) = typed("1500", &["home", "delete", "delete"], Rules::number(7, false));
        assert_eq!((t.as_str(), c.at), ("00", 0));
        let (t, _) = typed("1500", &["left", "backspace", "backspace"], Rules::number(7, false));
        assert_eq!(t, "10");
        let (t, _) = typed("12", &["home", "backspace", "end", "delete"], Rules::number(7, false));
        assert_eq!(t, "12", "nothing past either end");
    }

    #[test]
    fn selecting_replaces_and_a_chord_can_carry_modifiers() {
        let (t, c) = typed("1234", &["shift+left", "shift+left"], Rules::digits(7));
        assert_eq!((c.range(&t), c.selection(&t).as_deref()), ((2, 4), Some("34")));
        let (t, _) = typed("1234", &["shift+home", "9"], Rules::digits(7));
        assert_eq!(t, "9");
        let (t, c) = typed("1234", &["ctrl+a", "ctrl+a"], Rules::digits(7));
        assert_eq!((c.range(&t), c.at), ((0, 4), 4));
        let (t, _) = typed("1234", &["cmd+a", "5"], Rules::digits(7));
        assert_eq!(t, "5");
        let (t, c) = typed("12", &["shift+home", "right"], Rules::digits(7));
        assert_eq!(c.at, 2, "an arrow collapses a selection to its end: {t}");
    }

    #[test]
    fn a_field_takes_only_what_its_rules_allow() {
        let n = Rules::number(7, true);
        assert_eq!(typed("", &["-", "1", ".", ".", "5", "-"], n).0, "-1.5");
        assert_eq!(typed("5", &["home", "-"], n).0, "-5");
        assert_eq!(typed("5", &["home", "-", "-"], n).0, "-5", "one sign");
        assert_eq!(typed("12", &["x", "."], Rules::digits(7)).0, "12", "a whole number takes no point or letters");
        assert_eq!(typed("1234567", &["8"], Rules::digits(7)).0, "1234567", "the limit");
        assert_eq!(typed("ab", &["space", "c", "-"], Rules::text(32)).0, "ab c-");
        assert_eq!(typed("a", &["!", "\u{7}", "?"], Rules::any(8)).0, "a!?", "any printable character");
    }

    #[test]
    fn words_jump_and_paste_keeps_what_fits() {
        let (t, c) = typed("one two", &["ctrl+left"], Rules::text(32));
        assert_eq!((t.as_str(), c.at), ("one two", 4));
        let (_, c) = typed("one two", &["ctrl+left", "ctrl+left", "ctrl+right"], Rules::text(32));
        assert_eq!(c.at, 3);
        let mut t = "12".to_string();
        let mut c = Caret { at: 1, anchor: 1 };
        c.paste(&mut t, "3x4\n5", &Rules::digits(5));
        assert_eq!((t.as_str(), c.at), ("13452", 4));
        let mut t = "abcd".to_string();
        let mut c = Caret { at: 1, anchor: 3 };
        assert!(c.delete_selection(&mut t));
        assert_eq!((t.as_str(), c.at), ("ad", 1));
        c.set(&t, 9, false);
        assert_eq!(c.at, 2);
    }
}
