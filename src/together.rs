//! Two love pages joined: a kiss clicked on one shows on the other, and both count from the same
//! day with the same list of days. Each of the two has an account (a name and a password), signed
//! in on any of their computers (here) and phones (a browser or the app: love/src/page.html).
//!
//! They meet in a room on the love server (love/src/index.js), which keeps the last things said, so
//! neither has to be there for the other. It reads none of it: the name and the password make the
//! proof and the key of an account's box; the box holds the room's code, and that makes the room's
//! key. The recovery code does what the password does: the box's key is there once more, sealed with
//! it. An invitation is a code too, in a link after the # (a browser does not send that part): it
//! opens a box with the room's code in it, once. And each of the two holds a way back for the other
//! ("help" in the room's text, "aid" at the server): a code that is good for one new password, and
//! gives nothing that the one who holds it does not have.
//!
//! What goes over the line, as JSON: "old" [number, id, kiss] and "d" (the day, the days, the
//! names, version "v") from the server, the same without the number to it, "end" when one parts.
//! A picture ("p", sealed as it is, a JPEG) goes with its message; the server hands it out by the
//! message's number ("get"). (page.html and Love.kt speak it too: change all.)

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Win32::Security::Cryptography::*;

use crate::events::{self, Event};
use crate::i18n::tr;
use crate::{keep, love, love_pic, reg, relay};

/// The fields typed in on the sheet (Hit::WEdit): an invitation, the account's name, its password,
/// its recovery code.
pub const CODE: u8 = 89;
pub const USER: u8 = 88;
pub const PASS: u8 = 87;
pub const REC: u8 = 86;

const SERVER: &str = "https://mig-love.mingprofiles.workers.dev";

/// The love server: your own (LoveUrl in settings.ini, see love/ in the repo), else the shared one.
fn server() -> String {
    reg::get_string("LoveUrl").map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| relay::valid(u)).unwrap_or_else(|| SERVER.into())
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// the other one did this (love::KISS…), with these words
    Got { what: u8, text: String },
    /// the other one came in; one of the two parted
    Joined,
    Left,
    /// something else about it changed
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// no account signed in
    Out,
    /// signed in, joined with no one
    Alone,
    /// an invitation was made, no one came yet
    Waiting,
    /// joined, but the server can not be reached now
    Away,
    Online,
}

pub fn status() -> Status {
    if user().is_none() {
        Status::Out
    } else if code().is_none() {
        Status::Alone
    } else if word("LoveMate").is_empty() {
        Status::Waiting
    } else if ONLINE.load(Ordering::Relaxed) {
        Status::Online
    } else {
        Status::Away
    }
}

pub fn joined() -> bool {
    matches!(status(), Status::Away | Status::Online)
}

/// What the other one is called here (always at the start of what is said).
pub fn mate() -> String {
    Some(love::text(love::NAME_B)).filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Your love", "Người ấy").into())
}

fn word(key: &str) -> String {
    reg::get_string(key).unwrap_or_default()
}

fn number(key: &str) -> u64 {
    word(key).parse().unwrap_or(0)
}

// ---------------------------------------------------------------- what is typed on the sheet

static TYPED: Mutex<[String; 4]> = Mutex::new([const { String::new() }; 4]);

pub fn is_field(which: u8) -> bool {
    (REC..=CODE).contains(&which)
}

pub fn typed(which: u8) -> String {
    TYPED.lock().unwrap()[(which - REC) as usize].clone()
}

pub fn type_in(which: u8, text: &str) {
    TYPED.lock().unwrap()[(which - REC) as usize] = text.trim().to_string();
}

/// The password stands there to be read: before an account is made with it, and a new one.
pub fn password_shown() -> bool {
    side() == ACCOUNT || side() == WIPE && user().is_none() || SURE.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 60)
}

/// The other sides of the sheet. The password is forgotten (signed out), or the account itself with
/// its recovery code and a new password (signed in); the code for the other one who forgot theirs.
pub const FRONT: u8 = 0;
pub const ACCOUNT: u8 = 1;
pub const HELP: u8 = 2;
/// ... and the love count about to be deleted.
pub const WIPE: u8 = 3;
static SIDE: AtomicU8 = AtomicU8::new(FRONT);

pub fn side() -> u8 {
    SIDE.load(Ordering::Relaxed)
}

pub fn turn(to: u8) {
    SIDE.store(to, Ordering::Relaxed);
    type_in(PASS, "");
    type_in(REC, "");
    WHY.lock().unwrap().clear();
}

static SURE: Mutex<Option<Instant>> = Mutex::new(None);
/// Something is being asked of the server; what came of the last one.
static BUSY: AtomicBool = AtomicBool::new(false);
static WHY: Mutex<String> = Mutex::new(String::new());

/// What to say under the buttons, and whether something is under way.
pub fn said() -> (bool, String) {
    (BUSY.load(Ordering::Relaxed), WHY.lock().unwrap().clone())
}

const OFFLINE: (&str, &str) = ("Could not connect. Try again in a moment.", "Không kết nối được. Lát nữa thử lại nhé.");

/// One thing at a time, away from the screen's thread; what went wrong is told on the sheet.
fn doing(f: impl FnOnce() -> Result<(), &'static str> + Send + 'static) {
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    WHY.lock().unwrap().clear();
    std::thread::spawn(move || {
        let why = f().err().unwrap_or_default();
        *WHY.lock().unwrap() = why.into();
        BUSY.store(false, Ordering::Relaxed);
        events::emit(Event::Love(News::Changed));
    });
}

/// What the button to copy gives: the invitation, or a code (with the name: that is forgotten too).
pub fn to_copy() -> Option<String> {
    let (what, user, code) = match side() {
        ACCOUNT => (tr("Recovery code", "Mã khôi phục"), user()?, recovery()?),
        HELP => help().map(|(user, code)| (tr("Code for a new password, good once", "Mã đặt lại mật khẩu, dùng một lần"), user, code))?,
        _ => return link(),
    };
    Some(format!("mig, {}: {user}. {what}: {code}", tr("love days. Account", "Ngày yêu. Tên đăng nhập")))
}

// ---------------------------------------------------------------- codes, keys, seals

/// The room's code: 32 hex digits, everything else comes from it. (One of 1.5.0, from before there
/// were accounts, says nothing here.)
fn code() -> Option<String> {
    user()?;
    Some(word("LoveCode")).filter(|c| is_hex(c, 32))
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The invitation: "https://server/#mig-1234abcd-…", until someone came.
pub fn link() -> Option<String> {
    let c = Some(word("LoveInv")).filter(|c| is_hex(c, 32) && status() == Status::Waiting)?;
    Some(format!("{}/#mig-{}-{}-{}-{}", server(), &c[..8], &c[8..16], &c[16..24], &c[24..]))
}

/// The code in an invitation pasted here, maybe with words around it.
fn read_code(typed: &str) -> Option<String> {
    let low = typed.to_lowercase();
    // (the last one: the server's own name begins like that)
    let from = low.rfind("mig-").map_or(0, |i| i + 4);
    let hex: String = low[from..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').filter(|c| *c != '-').collect();
    (hex.len() == 32).then_some(hex)
}

fn part(name: &str, secret: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, format!("mig love {name} {secret}").as_bytes(), &mut out) };
    out
}

/// What a code (the room's, an invitation's) is good for: where it is, the proof for the server,
/// the key.
struct Keys {
    room: String,
    proof: String,
    key: [u8; 32],
}

impl Keys {
    fn of(code: &str) -> Keys {
        Keys { room: hex(&part("room", code)[..12]), proof: hex(&part("owner", code)[..12]), key: part("key", code) }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn random<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(b)
}

/// AES-256-GCM over `data`, either way. What it is ("msg", "doc"…) is bound to it, so the server
/// can not pass one for another.
fn gcm(key: &[u8; 32], what: &str, nonce: &mut [u8], tag: &mut [u8], data: &[u8], seal: bool) -> Option<Vec<u8>> {
    let mut what = format!("mig love {what}").into_bytes();
    let mut out = vec![0u8; data.len()];
    let mut n = 0u32;
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut k, None, key, 0).ok().ok()?;
        let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: 1,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: nonce.len() as u32,
            pbAuthData: what.as_mut_ptr(),
            cbAuthData: what.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: tag.len() as u32,
            ..Default::default()
        };
        let info = Some(&info as *const _ as *const _);
        let done = if seal {
            BCryptEncrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
        } else {
            BCryptDecrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
        };
        let _ = BCryptDestroyKey(k);
        done.is_ok().then_some(out)
    }
}

fn seal(key: &[u8; 32], what: &str, v: &Value) -> Option<String> {
    seal_raw(key, what, v.to_string().as_bytes())
}

fn seal_raw(key: &[u8; 32], what: &str, data: &[u8]) -> Option<String> {
    let mut nonce = random::<12>()?;
    let mut tag = [0u8; 16];
    let body = gcm(key, what, &mut nonce, &mut tag, data, true)?;
    Some(hex(&nonce) + &hex(&tag) + &hex(&body))
}

fn unseal(key: &[u8; 32], what: &str, sealed: &str) -> Option<Value> {
    serde_json::from_slice(&unseal_raw(key, what, sealed)?).ok()
}

fn unseal_raw(key: &[u8; 32], what: &str, sealed: &str) -> Option<Vec<u8>> {
    let mut all = unhex(sealed)?;
    if all.len() < 28 {
        return None;
    }
    let (nonce, rest) = all.split_at_mut(12);
    let (tag, body) = rest.split_at_mut(16);
    gcm(key, what, nonce, tag, body, false)
}

// ---------------------------------------------------------------- the account

/// Who is signed in.
pub fn user() -> Option<String> {
    Some(word("LoveUser")).filter(|u| !u.is_empty() && is_hex(&word("LoveAuth"), 64) && is_hex(&word("LoveBox"), 64))
}

/// What a name and a password make: (where the account is, the proof, the key of its box). Slow on
/// purpose: a password can not be guessed by trying many.
fn account(user: &str, pass: &str) -> Option<(String, String, [u8; 32])> {
    let mut base = [0u8; 32];
    unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(pass.as_bytes()), Some(format!("mig love {user}").as_bytes()), 600_000, &mut base, 0) }.ok().ok()?;
    let base = hex(&base);
    Some((hex(&part("user", user)[..12]), hex(&part("auth", &base)), part("box", &base)))
}

/// One question to the server, over a line of its own.
fn ask(path: &str, q: &Value) -> Option<Value> {
    let ws = Arc::new(unsafe { relay::Ws::connect(&format!("{}{path}", server())) }?);
    let alive = Arc::new(AtomicBool::new(true));
    relay::watch(ws.clone(), alive.clone(), Arc::new(Mutex::new(Instant::now())), vec![], Duration::from_secs(15));
    let answer = ws.send(q.to_string().as_bytes(), false).then(|| ws.recv()).flatten().and_then(|a| serde_json::from_slice(&a).ok());
    alive.store(false, Ordering::Relaxed);
    ws.close();
    answer
}

/// The same as the one signed in here. (The password was changed on another device, or the account
/// deleted: signed out.)
fn ask_account(q: Value) -> Result<Value, &'static str> {
    let mut q = q;
    let auth = word("LoveAuth");
    q["auth"] = auth.as_str().into();
    let user = user().ok_or(bad())?;
    let a = ask(&format!("/a/{}", hex(&part("user", &user)[..12])), &q).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
    let over = match a["no"].as_str() {
        Some("pass") => Some(tr("The password was changed on another device. Sign in again.", "Mật khẩu đã đổi ở máy khác. Đăng nhập lại nhé.")),
        Some("name") => Some(tr("This account was deleted.", "Tài khoản này đã bị xoá.")),
        _ => None,
    };
    if let Some(why) = over.filter(|_| word("LoveAuth") == auth) {
        sign_out();
        if a["no"] == "name" {
            keep::put(&user, None);
        }
        *WHY.lock().unwrap() = why.into();
        events::emit(Event::Love(News::Changed));
        return Err(why);
    }
    Ok(a)
}

fn box_key() -> Option<[u8; 32]> {
    unhex(&word("LoveBox"))?.try_into().ok()
}

/// What the account's box is to hold, as this computer has it.
fn mine() -> Value {
    json!({ "me": word("LoveMe"), "code": word("LoveCode"), "inv": word("LoveInv"), "rec": rec(), "aid": word("LoveAid") })
}

/// The recovery code of who is signed in: in the sealed file, in settings.ini only when that could
/// not be written.
fn rec() -> String {
    user().and_then(|u| keep::get(&u)).unwrap_or_else(|| word("LoveRec"))
}

fn keep_rec(rec: &str) {
    let kept = user().is_some_and(|u| keep::put(&u, Some(rec)));
    reg::set_string("LoveRec", if kept { "" } else { rec });
}

/// ...in fours.
pub fn recovery() -> Option<String> {
    fours(&rec())
}

/// Forgotten, the code not typed: this computer has it.
pub fn code_here() -> Option<String> {
    keep::get(&typed(USER).to_lowercase()).filter(|_| typed(REC).is_empty())
}

fn fours(code: &str) -> Option<String> {
    let code = read_rec(code)?;
    Some((0..20).step_by(4).map(|i| &code[i..i + 4]).collect::<Vec<_>>().join(" "))
}

/// The other one's account and the code they can set a new password with, as they left it here.
pub fn help() -> Option<(String, String)> {
    let all = word("LoveHelp");
    let (user, code) = all.split_once(' ').filter(|_| joined())?;
    Some((user.to_string(), fours(code)?))
}

/// Twenty digits: easy to read out and to type on any keyboard, and far too many to guess.
fn new_rec() -> Option<String> {
    Some(format!("{:020}", u128::from_be_bytes(random::<16>()?) % 10u128.pow(20)))
}

/// The code as typed or pasted, maybe with the words it was copied with.
fn read_rec(typed: &str) -> Option<String> {
    let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
    (digits.len() >= 20).then(|| digits[digits.len() - 20..].to_string())
}

/// What a password and a recovery code are to the server ("set"), and the password's own proof and
/// key for this computer.
fn locks(user: &str, pass: &str, rec: &str) -> Option<(Value, String, [u8; 32])> {
    let ((_, auth, key), (_, proof, rec_key)) = (account(user, pass)?, account(user, rec)?);
    Some((json!({ "auth": auth, "rec": proof, "key": seal(&rec_key, "key", &hex(&key).into())? }), auth, key))
}

/// What the account remembers now (another device may have joined meanwhile).
fn recall() -> Result<Value, &'static str> {
    let a = ask_account(json!({}))?;
    reg::set_string("LoveBoxV", &a["v"].as_u64().unwrap_or(0).to_string());
    box_key().and_then(|k| unseal(&k, "box", a["box"].as_str()?)).ok_or(tr("The account did not answer as it should", "Tài khoản không phản hồi đúng"))
}

/// What is kept in the account is worked out and sent by one at a time.
static TURN: Mutex<()> = Mutex::new(());

/// Let the account remember who it is joined with; what can not be told now is told later.
fn tell() {
    let _turn = TURN.lock().unwrap();
    reg::set_bool("LoveLate", true);
    for _ in 0..3 {
        let Some(sealed) = box_key().and_then(|k| seal(&k, "box", &mine())) else { return };
        let mut q = json!({ "v": number("LoveBoxV"), "box": sealed });
        // (joined with no one, or no code made yet: one from before is over)
        if word("LoveAid").is_empty() {
            q["aid"] = Value::Null;
        }
        let Ok(a) = ask_account(q) else { return };
        if let Some(v) = a["v"].as_u64() {
            reg::set_string("LoveBoxV", &v.to_string());
        }
        // ("old": another device kept something first; again, after it)
        if a["no"] != "old" {
            reg::set_bool("LoveLate", a["no"].is_string());
            return;
        }
    }
}

/// Leave a way back with the other one: a code for them, its lock at the server. Made once for the
/// two (on whichever device comes first), and again after it was used or the password changed.
fn leave_help() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        if make_help().is_some() {
            dirty(AID);
        }
        BUSY.store(false, Ordering::Relaxed);
    });
}

fn make_help() -> Option<()> {
    let _turn = TURN.lock().unwrap();
    for _ in 0..3 {
        let (user, code, kept) = (user()?, code()?, recall().ok()?);
        if kept["code"] != code.as_str() {
            return None;
        }
        if let Some(aid) = kept["aid"].as_str().and_then(read_rec) {
            reg::set_string("LoveAid", &aid);
            return Some(());
        }
        let aid = new_rec()?;
        let (_, proof, key) = account(&user, &aid)?;
        // (only what the other one knows already: which room, and who of the two)
        let lock = json!({ "rec": proof, "key": seal(&key, "aid", &json!({ "me": word("LoveMe"), "code": code }))? });
        let mut all = mine();
        all["aid"] = aid.as_str().into();
        let a = ask_account(json!({ "v": number("LoveBoxV"), "box": seal(&box_key()?, "box", &all)?, "aid": lock })).ok()?;
        if a["no"].is_null() && self::code().as_ref() == Some(&code) {
            reg::set_string("LoveBoxV", &a["v"].to_string());
            reg::set_string("LoveAid", &aid);
            return Some(());
        }
    }
    None
}

/// What the main button of the sheet does, or Enter in the password: sign in, or set the new one.
pub fn enter() {
    if side() == WIPE {
        return wipe();
    }
    match (user(), side() == ACCOUNT) {
        (None, false) => sign(false),
        (None, true) => reset(),
        (Some(user), _) => change(user),
    }
}

fn bad() -> &'static str {
    tr("That did not work", "Không được rồi")
}

/// What is wrong with the name or the password typed, told on the sheet.
fn unfit(user: &str, pass: &str) -> bool {
    let w = if !(3..=24).contains(&user.len()) || !user.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)) {
        tr("The name: 3 to 24 letters or digits, no accents or spaces", "Tên đăng nhập: 3 đến 24 chữ hoặc số, không dấu, không cách")
    } else if !(8..=100).contains(&pass.len()) || !pass.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        tr("The password: at least 8 characters, no accents", "Mật khẩu: ít nhất 8 ký tự, không dấu")
    } else {
        return false;
    };
    *WHY.lock().unwrap() = w.into();
    true
}

fn refused(a: &Value) -> Result<(), &'static str> {
    Err(match a["no"].as_str() {
        None => return Ok(()),
        Some("taken") => tr("That name is taken. Sign in if it is yours.", "Tên này đã có người dùng. Nếu là của bạn thì bấm Đăng nhập."),
        Some("name") => tr("No account has that name", "Chưa có tài khoản tên này"),
        Some("pass") if side() == ACCOUNT => tr("Wrong code, or it was used already", "Mã không đúng, hoặc đã dùng rồi"),
        Some("pass") => tr("Wrong password", "Sai mật khẩu"),
        Some("wait") => tr("Too many tries. Wait a minute.", "Thử sai nhiều quá. Đợi một phút nhé."),
        Some(_) => bad(),
    })
}

/// Signed in on this computer from now on.
fn remember(user: &str, auth: &str, key: &[u8; 32], v: &Value) {
    for (k, v) in [("LoveUser", user), ("LoveAuth", auth), ("LoveBox", &hex(key)), ("LoveBoxV", &v.to_string())] {
        reg::set_string(k, v);
    }
    *SURE.lock().unwrap() = None;
}

/// Sign in with what is typed, or make an account of it (the second press, once the password was
/// there to be read). A new one shows its recovery code first.
pub fn sign(make: bool) {
    let (user, pass) = (typed(USER).to_lowercase(), typed(PASS));
    if unfit(&user, &pass) {
        return;
    }
    if make && !password_shown() {
        *SURE.lock().unwrap() = Some(Instant::now());
        *WHY.lock().unwrap() = tr("Is the password as you want it? Click again to make the account.", "Xem lại mật khẩu đã đúng ý chưa, rồi bấm lần nữa để tạo.").into();
        return;
    }
    doing(move || {
        let (id, auth, key) = account(&user, &pass).ok_or(bad())?;
        let mut q = json!({ "auth": auth });
        if make {
            let rec = new_rec().ok_or(bad())?;
            q = locks(&user, &pass, &rec).ok_or(bad())?.0;
            q["make"] = 1.into();
            q["box"] = seal(&key, "box", &json!({ "me": hex(&random::<8>().ok_or(bad())?), "code": "", "inv": "", "rec": rec })).ok_or(bad())?.into();
        }
        let a = ask(&format!("/a/{id}"), &q).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
        refused(&a)?;
        let kept = a["box"].as_str().and_then(|b| unseal(&key, "box", b)).ok_or(bad())?;
        remember(&user, &auth, &key, &a["v"]);
        turn(if make { ACCOUNT } else { FRONT });
        begin(&kept);
        Ok(())
    });
}

/// The password is forgotten: a new one, with the recovery code (which stays as it is), or with the
/// code the other one of the two gave (then there is a new recovery code, and it is shown).
fn reset() {
    let (user, pass) = (typed(USER).to_lowercase(), typed(PASS));
    let Some(rec) = read_rec(&code_here().unwrap_or_else(|| typed(REC))) else {
        *WHY.lock().unwrap() = tr("The code has 20 digits", "Mã có 20 chữ số").into();
        return;
    };
    if unfit(&user, &pass) {
        return;
    }
    doing(move || {
        let (id, proof, rec_key) = account(&user, &rec).ok_or(bad())?;
        let at = format!("/a/{id}");
        let a = ask(&at, &json!({ "rec": proof })).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
        refused(&a)?;
        let helped = a["aid"].as_str();
        let mut kept = match helped {
            Some(aid) => unseal(&rec_key, "aid", aid),
            None => {
                let old: Option<[u8; 32]> = a["key"].as_str().and_then(|k| unseal(&rec_key, "key", k)).and_then(|k| unhex(k.as_str()?)?.try_into().ok());
                old.and_then(|k| unseal(&k, "box", a["box"].as_str()?))
            }
        }.filter(Value::is_object).ok_or(bad())?;
        let rec = if helped.is_some() { new_rec().ok_or(bad())? } else { rec };
        kept["rec"] = rec.as_str().into();
        kept["aid"] = "".into();
        let (set, auth, key) = locks(&user, &pass, &rec).ok_or(bad())?;
        let b = ask(&at, &json!({ "rec": proof, "v": a["v"], "box": seal(&key, "box", &kept).ok_or(bad())?, "set": set })).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
        refused(&b)?;
        remember(&user, &auth, &key, &b["v"]);
        turn(if helped.is_some() { ACCOUNT } else { FRONT });
        begin(&kept);
        Ok(())
    });
}

/// Another password, and another recovery code with it (who knew the old one is out too). The old
/// password is not asked for: this is a way back for who forgot it.
fn change(user: String) {
    let pass = typed(PASS);
    if unfit(&user, &pass) {
        return;
    }
    doing(move || {
        let _turn = TURN.lock().unwrap();
        let mut kept = recall()?;
        let rec = new_rec().ok_or(bad())?;
        kept["rec"] = rec.as_str().into();
        kept["aid"] = "".into();
        let (set, auth, key) = locks(&user, &pass, &rec).ok_or(bad())?;
        let a = ask_account(json!({ "v": number("LoveBoxV"), "box": seal(&key, "box", &kept).ok_or(bad())?, "set": set }))?;
        refused(&a)?;
        remember(&user, &auth, &key, &a["v"]);
        keep_rec(&rec);
        reg::set_string("LoveAid", "");
        type_in(PASS, "");
        if joined() {
            leave_help();
        }
        // (not a mistake, but the place where it is read)
        Err(tr("Changed. The recovery code is a new one too: keep it. Your other devices sign in again.", "Đã đổi. Mã khôi phục cũng là mã mới, nhớ lưu lại. Các máy khác của bạn phải đăng nhập lại."))
    });
}

/// The same on someone else's computer: the recovery code does not stay there.
pub fn sign_out_wholly() {
    let Some(user) = user() else { return };
    sign_out();
    if !keep::put(&user, None) {
        *WHY.lock().unwrap() = tr("Signed out, but the code could not be removed from this computer.", "Đã đăng xuất, nhưng chưa xoá được mã khỏi máy này.").into();
    }
}

/// This computer forgets the account; it stays, and so does who it is joined with. (The recovery
/// code stays in its sealed file.)
pub fn sign_out() {
    stop();
    forget();
    for k in ["LoveUser", "LoveAuth", "LoveBox", "LoveBoxV", "LoveRec", "LoveLate", "LoveMe"] {
        reg::set_string(k, "");
    }
    turn(FRONT);
}

/// The account itself, for good: the other one is told first, as when parting. The days stay on
/// this computer.
pub fn erase() {
    doing(|| {
        // (maybe joined on another device meanwhile)
        if let Some(code) = recall()?["code"].as_str().filter(|c| is_hex(c, 32)) {
            close(code)?;
        }
        let _turn = TURN.lock().unwrap();
        let a = ask_account(json!({ "gone": 1 }))?;
        refused(&a)?;
        if a["gone"] != 1 {
            return Err(bad());
        }
        sign_out_wholly();
        // (not a mistake, but the place where it is read)
        Err(tr("The account is deleted.", "Đã xoá tài khoản."))
    });
}

/// The love count goes from this computer, after the account's password; without an account there
/// is none, and a word is typed. The two are parted first: the other one keeps their days.
fn wipe() {
    let pass = typed(PASS);
    let gone = || tr("Deleted.", "Đã xoá đếm ngày yêu.");
    let Some(user) = user() else {
        let yes = ["XOA", "XOÁ", "XÓA", "DELETE"].contains(&pass.to_uppercase().as_str());
        if yes {
            type_in(PASS, "");
            love::wipe();
            events::emit(Event::Love(News::Changed));
        }
        *WHY.lock().unwrap() = if yes { gone() } else { tr("Type DELETE to go on", "Gõ chữ XOA rồi bấm Xoá hẳn") }.into();
        return;
    };
    if pass.is_empty() {
        *WHY.lock().unwrap() = tr("Type the password first", "Nhập mật khẩu trước đã").into();
        return;
    }
    doing(move || {
        if account(&user, &pass).ok_or(bad())?.1 != word("LoveAuth") {
            return Err(tr("Wrong password", "Sai mật khẩu"));
        }
        type_in(PASS, "");
        if let Some(code) = code() {
            close(&code)?;
        }
        love::wipe();
        // (not a mistake, but the place where it is read)
        Err(gone())
    });
}

// ---------------------------------------------------------------- joining and leaving

/// Joined as the account says (or not at all).
fn begin(kept: &Value) {
    stop();
    forget();
    if let Some(rec) = kept["rec"].as_str().and_then(read_rec) {
        keep_rec(&rec);
    }
    reg::set_string("LoveAid", &kept["aid"].as_str().and_then(read_rec).unwrap_or_default());
    for (key, field, len) in [("LoveMe", "me", 16), ("LoveCode", "code", 32), ("LoveInv", "inv", 32)] {
        reg::set_string(key, kept[field].as_str().filter(|s| is_hex(s, len)).unwrap_or_default());
    }
    reg::set_string("LoveDirty", &FIRST.to_string());
    start();
}

fn pair(code: &str, inv: &str) {
    let mut kept = mine();
    kept["code"] = code.into();
    kept["inv"] = inv.into();
    begin(&kept);
    tell();
}

/// Make an invitation; the room waits from now on.
pub fn invite() {
    doing(|| {
        // (joined on another device already)
        let kept = recall()?;
        if kept["code"] != "" {
            begin(&kept);
            return Ok(());
        }
        let bad = tr("That did not work", "Không được rồi");
        let (inv, code) = (hex(&random::<16>().ok_or(bad)?), hex(&random::<16>().ok_or(bad)?));
        let k = Keys::of(&inv);
        let sealed = seal(&k.key, "invite", &json!({ "code": code })).ok_or(bad)?;
        let a = ask(&format!("/i/{}", k.room), &json!({ "put": sealed })).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
        if a["ok"] != 1 {
            return Err(bad);
        }
        pair(&code, &inv);
        Ok(())
    });
}

/// Take the other's invitation, as pasted.
pub fn join() {
    let text = typed(CODE);
    if text.is_empty() {
        return;
    }
    doing(move || {
        let inv = read_code(&text).ok_or(tr("That is not an invitation from mig", "Đây không phải link mời của mig"))?;
        let kept = recall()?;
        if kept["code"] != "" {
            begin(&kept);
            return Ok(());
        }
        let k = Keys::of(&inv);
        let by = hex(&part("user", &user().unwrap_or_default())[..12]);
        let a = ask(&format!("/i/{}", k.room), &json!({ "take": by })).ok_or(tr(OFFLINE.0, OFFLINE.1))?;
        let code = a["m"].as_str().and_then(|m| unseal(&k.key, "invite", m)).and_then(|v| Some(v["code"].as_str()?.to_string()));
        let code = code.filter(|c| is_hex(c, 32)).ok_or(tr("This invitation was used already or is over a week old", "Link mời này đã dùng rồi hoặc quá một tuần"))?;
        type_in(CODE, "");
        pair(&code, "");
        Ok(())
    });
}

/// Alone again, both of them. The days stay on this computer.
pub fn leave() {
    let Some(code) = code() else { return };
    doing(move || close(&code));
}

fn close(code: &str) -> Result<(), &'static str> {
    let k = Keys::of(code);
    let ws = unsafe { relay::Ws::connect(&format!("{}/l/{}?t={}&after={}", server(), k.room, k.proof, number("LoveAfter"))) };
    let ws = ws.ok_or(tr(OFFLINE.0, OFFLINE.1))?;
    ws.send(br#"{"end":1}"#, false);
    std::thread::sleep(Duration::from_millis(400));
    ended(code);
    Ok(())
}

/// The room is closed: this computer forgets it, and so does the account.
fn ended(code: &str) {
    if word("LoveCode") != code {
        return;
    }
    stop();
    forget();
    match recall() {
        Ok(kept) if kept["code"] == code => tell(),
        // (joined with someone new on another device)
        Ok(kept) if kept["code"] != "" => begin(&kept),
        Ok(_) => {}
        // (signed out by that answer: nothing left to tell)
        Err(_) if user().is_none() => {}
        Err(_) => reg::set_bool("LoveLate", true),
    }
}

fn forget() {
    for k in ["LoveCode", "LoveInv", "LoveMate", "LoveMateName", "LoveAid", "LoveHelp", "LoveOut", "LoveAfter", "LoveDirty", "LoveMood", "LoveMateMood", "LoveLog"] {
        reg::set_string(k, "");
    }
    *DOC.lock().unwrap() = None;
    PICS.lock().unwrap().clear();
    love_pic::forget();
}

// ---------------------------------------------------------------- the line

static RUN: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static ONLINE: AtomicBool = AtomicBool::new(false);
/// To the room, while the line is up: its key, the writer.
static LINE: Mutex<Option<([u8; 32], Sender<String>)>> = Mutex::new(None);
/// Set to try the server at once.
static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// mig begins: the line to the room, if there is one.
pub fn resume() {
    // (up to 1.6.0 the code stood in settings.ini, there to be read)
    if let Some(rec) = read_rec(&word("LoveRec")).filter(|_| user().is_some()) {
        keep_rec(&rec);
    }
    if user().is_some() && reg::get_bool("LoveLate", false) {
        std::thread::spawn(tell);
    }
    start();
    look();
}

fn start() {
    let Some(code) = code() else { return };
    let mut run = RUN.lock().unwrap();
    if run.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *run = Some(stop.clone());
    std::thread::spawn(move || {
        let keys = Keys::of(&code);
        let mut failures = 0;
        while !stop.load(Ordering::Relaxed) {
            let target = format!("{}/l/{}?t={}&after={}", server(), keys.room, keys.proof, number("LoveAfter"));
            if let Some(ws) = unsafe { relay::Ws::connect(&target) } {
                let opened = Instant::now();
                if talk(Arc::new(ws), &keys.key, &stop) {
                    ended(&code);
                    events::emit(Event::Love(News::Left));
                    return;
                }
                if opened.elapsed() >= Duration::from_secs(10) {
                    failures = 0;
                }
            }
            nap(pause(failures), &stop);
            failures += 1;
        }
    });
}

/// Seconds until the next try.
fn pause(failures: u32) -> u64 {
    (2u64 << failures.min(6)).min(120)
}

fn nap(secs: u64, stop: &AtomicBool) {
    let (flag, bell) = &WAKE;
    let mut woken = flag.lock().unwrap();
    *woken = false;
    let end = Instant::now() + Duration::from_secs(secs);
    while !*woken && !stop.load(Ordering::Relaxed) {
        let Some(left) = end.checked_duration_since(Instant::now()) else { break };
        woken = bell.wait_timeout(woken, left).unwrap().0;
    }
}

/// Try the server now instead of later (something is to be sent, the page was opened).
pub fn wake() {
    wake_up();
    look();
}

/// Another device of this account may have joined meanwhile, or changed the password.
fn look() {
    if user().is_some() {
        doing(|| {
            let kept = recall()?;
            if kept["code"] != "" && status() == Status::Alone {
                begin(&kept);
            }
            Ok(())
        });
    }
}

fn stop() {
    if let Some(r) = RUN.lock().unwrap().take() {
        r.store(true, Ordering::Relaxed);
    }
    *LINE.lock().unwrap() = None;
    ONLINE.store(false, Ordering::Relaxed);
    wake_up();
}

fn wake_up() {
    *WAKE.0.lock().unwrap() = true;
    WAKE.1.notify_all();
}

/// One connection, until it is over. True: the room is closed for good.
fn talk(ws: Arc<relay::Ws>, key: &[u8; 32], stop: &Arc<AtomicBool>) -> bool {
    let alive = Arc::new(AtomicBool::new(true));
    let last = Arc::new(Mutex::new(Instant::now()));
    relay::watch(ws.clone(), alive.clone(), last.clone(), vec![stop.clone()], relay::STALE_AFTER);
    let (tx, rx) = channel::<String>();
    {
        let (ws, alive) = (ws.clone(), alive.clone());
        std::thread::spawn(move || {
            while alive.load(Ordering::Relaxed) {
                let sent = match rx.recv_timeout(relay::PING) {
                    Ok(t) => ws.send(t.as_bytes(), false),
                    Err(RecvTimeoutError::Timeout) => ws.send(b"ping", false),
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if !sent {
                    ws.close();
                    break;
                }
            }
        });
    }
    let mut over = false;
    while let Some(msg) = ws.recv() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        *last.lock().unwrap() = Instant::now();
        let Ok(o) = serde_json::from_slice::<Value>(&msg) else { continue };
        if o["end"] == 1 {
            over = true;
            break;
        }
        let hello = o["old"].is_array() && o["v"].is_u64();
        if hello {
            TAKES.store(o["pics"].is_u64(), Ordering::Relaxed);
            *LINE.lock().unwrap() = Some((*key, tx.clone()));
        }
        if let Some(n) = o["n"].as_u64() {
            let gone = tr("This picture is not kept any more (the last 20 are)", "Ảnh này cũ rồi, máy chủ chỉ giữ 20 ảnh mới nhất");
            love_pic::arrived(n, o["p"].as_str().and_then(|p| unseal_raw(key, "pic", p)), gone);
        }
        if let Some(old) = o["old"].as_array() {
            heard(key, old, hello && number("LoveDirty") & FIRST != 0);
        }
        if let Some(v) = o["v"].as_u64() {
            settle(key, o["d"].as_str(), v);
        }
        if hello {
            ONLINE.store(true, Ordering::Relaxed);
            // what was sent while the line was down
            waiting().iter().for_each(post);
            events::emit(Event::Love(News::Changed));
        }
    }
    alive.store(false, Ordering::Relaxed);
    ws.close();
    // (a newer connection may be in its place already)
    if !stop.load(Ordering::Relaxed) {
        *LINE.lock().unwrap() = None;
        if ONLINE.swap(false, Ordering::Relaxed) {
            events::emit(Event::Love(News::Changed));
        }
    }
    over
}

fn say(v: &Value) {
    if let Some((_, tx)) = &*LINE.lock().unwrap() {
        let _ = tx.send(v.to_string());
    }
}

/// Words from elsewhere: as short as they should be, on one line.
fn clean(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string()
}

// ---------------------------------------------------------------- kisses and words

const MAX_WAITING: usize = 50;
/// This server takes pictures.
static TAKES: AtomicBool = AtomicBool::new(false);
/// The pictures of what waits, by the message's id. (Not kept: they only go while the line is up.)
static PICS: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

/// What the server has not got yet.
fn waiting() -> Vec<Value> {
    reg::get_string("LoveOut").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn keep(all: &[Value]) {
    reg::set_string("LoveOut", &if all.is_empty() { String::new() } else { json!(all).to_string() });
}

/// [number, id, kiss] each. `quiet`: from before this computer joined.
fn heard(key: &[u8; 32], old: &[Value], quiet: bool) {
    for o in old {
        let Some(n) = o[0].as_u64().filter(|n| *n > number("LoveAfter")) else { continue };
        reg::set_string("LoveAfter", &n.to_string());
        let all = waiting();
        if all.iter().any(|w| w["i"] == o[1]) {
            settled_with(&o[1]);
        }
        let Some(v) = o[2].as_str().and_then(|m| unseal(key, "msg", m)) else { continue };
        let me = v["by"] == word("LoveMe").as_str();
        let Some(what) = v["w"].as_u64().filter(|w| *w <= love::IDEA as u64) else { continue };
        // (by the other one's clock: not if it is far off)
        let now = crate::ai::unix_now();
        let at = v["at"].as_i64().map(|ms| ms / 1000).filter(|at| (now - 400 * 86400..now + 86400).contains(at)).unwrap_or(now);
        let (what, text) = if v["pic"] == 1 { (love::PIC, n.to_string()) } else { (what as u8, clean(&v["x"], 200)) };
        love::log(love::Said { me, what, n: 1, at, text: text.clone() });
        // (from another device of one's own: nothing to be told of)
        if !quiet && !me {
            if what >= love::WORDS {
                love::UNREAD.store(true, Ordering::Relaxed);
            }
            // (here before it is looked at)
            if what == love::PIC {
                fetch(n);
            }
            events::emit(Event::Love(News::Got { what, text }));
        }
    }
}

/// That one does not wait any more.
fn settled_with(id: &Value) {
    keep(&waiting().into_iter().filter(|w| w["i"] != *id).collect::<Vec<_>>());
    PICS.lock().unwrap().retain(|p| *id != p.0.as_str());
}

fn post(w: &Value) {
    let Some(key) = LINE.lock().unwrap().as_ref().map(|l| l.0) else { return };
    let Some(m) = seal(&key, "msg", &w["m"]) else { return };
    let mut all = json!({ "i": w["i"], "m": m });
    if w["m"]["pic"] == 1 {
        let jpg = PICS.lock().unwrap().iter().find(|p| w["i"] == p.0.as_str()).map(|p| p.1.clone());
        // (mig was closed before it went)
        let Some(p) = jpg.filter(|_| TAKES.load(Ordering::Relaxed)).and_then(|j| seal_raw(&key, "pic", &j)) else { return settled_with(&w["i"]) };
        all["p"] = p.into();
    }
    say(&all);
}

/// Ask for the picture of message `n` (love_pic::arrived gets it). False: the line is down.
pub fn fetch(n: u64) -> bool {
    let up = LINE.lock().unwrap().is_some();
    say(&json!({ "get": n }));
    up
}

/// A picture (a JPEG, small enough), only while the line is up.
pub fn send_pic(jpg: Vec<u8>) -> Result<(), &'static str> {
    if status() != Status::Online {
        return Err(tr(OFFLINE.0, OFFLINE.1));
    }
    if !TAKES.load(Ordering::Relaxed) {
        return Err(tr("The love server does not take pictures yet", "Máy chủ Ngày yêu chưa nhận ảnh"));
    }
    put(love::WORDS, love::pic_words(), Some(jpg));
    Ok(())
}

/// A kiss, a hug, words: to the room now, or once the line is up again.
pub fn send(what: u8, text: &str) {
    if joined() {
        put(what, text, None);
    }
}

fn put(what: u8, text: &str, jpg: Option<Vec<u8>>) {
    let Some(id) = random::<6>() else { return };
    let mut w = json!({ "i": hex(&id), "m": { "by": word("LoveMe"), "w": what, "x": text, "at": unix_ms() } });
    if let Some(jpg) = jpg {
        w["m"]["pic"] = 1.into();
        PICS.lock().unwrap().push((hex(&id), jpg));
    }
    let mut all = waiting();
    if all.len() >= MAX_WAITING {
        all.remove(0);
    }
    all.push(w.clone());
    keep(&all);
    post(&w);
    if status() == Status::Away {
        wake();
    }
}

/// The song that plays here, once its video is found.
pub fn send_song(words: String) {
    std::thread::spawn(move || send(love::WORDS, &love::with_video(words)));
}

// ---------------------------------------------------------------- the same day on both

/// LoveDirty: the day or the days, the name are changed here and not in the room yet; not in step
/// with the room at all yet; there is a new way back to leave with the other one; the mood.
const DAYS: u64 = 1;
const NAME: u64 = 2;
const FIRST: u64 = 4;
const AID: u64 = 8;
const MOOD: u64 = 16;
/// The room's text as it came last, and its version.
static DOC: Mutex<Option<(Option<String>, u64)>> = Mutex::new(None);

/// What this computer has of it.
struct Mine {
    me: String,
    name: String,
    since: String,
    one: bool,
    bond: String,
    /// what they call each other, as this one says it
    call: String,
    days: String,
    /// the account's name and the code for it, for the other one to give back
    help: String,
    mood: String,
}

/// The room's text with what was changed here put in.
fn put_in(was: &Value, mine: &Mine, dirty: u64) -> Value {
    let mut next = if was.is_object() { was.clone() } else { json!({}) };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    if dirty & FIRST != 0 {
        if text(&next["since"]).is_empty() {
            next["since"] = mine.since.as_str().into();
            next["one"] = mine.one.into();
        }
        next["days"] = love::both_days(&text(&next["days"]), &mine.days).into();
        // (one of the two said so)
        if !mine.bond.is_empty() {
            next["bond"] = mine.bond.as_str().into();
        }

    } else if dirty & DAYS != 0 {
        next["since"] = mine.since.as_str().into();
        next["one"] = mine.one.into();
        next["bond"] = mine.bond.as_str().into();
        next["days"] = mine.days.as_str().into();
    }
    // (none chosen: as it is in the room)
    if dirty & (FIRST | DAYS) != 0 && !mine.call.is_empty() {
        next["call"] = format!("{}\t{}", mine.me, mine.call).into();
    }
    if !next["names"].is_object() {
        next["names"] = json!({});
    }
    if dirty & NAME != 0 || text(&next["names"][&mine.me]).is_empty() {
        next["names"][&mine.me] = mine.name.as_str().into();
    }
    if !mine.help.is_empty() && (dirty & AID != 0 || text(&next["help"][&mine.me]).is_empty()) {
        if !next["help"].is_object() {
            next["help"] = json!({});
        }
        next["help"][&mine.me] = mine.help.as_str().into();
    }
    if dirty & MOOD != 0 {
        if !next["mood"].is_object() {
            next["mood"] = json!({});
        }
        next["mood"][&mine.me] = mine.mood.as_str().into();
    }
    next
}

/// How one of the two feels today (love::MOODS, from 1): "4 1798218000000" is kept, with the time
/// (Unix, ms) it is over. Nothing while the two are not joined.
pub fn mood(second: bool) -> Option<u8> {
    let kept = word(if second { "LoveMateMood" } else { "LoveMood" });
    let (mood, until) = kept.split_once(' ')?;
    let mood = mood.parse().ok().filter(|m| love::mood_name(*m).is_some())?;
    (unix_ms() < until.parse().ok()? && joined()).then_some(mood)
}

/// One's own mood, for the other one to see beside the name (0: none).
pub fn set_mood(mood: u8) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let midnight = 86_400 - (t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64);
    // (today's; chosen late in the evening, a few hours at least)
    reg::set_string("LoveMood", &format!("{mood} {}", unix_ms() + midnight.max(6 * 3600) * 1000));
    dirty(MOOD);
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn settle(key: &[u8; 32], d: Option<&str>, v: u64) {
    let was = match d {
        Some(d) => match unseal(key, "doc", d) {
            Some(was) => was,
            None => return,
        },
        None => json!({}),
    };
    *DOC.lock().unwrap() = Some((d.map(str::to_string), v));
    let dirty = number("LoveDirty");
    let mine = Mine {
        me: word("LoveMe"),
        name: Some(love::text(love::NAME_A)).filter(|n| !n.is_empty()).unwrap_or_else(|| word("LoveUser")),
        since: love::text(love::SINCE_LOVE),
        one: love::from_one(),
        bond: word("LoveBond"),
        call: word("LoveCall"),
        days: word("LoveDays"),
        help: Some(word("LoveAid")).filter(|c| !c.is_empty()).map(|c| format!("{} {c}", word("LoveUser"))).unwrap_or_default(),
        mood: word("LoveMood"),
    };
    let next = put_in(&was, &mine, dirty);
    let _ = love::keep(love::SINCE_LOVE, &clean(&next["since"], 10));
    reg::set_bool("LoveFromOne", next["one"].as_bool().unwrap_or(true));
    reg::set_string("LoveBond", &clean(&next["bond"], love::MAX_BOND));
    // (said by the other one: the other way round here)
    if let [by, me, you] = next["call"].as_str().unwrap_or_default().split('\t').collect::<Vec<_>>()[..] {
        if by == mine.me { love::set_call(me, you) } else { love::set_call_from(me, you) }
    }
    love::take_days(next["days"].as_str().unwrap_or_default());
    let _ = love::keep(love::NAME_A, &clean(&next["names"][&mine.me], 24));
    reg::set_string("LoveMood", &clean(&next["mood"][&mine.me], 24));
    // the other one
    let other = next["names"].as_object().and_then(|n| n.iter().find(|(id, _)| **id != mine.me)).map(|(id, name)| (id.clone(), clean(name, 24)));
    let mut news = News::Changed;
    if let Some((id, name)) = other {
        let here = love::text(love::NAME_B);
        // (a pet name given here stays)
        if !name.is_empty() && (here.is_empty() || here == word("LoveMateName")) {
            let _ = love::keep(love::NAME_B, &name);
        }
        reg::set_string("LoveMateName", &name);
        if word("LoveMate").is_empty() {
            news = News::Joined;
            // (the invitation did its work)
            if !word("LoveInv").is_empty() {
                reg::set_string("LoveInv", "");
                std::thread::spawn(tell);
            }
        }
        reg::set_string("LoveHelp", &clean(&next["help"][&id], 60));
        reg::set_string("LoveMateMood", &clean(&next["mood"][&id], 24));
        reg::set_string("LoveMate", &id);
        // (none made yet, or another device made a newer one)
        if mine.help.is_empty() || next["help"][&mine.me] != mine.help.as_str() {
            leave_help();
        }
    }
    // (asked back until the room has it)
    if next == was {
        reg::set_string("LoveDirty", "");
    } else if let Some(d) = seal(key, "doc", &next) {
        say(&json!({ "d": d, "v": v }));
    }
    events::emit(Event::Love(news));
}

/// Something on the page changed here: it goes to the room. `shared`: the day or the days.
pub fn changed(shared: bool) {
    if code().is_none() {
        return;
    }
    dirty(if shared { DAYS } else { NAME });
}

fn dirty(bit: u64) {
    reg::set_string("LoveDirty", &(number("LoveDirty") | bit).to_string());
    let (key, doc) = (LINE.lock().unwrap().as_ref().map(|l| l.0), DOC.lock().unwrap().clone());
    if let (Some(key), Some((d, v))) = (key, doc) {
        settle(&key, d.as_deref(), v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = include_str!("../love/src/page.html");

    #[test]
    fn a_code_and_what_is_sealed_with_it() {
        let c = "00112233445566778899aabbccddeeff";
        for typed in ["mig-00112233-44556677-8899aabb-ccddeeff", " dán link này nhé: https://mig-love.example.dev/#MIG-00112233-44556677-8899AABB-CCDDEEFF nha", c] {
            assert_eq!(read_code(typed).as_deref(), Some(c), "{typed}");
        }
        for bad in ["", "mig-", "mig-00112233", "hello", "mig-00112233-44556677-8899aabb-ccddeeff00", "https://mig-love.example.dev/"] {
            assert_eq!(read_code(bad), None, "{bad}");
        }
        let k = Keys::of(c);
        assert!(k.room.len() == 24 && k.proof.len() == 24 && k.room != k.proof && Keys::of("ff").key != k.key);
        let hug = json!({ "w": 2, "x": "ôm 🤗" });
        let s = seal(&k.key, "msg", &hug).unwrap();
        assert_eq!(unseal(&k.key, "msg", &s), Some(hug.clone()));
        assert_ne!(seal(&k.key, "msg", &hug).unwrap(), s, "never the same twice");
        // passed for something else, changed on the way, another key, cut short
        assert_eq!(unseal(&k.key, "doc", &s), None);
        let mut bent = s.clone().into_bytes();
        *bent.last_mut().unwrap() ^= 1;
        assert_eq!(unseal(&k.key, "msg", std::str::from_utf8(&bent).unwrap()), None);
        assert_eq!(unseal(&Keys::of("ff").key, "msg", &s), None);
        for cut in ["", "00", "zz", "ộ", &s[..40]] {
            assert_eq!(unseal(&k.key, "msg", cut), None);
        }
    }

    /// (worked out apart from this code, the way page.html does)
    #[test]
    fn the_same_account_on_a_phone() {
        let (id, auth, key) = account("minh.le", "mat khau 123").unwrap();
        assert_eq!(id, "03c3ee567752613544ee0fa0");
        assert_eq!(auth, "74bf03bb18127d15ba5afe9c1e6d799787424a9cb45b6c68b63bb202d1e433a4");
        assert_eq!(hex(&key), "6d954d392785b30dd64cbb524be3b01449977e6c100397a16df6a4139f52a09e");
        // the recovery code is a second way to the same key
        let (set, a, k) = locks("minh.le", "mat khau 123", "01234567890123456789").unwrap();
        let (_, proof, rec_key) = account("minh.le", "01234567890123456789").unwrap();
        assert!(a == auth && k == key && set["auth"] == auth && set["rec"] == proof && proof != auth);
        assert_eq!(unseal(&rec_key, "key", set["key"].as_str().unwrap()), Some(hex(&key).into()));
        // the two sides must call things by the same numbers and names
        for same in [format!("KISS={},HUG={},MISS={},WORDS={},IDEA={}", love::KISS, love::HUG, love::MISS, love::WORDS, love::IDEA), "iterations:600000".into(), "salt:enc.encode('mig love '+user)".into()] {
            assert!(PAGE.contains(&same), "{same}");
        }
        for (when, en, vi) in love::SAY {
            assert!(PAGE.contains(&format!("[{when}, {}, {}],", json!(en), json!(vi))), "the page has other words: {en}");
        }
        assert!(PAGE.contains(&format!("CALLS={};", json!(love::CALLS))) && PAGE.contains(&format!("SELF={};", json!(love::SELF))));
        for (en, vi) in love::NAMES {
            assert!(PAGE.contains(&format!("[{}, {}]", json!(en), json!(vi))), "{en}");
        }
        for (sign, en, vi) in love::MOODS {
            assert!(PAGE.contains(&format!("[{},{},{}]", json!(sign), json!(en), json!(vi))), "{en}");
        }
        for (d, m, en, vi) in love::FESTS {
            assert!(PAGE.contains(&format!("[{d},{m},")) && PAGE.contains(en) && PAGE.contains(vi), "{en}");
        }
    }

    #[test]
    fn a_recovery_code_as_it_is_typed() {
        let code = "01234567890123456789";
        for typed in [code, "0123 4567 8901 2345 6789", "mig, Ngày yêu. Tên đăng nhập: minh2003. Mã khôi phục: 0123 4567 8901 2345 6789", " 0123-4567-8901-2345-6789."] {
            assert_eq!(read_rec(typed).as_deref(), Some(code), "{typed}");
        }
        for bad in ["", "0123 4567 8901 2345 678", "mat khau", "٠١٢٣٤٥٦٧٨٩٠١٢٣٤٥٦٧٨٩"] {
            assert_eq!(read_rec(bad), None, "{bad}");
        }
        let new = [new_rec().unwrap(), new_rec().unwrap()];
        assert!(new[0] != new[1] && new.iter().all(|c| c.len() == 20 && read_rec(c).as_ref() == Some(c)));
    }

    #[test]
    fn what_goes_into_the_room() {
        let mine = |since: &str, days: &str| Mine { me: "a".into(), name: "Minh".into(), since: since.into(), one: false, bond: String::new(), call: String::new(), days: days.into(), help: String::new(), mood: String::new() };
        // the first one in: all that is here
        let first = put_in(&json!({}), &mine("14/02/2023", "Kiss\t20/03/2023"), FIRST);
        assert_eq!(first, json!({ "since": "14/02/2023", "one": false, "days": "Kiss\t20/03/2023", "names": { "a": "Minh" } }));
        // asked again with that in the room, nothing is new
        assert_eq!(put_in(&first, &mine("14/02/2023", "Kiss\t20/03/2023"), FIRST), first);
        // the next one: the room's day stays, the days of both, the names side by side
        let other = Mine { me: "b".into(), name: "Lan".into(), ..mine("01/01/2020", "KISS\t01/01/2001\nLan\t12/05") };
        let both = put_in(&first, &other, FIRST);
        assert_eq!(both, json!({ "since": "14/02/2023", "one": false, "days": "Kiss\t20/03/2023\nLan\t12/05", "names": { "a": "Minh", "b": "Lan" } }));
        // one of the two says what they are: so are both, and it can be taken back
        let wed = put_in(&both, &Mine { bond: "Vợ chồng".into(), ..mine("", "") }, FIRST);
        assert_eq!((&wed["bond"], &put_in(&wed, &mine("", ""), FIRST)["bond"], &put_in(&wed, &mine("", ""), DAYS)["bond"]), (&json!("Vợ chồng"), &json!("Vợ chồng"), &json!("")));
        // what they call each other: as the one who chose it says it
        let calls = |call: &str, dirty| put_in(&both, &Mine { call: call.into(), ..mine("", "") }, dirty)["call"].clone();
        assert_eq!((calls("em\tanh", FIRST), calls("", FIRST), calls("bé\tgấu", DAYS), calls("", DAYS)), (json!("a\tem\tanh"), Value::Null, json!("a\tbé\tgấu"), Value::Null));
        // nothing changed here: the room's stands, whatever is here; what a newer mig put there stays
        let mut newer = both.clone();
        newer["song"] = "x".into();
        assert_eq!(put_in(&newer, &mine("02/02/2002", ""), 0), newer);
        let moved = put_in(&newer, &mine("15/02/2023", ""), DAYS);
        assert_eq!((&moved["since"], &moved["days"], &moved["song"], &moved["names"]["b"]), (&json!("15/02/2023"), &json!(""), &json!("x"), &json!("Lan")));
        // a room with something odd in it
        assert_eq!(put_in(&json!({ "names": 3, "since": 5 }), &mine("", ""), 0)["names"], json!({ "a": "Minh" }));
        assert!(put_in(&json!([1]), &mine("", ""), FIRST).is_object());
        // the way back left with the other one: put there once, another device's newer one stays
        // until this one has a newer one still
        let help = |code: &str| Mine { help: format!("minh {code}"), ..mine("", "") };
        let mut left = put_in(&newer, &help("1"), 0);
        assert_eq!((&left["help"], &left["names"]), (&json!({ "a": "minh 1" }), &newer["names"]));
        assert_eq!(put_in(&left, &help("2"), DAYS)["help"]["a"], "minh 1");
        assert_eq!(put_in(&left, &help("2"), AID)["help"]["a"], "minh 2");
        assert_eq!(put_in(&left, &mine("", ""), AID)["help"]["a"], "minh 1");
        left["help"] = "odd".into();
        assert_eq!(put_in(&left, &help("3"), 0)["help"], json!({ "a": "minh 3" }));
        // a mood goes in when it was chosen here, beside the other one's
        let sad = Mine { mood: "5 99".into(), ..mine("", "") };
        assert_eq!(put_in(&both, &sad, DAYS)["mood"], Value::Null);
        assert_eq!(put_in(&json!({ "mood": { "b": "1 5", "a": "2 7" } }), &sad, MOOD)["mood"], json!({ "a": "5 99", "b": "1 5" }));
    }

    #[test]
    fn tries_less_and_less_often() {
        assert_eq!([0, 1, 5, 6, 40].map(pause), [2, 4, 64, 120, 120]);
    }

    /// Three computers, each a process of its own with its own settings: Minh's, Lan's, and later
    /// Minh's second. The server is love/ run by `wrangler dev` (LOVE_SERVER=http://127.0.0.1:8795).
    #[test]
    #[ignore = "wants the love server on this computer; starts itself again as the others"]
    fn accounts_and_devices() {
        let at = std::env::var("LOVE_SERVER").expect("LOVE_SERVER");
        assert!(at.starts_with("http://127.0.0.1:"), "never the real one");
        if let Ok(role) = std::env::var("LOVE_ROLE") {
            return if role == "lan" { lan() } else { second() };
        }
        let dir = std::env::temp_dir().join(format!("mig-love-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        unsafe { std::env::set_var("ISLAND_SETTINGS", dir.join("one.ini")) };
        let tail = std::process::id().to_string();
        let news = begin_as(&at, &[("LoveA", "Minh"), ("LoveSince", "14/02/2023"), ("LoveDays", "Kiss\t20/03/2023")]);
        // no such account; made; its name is taken then; a wrong password
        log_in(&format!("minh{tail}"), "mat khau 1", false);
        assert!(!said().1.is_empty() && status() == Status::Out);
        log_in(&format!("minh{tail}"), "mat khau 1", true);
        assert_eq!((said().1.as_str(), status()), ("", Status::Alone));
        // its recovery code is there to be kept, and to be copied with the name
        let code = recovery().expect("no recovery code");
        assert!(side() == ACCOUNT && to_copy().unwrap().contains(&code) && read_rec(&to_copy().unwrap()) == read_rec(&code));
        turn(FRONT);
        assert_eq!(to_copy(), None);
        sign_out();
        assert_eq!(recovery(), None);
        log_in(&format!("minh{tail}"), "mat khau 2", true);
        assert!(!said().1.is_empty() && status() == Status::Out);
        log_in(&format!("minh{tail}"), "mat khau 2", false);
        assert!(!said().1.is_empty() && status() == Status::Out);
        // forgotten: a wrong code changes nothing, the right one sets another password
        let forgot = |code: &str, pass: &str| {
            turn(ACCOUNT);
            for (which, text) in [(USER, format!("minh{tail}").as_str()), (REC, code), (PASS, pass)] {
                type_in(which, text);
            }
            enter();
            settled();
        };
        for (wrong, pass) in [("1234", "mat khau 1"), ("0123 4567 8901 2345 6789", "mat khau 1"), (code.as_str(), "short")] {
            forgot(wrong, pass);
            assert!(!said().1.is_empty() && status() == Status::Out && side() == ACCOUNT, "{wrong}");
        }
        forgot(&code, "mat khau 0");
        assert_eq!((said().1.as_str(), status(), side(), recovery()), ("", Status::Alone, FRONT, Some(code.clone())));
        // another password from a computer signed in: another code, and the old ones are no good
        turn(ACCOUNT);
        type_in(PASS, "mat khau 1");
        enter();
        settled();
        let newer = recovery().unwrap();
        assert!(newer != code && status() == Status::Alone && side() == ACCOUNT);
        // it is not to be read in the settings; signed out, this computer still has it
        assert!(word("LoveRec").is_empty() && !std::fs::read_to_string(dir.join("one.ini")).unwrap().contains(&read_rec(&newer).unwrap()));
        sign_out();
        forgot("", "mat khau 1");
        assert_eq!((said().1.as_str(), status(), recovery()), ("", Status::Alone, Some(newer.clone())));
        // someone else's computer: gone from there too
        sign_out_wholly();
        forgot("", "mat khau 1");
        assert!(status() == Status::Out && !said().1.is_empty() && code_here().is_none());
        forgot(&code, "mat khau 9");
        assert!(status() == Status::Out && !said().1.is_empty());
        turn(FRONT);
        log_in(&format!("minh{tail}"), "mat khau 0", false);
        assert_eq!(status(), Status::Out);
        log_in(&format!("MINH{tail}"), "mat khau 1", false);
        assert_eq!((status(), recovery()), (Status::Alone, Some(newer)));
        invite();
        settled();
        let invitation = link().expect("no invitation");
        let start = |role: &str| std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "together::tests::accounts_and_devices", "--nocapture"])
            .envs([("LOVE_ROLE", role), ("LOVE_TAIL", &tail), ("LOVE_INVITATION", &invitation)])
            .env("ISLAND_SETTINGS", dir.join(format!("{role}.ini"))).spawn().unwrap();
        let mut other = start("lan");
        assert_eq!(next(&news), News::Joined);
        assert_eq!((status(), mate().as_str(), link()), (Status::Online, "Lan", None));
        // the days of both, the one's who invited first
        assert_eq!(word("LoveDays"), "Kiss\t20/03/2023\nLan\t12/05");
        assert_eq!((mood(false), mood(true)), (None, None));
        set_mood(4);
        send(love::KISS, "");
        assert_eq!(next(&news), News::Got { what: love::WORDS, text: "Nhớ bạn".into() });
        until(|| (mood(false), mood(true)) == (Some(4), Some(5)) && word("LoveDirty").is_empty());
        // a picture: here before it is looked at, and as it was sent
        let News::Got { what: love::PIC, text: number } = next(&news) else { panic!("no picture") };
        love_pic::see(number.parse().unwrap());
        until(|| love_pic::view().is_some_and(|v| v.pic.is_some_and(|p| p.w == 60 && p.px[0] > 200 && p.px[2] < 60)));
        // ... and letters that move, as many as there may be
        let News::Got { what: love::PIC, text: moving } = next(&news) else { panic!("no letters") };
        love_pic::see(moving.parse().unwrap());
        until(|| love_pic::view().is_some_and(|v| v.pic.is_some_and(|p| p.art.as_ref().is_some_and(|a| a.moves()))));
        love_pic::see(999);
        until(|| love_pic::view().is_some_and(|v| v.pic.is_none() && !v.why.is_empty()));
        // what went over, either way, is there to be read again
        let over: Vec<_> = love::log_all().into_iter().map(|s| (s.me, s.what, s.text)).collect();
        assert_eq!(over, [(false, love::PIC, moving), (false, love::PIC, number), (false, love::WORDS, "Nhớ bạn".to_string()), (true, love::KISS, String::new())]);
        // this computer goes off; Lan sends a hug, and moves the day, to no one
        stop();
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(status(), Status::Away);
        // Minh's second computer: all is there, and only what comes from now on is told
        let mut two = start("second");
        assert!(two.wait().unwrap().success());
        super::start();
        // both what Lan sent and what came from the second computer: one's own is not told
        assert_eq!(next(&news), News::Got { what: love::HUG, text: String::new() });
        until(|| love::text(love::SINCE_LOVE) == "15/02/2023" && love::bond_at() == Some(1) && love::call() == ("vợ".into(), "bé iu".into()) && waiting().is_empty());
        assert_eq!(love::text(love::NAME_A), "Minh Lê");
        // that one changed the password: this one is signed out, and in again with the new one
        wake();
        settled();
        assert!(status() == Status::Out && !said().1.is_empty() && word("LoveCode").is_empty() && recovery().is_none());
        log_in(&format!("minh{tail}"), "mat khau 1", false);
        assert_eq!(status(), Status::Out);
        log_in(&format!("minh{tail}"), "mat khau 4", false);
        assert_eq!(next(&news), News::Joined);
        // forgotten altogether: Lan gives the code this computer left with them, which is good once
        let ready = || status() == Status::Online && word("LoveDirty").is_empty() && !word("LoveAid").is_empty();
        until(ready);
        send(love::HUG, "");
        let News::Got { what: love::WORDS, text: given } = next(&news) else { panic!("no code") };
        assert!(given.contains(&format!("minh{tail}")) && read_rec(&given).unwrap() == word("LoveAid"));
        let kept = recovery();
        sign_out();
        forgot(&given, "mat khau 5");
        assert!(said().1.is_empty() && side() == ACCOUNT && recovery().is_some() && recovery() != kept);
        assert_eq!(next(&news), News::Joined);
        assert_eq!((mate().as_str(), love::text(love::NAME_A).as_str()), ("Lan", "Minh Lê"));
        until(ready);
        assert_ne!(read_rec(&given).unwrap(), word("LoveAid"), "a new one for the next time");
        let last = word("LoveAid");
        sign_out();
        forgot(&given, "mat khau 6");
        assert!(!said().1.is_empty() && status() == Status::Out);
        turn(FRONT);
        log_in(&format!("minh{tail}"), "mat khau 5", false);
        assert_eq!(next(&news), News::Joined);
        until(ready);
        assert_eq!(word("LoveAid"), last, "the same on every device");
        leave();
        assert_eq!(next(&news), News::Left);
        settled();
        assert!(other.wait().unwrap().success());
        until(|| recall().is_ok_and(|k| k["code"] == ""));
        assert_eq!((status(), love::text(love::SINCE_LOVE).as_str()), (Status::Alone, "15/02/2023"));
        assert!(mood(true).is_none() && word("LoveMateMood").is_empty());
        // parted: Lan's code is no good any more
        sign_out();
        forgot(&last, "mat khau 7");
        assert!(!said().1.is_empty() && status() == Status::Out);
        turn(FRONT);
        log_in(&format!("minh{tail}"), "mat khau 5", false);
        // the love count deleted: not without the password; the account and the own name stay
        turn(WIPE);
        for (pass, left) in [("", "15/02/2023"), ("mat khau 1", "15/02/2023"), ("mat khau 5", "")] {
            type_in(PASS, pass);
            enter();
            settled();
            assert!(!said().1.is_empty() && status() == Status::Alone);
            assert_eq!(love::text(love::SINCE_LOVE), left, "{pass}");
        }
        assert_eq!((word("LoveDays"), love::text(love::NAME_A), love::text(love::NAME_B)), (String::new(), "Minh Lê".into(), String::new()));
        turn(FRONT);
        love::keep(love::SINCE_LOVE, "15/2/2023").unwrap();
        // the invitation is used up
        type_in(CODE, &invitation);
        join();
        settled();
        assert!(!said().1.is_empty() && status() == Status::Alone);
        // deleted with an invitation out: whoever is in that room is told, another computer with
        // this account signs itself out, and the name is free
        invite();
        settled();
        let keys = Keys::of(&word("LoveCode"));
        let there = unsafe { relay::Ws::connect(&format!("{at}/l/{}?t={}&after=0", keys.room, keys.proof)) }.unwrap();
        let another = ["LoveUser", "LoveAuth", "LoveBox"].map(|k| (k, word(k)));
        erase();
        settled();
        assert!(status() == Status::Out && !said().1.is_empty() && word("LoveCode").is_empty() && !reg::get_bool("LoveLate", false));
        assert_eq!(keep::get(&format!("minh{tail}")), None);
        while serde_json::from_slice::<Value>(&there.recv().expect("not told")).unwrap()["end"] != 1 {}
        another.iter().for_each(|(k, v)| reg::set_string(k, v));
        wake();
        settled();
        assert!(status() == Status::Out && !said().1.is_empty());
        log_in(&format!("minh{tail}"), "mat khau 5", false);
        assert_eq!(status(), Status::Out);
        log_in(&format!("minh{tail}"), "mat khau 8", true);
        assert_eq!((said().1.as_str(), status()), ("", Status::Alone));
        assert_eq!(love::text(love::SINCE_LOVE), "15/02/2023");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn begin_as(at: &str, all: &[(&str, &str)]) -> std::sync::mpsc::Receiver<Event> {
        reg::set_string("LoveUrl", at);
        all.iter().for_each(|(k, v)| reg::set_string(k, v));
        events::init()
    }

    fn until(done: impl Fn() -> bool) {
        let from = Instant::now();
        while !done() {
            assert!(from.elapsed() < Duration::from_secs(20), "waited too long");
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn settled() {
        until(|| !said().0);
    }

    fn log_in(user: &str, pass: &str, make: bool) {
        type_in(USER, user);
        type_in(PASS, pass);
        sign(make);
        if make {
            sign(make);
        }
        settled();
    }

    fn next(news: &std::sync::mpsc::Receiver<Event>) -> News {
        loop {
            match news.recv_timeout(Duration::from_secs(20)).expect("no news") {
                Event::Love(News::Changed) => {}
                Event::Love(n) => return n,
                _ => {}
            }
        }
    }

    fn lan() {
        let news = begin_as(&std::env::var("LOVE_SERVER").unwrap(), &[("LoveA", "Lan"), ("LoveSince", "01/01/2020"), ("LoveDays", "Lan\t12/05\nKISS\t01/01/2001")]);
        log_in(&format!("lan{}", std::env::var("LOVE_TAIL").unwrap()), "mat khau 3", true);
        type_in(CODE, &std::env::var("LOVE_INVITATION").unwrap());
        join();
        assert_eq!(next(&news), News::Joined);
        assert_eq!((mate().as_str(), love::text(love::SINCE_LOVE).as_str()), ("Minh", "14/02/2023"));
        assert_eq!(word("LoveDays"), "Kiss\t20/03/2023\nLan\t12/05");
        assert_eq!(next(&news), News::Got { what: love::KISS, text: String::new() });
        until(|| mood(true) == Some(4));
        set_mood(5);
        send(love::WORDS, "Nhớ\nbạn");
        let red: Vec<u8> = [240, 20, 20, 255].repeat(60 * 40);
        send_pic(crate::convert::jpg_under(60, 40, red, 200_000).unwrap()).unwrap();
        send_pic(crate::pyart::large()).unwrap();
        until(|| waiting().is_empty() && PICS.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(1000));
        send(love::HUG, "");
        love::save(love::SINCE_LOVE, "15/2/2023").unwrap();
        love::save(love::BOND, "vợ  chồng").unwrap();
        assert_eq!(love::call(), ("chồng".into(), "vợ".into()));
        love::save(love::CALL_ME, " bé  iu ").unwrap();
        // (a picture does not wait for the line: it is told at once)
        assert!(word("LoveOut").is_empty());
        // from Minh's second computer
        assert_eq!(next(&news), News::Got { what: love::MISS, text: String::new() });
        until(|| mate() == "Minh Lê");
        // Minh forgot the password: the code they left here goes to them
        assert_eq!(next(&news), News::Got { what: love::HUG, text: String::new() });
        turn(HELP);
        send(love::WORDS, &to_copy().expect("no code to help with"));
        assert_eq!(next(&news), News::Left);
        assert!(help().is_none());
        until(|| status() == Status::Alone && recall().is_ok_and(|k| k["code"] == ""));
    }

    fn second() {
        let news = begin_as(&std::env::var("LOVE_SERVER").unwrap(), &[]);
        log_in(&format!("minh{}", std::env::var("LOVE_TAIL").unwrap()), "mat khau 1", false);
        until(|| status() == Status::Online && word("LoveDirty").is_empty());
        assert_eq!((mate().as_str(), love::text(love::NAME_A).as_str(), love::text(love::SINCE_LOVE).as_str()), ("Lan", "Minh", "15/02/2023"));
        assert_eq!(word("LoveDays"), "Kiss\t20/03/2023\nLan\t12/05");
        assert_eq!((mood(false), mood(true)), (Some(4), Some(5)));
        send(love::MISS, "");
        love::save(love::NAME_A, "Minh Lê").unwrap();
        until(|| waiting().is_empty() && word("LoveDirty").is_empty());
        std::thread::sleep(Duration::from_millis(300));
        while let Ok(e) = news.try_recv() {
            assert!(!matches!(e, Event::Love(News::Got { .. })), "told of what was there before");
        }
        turn(ACCOUNT);
        type_in(PASS, "mat khau 4");
        enter();
        settled();
        assert!(status() == Status::Online && recovery().is_some(), "stays signed in");
    }
}
