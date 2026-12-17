//! A text field's editing: a caret anywhere in the text, a selection (shift + arrows, Ctrl+A),
//! cut / copy / paste at the caret and undo. Positions count characters, not bytes.

#[derive(Default, Clone, Debug)]
pub struct TextBox {
    pub text: String,
    /// where typing goes (0 ..= number of characters)
    pub caret: usize,
    /// the other end of the selection, when there is one
    pub anchor: Option<usize>,
    /// earlier (text, caret), newest last, for Ctrl+Z; undone ones for Ctrl+Y
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
}

impl TextBox {
    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte(&self, i: usize) -> usize {
        self.text.char_indices().nth(i).map_or(self.text.len(), |(b, _)| b)
    }

    /// The selection as (start, end), when it is not empty.
    pub fn sel(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.caret).then(|| (a.min(self.caret), a.max(self.caret)))
    }

    pub fn selected(&self) -> Option<&str> {
        let (s, e) = self.sel()?;
        Some(&self.text[self.byte(s)..self.byte(e)])
    }

    /// The whole text replaced (a translation swapped in, cleared): caret at the end.
    pub fn set(&mut self, text: String) {
        self.remember();
        self.text = text;
        self.caret = self.len();
        self.anchor = None;
    }

    fn remember(&mut self) {
        self.undo.push((self.text.clone(), self.caret));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Take out the selection; true if there was one.
    fn drop_sel(&mut self) -> bool {
        let Some((s, e)) = self.sel() else {
            self.anchor = None;
            return false;
        };
        let (bs, be) = (self.byte(s), self.byte(e));
        self.text.replace_range(bs..be, "");
        self.caret = s;
        self.anchor = None;
        true
    }

    /// Type or paste `s` over the selection, keeping the text to `max` characters.
    pub fn insert(&mut self, s: &str, max: usize) {
        self.remember();
        self.drop_sel();
        let room = max.saturating_sub(self.len());
        let s: String = s.chars().take(room).collect();
        let b = self.byte(self.caret);
        self.text.insert_str(b, &s);
        self.caret += s.chars().count();
    }

    /// Backspace (`forward`: Delete): the selection, else the letter before (after) the caret.
    pub fn erase(&mut self, forward: bool) {
        if self.sel().is_none() && (if forward { self.caret >= self.len() } else { self.caret == 0 }) {
            return;
        }
        self.remember();
        if self.drop_sel() {
            return;
        }
        let at = if forward { self.caret } else { self.caret - 1 };
        let (b, e) = (self.byte(at), self.byte(at + 1));
        self.text.replace_range(b..e, "");
        self.caret = at;
    }

    /// Cut: the selected text, taken out.
    pub fn cut(&mut self) -> Option<String> {
        let s = self.selected()?.to_string();
        self.remember();
        self.drop_sel();
        Some(s)
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.len();
    }

    /// Put the caret at `to` (clamped); `extend`: grow the selection to it (shift held).
    pub fn go(&mut self, to: usize, extend: bool) {
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = to.min(self.len());
    }

    /// Arrow left / right: one letter, or (no shift) to the selection's edge.
    pub fn step(&mut self, right: bool, extend: bool) {
        if !extend {
            if let Some((s, e)) = self.sel() {
                return self.go(if right { e } else { s }, false);
            }
        }
        let to = if right { self.caret + 1 } else { self.caret.saturating_sub(1) };
        self.go(to, extend);
    }

    /// Home / End: the start or end of the caret's line.
    pub fn line_edge(&mut self, end: bool, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        if end {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else {
            while i > 0 && chars[i - 1] != '\n' {
                i -= 1;
            }
        }
        self.go(i, extend);
    }

    /// Arrow up / down: the same column of the line above or below (or its end).
    pub fn line_step(&mut self, down: bool, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let start = |i: usize| (0..i).rev().find(|&j| chars[j] == '\n').map_or(0, |j| j + 1);
        let end = |i: usize| (i..chars.len()).find(|&j| chars[j] == '\n').unwrap_or(chars.len());
        let (s, col) = (start(self.caret), self.caret - start(self.caret));
        let to = if down {
            let e = end(self.caret);
            if e >= chars.len() { chars.len() } else { (e + 1 + col).min(end(e + 1)) }
        } else if s == 0 {
            0
        } else {
            let ps = start(s - 1);
            (ps + col).min(s - 1)
        };
        self.go(to, extend);
    }

    /// Ctrl+Z (`back`) / Ctrl+Y.
    pub fn undo(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some((t, c)) = from.pop() {
            to.push((std::mem::replace(&mut self.text, t), self.caret));
            self.caret = c.min(self.text.chars().count());
            self.anchor = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TextBox;

    #[test]
    fn edits_at_the_caret_with_selection_clipboard_and_undo() {
        let mut t = TextBox::default();
        t.insert("Xin chào bạn", 700);
        // into the middle, letters with accents counted as one
        t.go(4, false);
        t.insert("ơi ", 700);
        assert_eq!(t.text, "Xin ơi chào bạn");
        // shift + arrows select, a cut takes it out
        t.go(0, false);
        t.step(true, true);
        t.step(true, true);
        t.step(true, true);
        assert_eq!(t.selected(), Some("Xin"));
        assert_eq!(t.cut().as_deref(), Some("Xin"));
        assert_eq!(t.text, " ơi chào bạn");
        // typing replaces a selection; backspace and delete
        t.select_all();
        t.insert("ab\ncd", 700);
        t.erase(false);
        assert_eq!((t.text.as_str(), t.caret), ("ab\nc", 4));
        t.go(0, false);
        t.erase(true);
        assert_eq!(t.text, "b\nc");
        // lines: End, Home, down / up keep the column
        t.line_edge(true, false);
        assert_eq!(t.caret, 1);
        t.line_step(true, false);
        assert_eq!(t.caret, 3);
        t.line_step(false, false);
        assert_eq!(t.caret, 1);
        // undo and redo
        t.undo(true);
        assert_eq!(t.text, "ab\nc");
        t.undo(false);
        assert_eq!(t.text, "b\nc");
        // the limit
        let mut s = TextBox::default();
        s.insert("abcdef", 4);
        assert_eq!(s.text, "abcd");
    }
}
