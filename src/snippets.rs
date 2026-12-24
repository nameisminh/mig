//! Texts kept to be copied again (an account number, an address, an answer used often). They are
//! made and removed with "/mẫu" in the search box, found there by name, and Enter copies one.
//! Kept as plain text in settings.ini: not a place for passwords.

use crate::i18n::tr;
use crate::panel::fold;

const KEY: &str = "Snippets";
/// between two of them, and between a name and its text
const SEP: char = '\u{1E}';
const MID: char = '\u{1F}';
const MAX: usize = 100;
const MAX_TEXT: usize = 10_000;
const MAX_NAME: usize = 40;

/// Every one kept: (name, text), the newest last.
pub fn all() -> Vec<(String, String)> {
    let kept = crate::reg::get_string(KEY).unwrap_or_default();
    kept.split(SEP).filter_map(|s| s.split_once(MID)).map(|(n, t)| (n.into(), t.into())).collect()
}

pub fn text(name: &str) -> Option<String> {
    all().into_iter().find(|s| s.0 == name).map(|s| s.1)
}

/// What follows "/mẫu" (or "/mau", "/snippet") in `line`; None: something else.
pub fn command(line: &str) -> Option<&str> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    matches!(fold(word).as_str(), "/mau" | "/snippet").then(|| rest.trim())
}

/// How "/mẫu" is used.
pub fn usage() -> String {
    tr("/snippet name = text keeps it · /snippet name keeps what you copied · /snippet name = removes it", "/mẫu tên = nội dung để lưu · /mẫu tên để lưu chữ vừa copy · /mẫu tên = để xoá").into()
}

/// Do what was typed after "/mẫu"; `copied` reads the clipboard. The answer to show, and
/// whether something was done (then the box is emptied).
pub fn run(rest: &str, copied: impl FnOnce() -> Option<String>) -> (String, bool) {
    let mut list = all();
    let (name, given) = match rest.split_once('=') {
        Some((n, t)) => (n.trim(), Some(t.trim())),
        None => (rest, None),
    };
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let at = list.iter().position(|s| fold(&s.0) == fold(&name));
    if name.is_empty() {
        return (usage(), false);
    }
    if name.chars().count() > MAX_NAME {
        return (tr("Use a shorter name", "Đặt tên ngắn hơn nhé").into(), false);
    }
    // "name =": forget it
    if given == Some("") {
        let Some(i) = at else { return (format!("{} “{name}”", tr("There is no", "Không có mẫu")), false) };
        let gone = list.remove(i).0;
        save(&list);
        return (format!("{} “{gone}”", tr("Removed", "Đã xoá mẫu")), true);
    }
    let text = match given {
        Some(t) => t.to_string(),
        // (a kept text is only written over when the new one is typed out)
        None if at.is_some() => return (format!("“{name}” {}", tr("is there already: /snippet name = text to change it", "đã có. Gõ /mẫu tên = nội dung mới để đổi")), false),
        None => match copied().filter(|t| !t.trim().is_empty()) {
            Some(t) => t,
            None => return (tr("Copy a text first, or type: /snippet name = text", "Copy chữ trước, hoặc gõ: /mẫu tên = nội dung").into(), false),
        },
    };
    let text = text.replace([SEP, MID], " ");
    if text.chars().count() > MAX_TEXT {
        return (tr("The text is too long", "Chữ dài quá").into(), false);
    }
    match at {
        Some(i) => list[i].1 = text,
        None if list.len() >= MAX => return (tr("100 are kept already: remove one first", "Đã đủ 100 mẫu, xoá bớt trước nhé").into(), false),
        None => list.push((name.clone(), text)),
    }
    save(&list);
    (format!("{} “{name}” {}", tr("Kept. Type", "Đã lưu. Gõ"), tr("and Enter to copy it", "rồi Enter để copy")), true)
}

fn save(list: &[(String, String)]) {
    let s: Vec<String> = list.iter().map(|(n, t)| format!("{n}{MID}{t}")).collect();
    crate::reg::set_string(KEY, &s.join(&SEP.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_changed_and_removed() {
        // (put back afterwards: a run without ISLAND_SETTINGS uses the real settings)
        let saved = crate::reg::get_string(KEY).unwrap_or_default();
        crate::reg::set_string(KEY, "");
        assert_eq!(command("/mẫu  stk = 1"), Some("stk = 1"));
        assert_eq!(command("/Snippet"), Some(""));
        assert_eq!(command("/mẫumã x"), None);
        assert_eq!(command("mẫu x"), None);
        let none = || None;
        assert!(!run("", none).1);
        assert!(run("stk = 0123 = VCB", none).1);
        assert_eq!(text("stk").as_deref(), Some("0123 = VCB"));
        // from the clipboard, more lines kept; the same name is not written over
        assert!(run("Địa chỉ", || Some("1 A\n2 B".into())).1);
        assert_eq!(text("Địa chỉ").as_deref(), Some("1 A\n2 B"));
        assert!(!run("dia chi", || Some("x".into())).1);
        assert!(!run("mới", none).1 && !run("mới", || Some("  ".into())).1);
        // changed, however the name is typed
        assert!(run("STK = 9", none).1);
        assert_eq!(all(), [("stk".to_string(), "9".to_string()), ("Địa chỉ".into(), "1 A\n2 B".into())]);
        assert!(run("stk =", none).1 && !run("stk =", none).1);
        assert_eq!(all().len(), 1);
        crate::reg::set_string(KEY, &saved);
    }
}
