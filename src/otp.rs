//! The one-time code in a message ("Ma OTP cua ban la 482913"), for a button that copies it.
//! Only on the person's click; nothing is kept.

use crate::panel::fold;

/// What stands near such a code (without accents). A code is only one with one of these around.
const SAYS: [&str; 24] = [
    "otp", "ma xac nhan", "ma xac thuc", "ma xac minh", "ma dang nhap", "ma kich hoat", "ma bao mat", "ma bi mat", "ma mot lan", "mat khau mot lan",
    "ma cua ban", "verification code", "security code", "login code", "sign-in code", "access code", "confirmation code", "authentication code", "one-time", "one time",
    "passcode", "your code", "code is", "2fa",
];

/// The code in a notification's words, its digits together.
pub fn code(title: &str, body: &str) -> Option<String> {
    let text: Vec<char> = fold(&format!("{title} \n {body}")).chars().collect();
    let plain: String = text.iter().collect();
    let place = |byte: usize| plain[..byte].chars().count();
    let mut said: Vec<(usize, usize)> = SAYS.iter().flat_map(|s| plain.match_indices(s).map(|(i, s)| (place(i), place(i + s.len()))).collect::<Vec<_>>()).collect();
    // "482 913 is your Instagram code"
    if let Some(i) = plain.find("is your").filter(|i| plain[*i..].contains("code")) {
        said.push((place(i), place(i) + 7));
    }
    let digit = |i: usize| text.get(i).is_some_and(char::is_ascii_digit);
    let run = |i: usize| (i..).take_while(|&k| digit(k)).count();
    let mut best: Option<(usize, String)> = None;
    let mut i = 0;
    while i < text.len() && !said.is_empty() {
        let n = run(i);
        if n == 0 {
            i += 1;
            continue;
        }
        let (from, mut to) = (i, i + n);
        let mut found: String = text[from..to].iter().collect();
        // "123 456", "123-456" (a phone number has more groups: not one)
        let split = |k: usize| matches!(text.get(k), Some(' ' | '-')) && digit(k + 1);
        if n == 3 && split(to) && run(to + 1) == 3 {
            found.extend(&text[to + 1..to + 4]);
            to += 4;
        }
        i = to;
        let before = from.checked_sub(1).map(|k| text[k]);
        // ("G-482913")
        let google = before == Some('-') && from >= 2 && text[from - 2] == 'g';
        let glued = before.is_some_and(|c| c.is_alphanumeric() || "+/#*_".contains(c) || (c == '-' && !google))
            || (before.is_some_and(|c| ".,: ".contains(c)) && from >= 2 && digit(from - 2) && n <= 4);
        let after: String = text[to..].iter().take(8).collect();
        let more = after.starts_with(|c: char| c.is_alphanumeric() || "%/*_-".contains(c))
            || (after.starts_with(['.', ',', ':']) && digit(to + 1))
            || (n <= 4 && split(to));
        let word = after.trim_start().split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        let money = matches!(word, "vnd" | "d" | "dong" | "usd" | "eur" | "k") || after.starts_with(['$', '₫']) || matches!(before, Some('$' | '₫'));
        if glued || more || money || !(4..=8).contains(&found.len()) {
            continue;
        }
        // the one nearest to the words, sooner after them than before
        let far = said.iter().map(|&(a, b)| if from >= b { from - b } else { a.saturating_sub(to) + 12 }).min().unwrap_or(usize::MAX);
        if far <= 90 && best.as_ref().is_none_or(|b| far < b.0) {
            best = Some((far, found));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_code() {
        for (title, body, want) in [
            ("Techcombank", "Ma OTP cua ban la 482913. Khong chia se ma nay voi bat ky ai.", "482913"),
            ("VCB", "Quy khach dang chuyen 5,000,000 VND toi TK 0123456789. Ma OTP: 135790, hieu luc 120 giay", "135790"),
            ("VCB", "OTP 771204 de thanh toan 250000 VND luc 14:05 24/12/2026", "771204"),
            ("Google", "G-482913 là mã xác minh Google của bạn.", "482913"),
            ("Instagram", "482 913 is your Instagram code. Don't share it.", "482913"),
            ("Discord", "Your Discord verification code is: 1234", "1234"),
            ("Zalo", "Mã đăng nhập Zalo của bạn là 5071. Có hiệu lực trong 5 phút", "5071"),
            ("Microsoft", "Use 7203948 as your security code", "7203948"),
            ("Mã xác nhận", "0042-17 | 004217", "004217"),
            ("Telegram", "Login code: 53817. Do not give this code to anyone.", "53817"),
            ("Shopee", "Nhap ma xac thuc 123-456 de dang nhap", "123456"),
        ] {
            assert_eq!(code(title, body).as_deref(), Some(want), "{body}");
        }
    }

    #[test]
    fn no_code_no_button() {
        for (title, body) in [
            ("Shopee", "Đơn hàng 12345678 đã được giao"),
            ("Mẹ", "Gọi lại số 0912345678 nhé"),
            ("VCB", "SD TK 0123456789 +5,000,000VND luc 14:05. SD 12,345,678VND"),
            ("Techcombank", "Khong cung cap ma OTP cho bat ky ai"),
            ("Techcombank", "Mien phi OTP tu 01/01/2027, hotline 1800 588 822"),
            ("Lan", "code is on github, 2026-12-24"),
            ("Viettel", "Can ho tro ma OTP goi 1900 8198"),
            ("", ""),
        ] {
            assert_eq!(code(title, body), None, "{body}");
        }
    }
}
