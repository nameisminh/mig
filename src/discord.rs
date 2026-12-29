//! Discord Rich Presence via local IPC. Music can include public links and cover art.
//! Video platforms are opt-in independently. Only validated permalinks are attached.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The Discord application whose name shows over the song ("Listening to <name>").
const CLIENT_ID: &str = "1581619401818374228";
/// the maker's website, on the second button
const SITE: &str = "https://ming-dev.id.vn/";

/// What is playing, as Discord shows it.
#[derive(Clone, PartialEq, Debug)]
pub struct Song {
    pub video_url: Option<String>,
    /// the account's picture link, when read from the page
    pub avatar: Option<String>,
    pub title: String,
    pub artist: String,
    /// the player ("Spotify", "YouTube Music · Chrome"…)
    pub source: String,
    /// where the song is now and how long it is (s; 0 unknown)
    pub position: f64,
    pub duration: f64,
    /// when `position` was so: the card is sent later, and again with every line of the lyrics
    pub at: Instant,
}

impl Song {
    fn now(&self) -> f64 { self.position + self.at.elapsed().as_secs_f64() }
    fn platform(&self)->&str {self.source.split(" · ").next().unwrap_or_default()}
    fn video(&self)->bool {matches!(self.platform(),"TikTok"|"YouTube"|"Facebook"|"Instagram")}
    fn enabled(&self)->bool {
        if std::env::var_os("ISLAND_SNAP").is_some(){return false}
        self.allowed_by(|key,default|crate::reg::get_bool(key,default))
    }
    /// Discord on, and this source's own switch on (Settings → Discord).
    fn allowed_by(&self,read:impl Fn(&str,bool)->bool)->bool{
        // Avoid treating an unidentified video tab as a song.
        let Some(i)=source_index(self.platform()) else {return false};
        let (key,default,..)=SOURCES[i];
        read("DiscordOn",true) && read(key,default)
    }
}

/// Settings → Discord, one switch each: (its key, on at first, name, Vietnamese name, what it covers).
pub const SOURCES: [(&str, bool, &str, &str, &str, &str); 7] = [
    ("DiscordMusic", true, "Music apps", "App nghe nhạc", "Spotify, Apple Music and other players", "Spotify, Apple Music và trình phát khác"),
    ("DiscordYTMusic", true, "YouTube Music", "YouTube Music", "The app or music.youtube.com", "App hoặc music.youtube.com"),
    ("DiscordSoundCloud", true, "SoundCloud", "SoundCloud", "soundcloud.com in a browser", "soundcloud.com trên trình duyệt"),
    ("DiscordYouTube", false, "YouTube", "YouTube", "Videos: title, picture and link", "Video: tiêu đề, ảnh và link"),
    ("DiscordTikTok", false, "TikTok", "TikTok", "Caption, account picture and link", "Mô tả, ảnh tài khoản và link"),
    ("DiscordFacebook", false, "Facebook Reels", "Reels Facebook", "Caption, page name and link", "Mô tả, tên trang và link"),
    ("DiscordInstagram", false, "Instagram Reels", "Reels Instagram", "Reels and their link", "Reels và link"),
];

/// Which switch a player (the part of its source before " · ") falls under; None: a browser
/// tab not told apart.
fn source_index(platform: &str) -> Option<usize> {
    Some(match platform {
        "YouTube Music" => 1,
        "SoundCloud" => 2,
        "YouTube" => 3,
        "TikTok" => 4,
        "Facebook" => 5,
        "Instagram" => 6,
        "Chrome"|"Edge"|"Firefox"|"Brave"|"Opera"|"Vivaldi"|"Cốc Cốc"|"Web"|"Web app" => return None,
        _ => 0,
    })
}

pub fn source_on(i: usize) -> bool {
    let (key, default, ..) = SOURCES[i];
    crate::reg::get_bool(key, default)
}
pub fn toggle_source(i: usize) {
    crate::reg::set_bool(SOURCES[i].0, !source_on(i));
}

fn tx() -> &'static Mutex<Sender<Option<Song>>> {
    static TX: OnceLock<Mutex<Sender<Option<Song>>>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || run(rx));
        Mutex::new(tx)
    })
}

/// Settings → on or off (on by default once there is an app to show it under).
pub fn on() -> bool {
    // (not from a debug snapshot run: its made-up song would show)
    if std::env::var_os("ISLAND_SNAP").is_some() {
        return false;
    }
    crate::reg::get_bool("DiscordOn", true)
}
pub fn set_on(v: bool) {
    crate::reg::set_bool("DiscordOn", v);
    if v {
        badge();
    } else {
        show(None);
    }
}

/// Settings → Discord: mig's icon beside the name in a voice channel. Friends see "Playing mig".
pub fn badge_on() -> bool {
    crate::reg::get_bool("DiscordBadge", false)
}
pub fn toggle_badge() {
    crate::reg::set_bool("DiscordBadge", !badge_on());
    badge();
}

/// Keep "Playing mig" up while its switch is on and no game runs (the game's icon goes there
/// then). Discord draws that icon for "Playing" only, so it is an activity beside the song's, on a
/// pipe of its own: closing the pipe takes it away.
pub fn badge() {
    static UP: AtomicBool = AtomicBool::new(false);
    let wanted = || on() && badge_on();
    if !wanted() || UP.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let start = now_ms();
        let mut pipe: Option<std::fs::File> = None;
        while wanted() {
            let games = crate::reg::game_exes();
            if crate::usage::running_exes().iter().any(|exe| crate::fullscreen::is_known_game(&exe.to_lowercase(), &games)) {
                pipe = None;
            } else if !pipe.as_ref().is_some_and(connected) {
                pipe = connect().filter(|p| publish(&mut &*p, playing(start), &mut 0) == Delivery::Sent);
            }
            std::thread::sleep(Duration::from_secs(5));
        }
        UP.store(false, Ordering::Relaxed);
    });
}

/// Settings → Discord: the line being sung goes under your name, in the artist's place.
pub fn lyrics_on() -> bool {
    crate::reg::get_bool("DiscordLyrics", false)
}
pub fn toggle_lyrics() {
    crate::reg::set_bool("DiscordLyrics", !lyrics_on());
}

/// The line being sung (empty: none now), told every tick; the thread takes it when it may.
static LINE: Mutex<String> = Mutex::new(String::new());
/// Discord takes 5 changes in 20 s and drops the rest: a faster song skips lines, never lags.
const LINE_EVERY: Duration = Duration::from_millis(4200);

/// How long a line takes from here to a friend's screen, about (s).
pub const AHEAD: f64 = 0.35;

pub fn line(now: Option<String>) {
    // (a "♪" stands for a stretch without words)
    let now = now.filter(|l| lyrics_on() && l != "♪").unwrap_or_default();
    let mut l = LINE.lock().unwrap();
    if *l != now {
        *l = now;
    }
}

/// The song's activity with the line being sung: Discord shows `state` under the name.
fn with_line(mut a: Value, s: &Song, line: &str) -> Value {
    if line.trim().is_empty() || s.video() {
        return a;
    }
    let artist = artist(&s.artist);
    a["details"] = json!(cut(&if artist.is_empty() { s.title.clone() } else { format!("{} · {artist}", s.title) }));
    a["state"] = json!(cut(line.trim()));
    a["status_display_type"] = json!(1);
    a
}

/// Discord wants 2..128 characters.
fn cut(t: &str) -> String {
    let t: String = t.chars().take(127).collect();
    if t.chars().count() < 2 { format!("{t}  ") } else { t }
}

fn playing(start: i64) -> Value {
    json!({"type":0,"details":"Dynamic Island","timestamps":{"start":start},"instance":false})
}

/// The song now (None: nothing, or paused): sent on only when it changes.
pub fn show(song: Option<Song>) {
    thread_local!(static LAST: std::cell::RefCell<Option<Option<Song>>> = const { std::cell::RefCell::new(None) });
    let unknown = song.as_ref().is_some_and(|s| matches!(s.platform(), "Chrome"|"Edge"|"Firefox"|"Brave"|"Opera"|"Vivaldi"|"Cốc Cốc"|"Web"|"Web app"));
    let song=song.filter(Song::enabled);
    if song.is_none() {
        report(if unknown { Delivery::UnknownBrowser } else { Delivery::Idle });
    }
    let send = LAST.with(|l| {
        let mut l = l.borrow_mut();
        let same = match (&*l, &song) {
            // the same song: a jump in where it is (a seek) counts, its steady run does not
            (Some(Some(a)), Some(b)) => {
                let drift = (a.now() - b.now()).abs();
                a.title == b.title && a.artist == b.artist && a.source == b.source && a.video_url == b.video_url && ((a.video() && a.duration <= 0.0) || drift < 1.5)
            }
            (Some(None), None) => true,
            _ => false,
        };
        if !same {
            *l = Some(song.clone());
        }
        !same
    });
    if send {
        let _ = tx().lock().unwrap().send(song);
    }
}

/// One frame of Discord's pipe: its kind, the length, the JSON.
fn frame(op: u32, body: &Value) -> Vec<u8> {
    let data = body.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + data.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Delivery {
    Idle, UnknownBrowser, Connecting, Offline, Denied, Sending, Sent, Basic, Rejected(i64), Lost,
}

static DELIVERY: Mutex<Delivery> = Mutex::new(Delivery::Idle);

fn report(value: Delivery) {
    let mut last = DELIVERY.lock().unwrap();
    if *last != value {
        *last = value;
        drop(last);
        crate::events::emit(crate::events::Event::Redraw);
    }
}

pub fn status() -> String {
    use crate::i18n::tr;
    match *DELIVERY.lock().unwrap() {
        Delivery::Idle => tr("Waiting for playback", "Chờ phát nhạc hoặc video"),
        Delivery::UnknownBrowser => tr("Browser source unknown", "Chưa nhận diện trang đang phát"),
        Delivery::Connecting => tr("Connecting to Discord…", "Đang kết nối Discord…"),
        Delivery::Offline => tr("Open Discord desktop", "Chưa kết nối được Discord trên PC"),
        Delivery::Denied => tr("Discord access denied", "Windows từ chối kết nối Discord"),
        Delivery::Sending => tr("Waiting for Discord…", "Chờ Discord phản hồi…"),
        Delivery::Sent => tr("Discord accepted the activity", "Discord đã nhận hoạt động"),
        Delivery::Basic => tr("Discord accepted text only", "Discord đã nhận bản chỉ có chữ"),
        Delivery::Lost => tr("No reply · retrying", "Mất phản hồi · đang thử lại"),
        Delivery::Rejected(code) => return format!("{} {code}", tr("Discord error", "Discord báo lỗi")),
    }.to_owned()
}

#[derive(Debug, PartialEq)]
enum Reply { Accepted, Rejected(i64), Failed }

fn exchange(io: &mut (impl Read + Write), msg: &Value) -> Reply {
    if io.write_all(&frame(1, msg)).is_err() { return Reply::Failed; }
    for _ in 0..8 {
        let Ok((op, body)) = read_frame(io) else { break };
        match op {
            3 => if io.write_all(&frame(4, &body)).is_err() { break; },
            1 if body["nonce"] == msg["nonce"] => {
                if body["evt"] == "ERROR" {
                    return Reply::Rejected(body["data"]["code"].as_i64().unwrap_or(-1));
                }
                if body["cmd"] == "SET_ACTIVITY" && body["evt"].is_null() {
                    return Reply::Accepted;
                }
                break;
            }
            1 | 4 => continue,
            _ => break,
        }
    }
    Reply::Failed
}

fn publish(io: &mut (impl Read + Write), activity: Value, nonce: &mut u64) -> Delivery {
    let mut send = |a: Value| {
        *nonce += 1;
        exchange(io, &json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":a},"nonce":nonce.to_string()}))
    };
    match send(activity.clone()) {
        Reply::Accepted => Delivery::Sent,
        Reply::Rejected(4000 | 4001) if !activity.is_null() => {
            // Some desktop clients reject optional rich fields. Keep the title and source.
            let basic = json!({"details":activity["details"],"state":activity["state"]});
            match send(basic) {
                Reply::Accepted => Delivery::Basic,
                Reply::Rejected(code) => Delivery::Rejected(code),
                Reply::Failed => Delivery::Lost,
            }
        }
        Reply::Rejected(code) => Delivery::Rejected(code),
        Reply::Failed => Delivery::Lost,
    }
}

#[test]
fn rpc_requires_matching_reply_and_handles_ping() {
    struct Mock(std::io::Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Mock {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0.read(b) }
    }
    impl Write for Mock {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.1.write(b) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let ack = frame(1, &json!({"cmd":"SET_ACTIVITY","nonce":"2"}));
    let ping = frame(3, &json!({"id":4}));
    let rejected = frame(1, &json!({"nonce":"1","evt":"ERROR","data":{"code":4000}}));
    let mut mock = Mock(std::io::Cursor::new([ack.clone(),ping,rejected,ack.clone()].concat()), vec![]);
    let a = json!({"type":3,"details":"Movie","state":"YouTube"});
    assert_eq!(publish(&mut mock,a.clone(),&mut 0),Delivery::Basic);
    let mut sent = std::io::Cursor::new(mock.1);
    assert_eq!(read_frame(&mut sent).unwrap().1["args"]["activity"],a);
    assert_eq!(read_frame(&mut sent).unwrap().0,4);
    assert_eq!(read_frame(&mut sent).unwrap().1["args"]["activity"]["details"],"Movie");
    let mut wrong = Mock(std::io::Cursor::new(ack), vec![]);
    assert_eq!(publish(&mut wrong,a,&mut 0),Delivery::Lost);
}

fn read_frame(p: &mut impl Read) -> std::io::Result<(u32, Value)> {
    let mut head = [0u8; 8];
    p.read_exact(&mut head)?;
    let op = u32::from_le_bytes(head[..4].try_into().unwrap());
    let len = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
    if len > 1 << 20 { return Err(std::io::ErrorKind::InvalidData.into()); }
    let mut data = vec![0u8; len];
    p.read_exact(&mut data)?;
    Ok((op, serde_json::from_slice(&data).unwrap_or(Value::Null)))
}

/// Open Discord's pipe and say hello: the pipe once Discord answers READY.
fn connect() -> Option<std::fs::File> {
    let mut denied = false;
    for i in 0..10 {
        let mut p = match std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")) {
            Ok(file) => file,
            Err(e) => {
                denied |= e.kind() == std::io::ErrorKind::PermissionDenied;
                continue;
            }
        };
        if p.write_all(&frame(0, &json!({ "v": 1, "client_id": CLIENT_ID }))).is_err() {
            continue;
        }
        match read_frame(&mut p) {
            Ok((1, v)) if v["evt"] == "READY" => return Some(p),
            Ok(_) => crate::events::log("discord: no READY response"),
            Err(e) => crate::events::log(&format!("discord: {e}")),
        }
    }
    report(if denied { Delivery::Denied } else { Delivery::Offline });
    None
}

#[test]
#[ignore = "requires the Discord desktop client, does not set an activity"]
fn discord_handshake_only() {
    let pipe = connect().expect("Discord did not return READY");
    assert!(connected(&pipe));
}

fn connected(pipe: &std::fs::File) -> bool {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(pipe: *mut std::ffi::c_void, buf: *mut u8, len: u32, read: *mut u32,
                         available: *mut u32, left: *mut u32) -> i32;
    }
    use std::ptr::null_mut;
    let mut available = 0;
    unsafe { PeekNamedPipe(pipe.as_raw_handle(), null_mut(), 0, null_mut(), &mut available, null_mut()) != 0 }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The activity for a song: "Listening to", the title and artist, the time bar, the cover (when
/// found) and a button to find the song.
/// What was found on the web for a song: its cover's address, and its video on YouTube.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub cover: Option<String>,
    pub video: Option<String>,
    /// the video's length, seconds (for a player that doesn't tell how long the song is)
    pub length: Option<f64>,
}

pub fn activity(s: &Song, f: &Found) -> Value {
    if s.video() {
        let platform=s.platform();
        let (canonical,label):(fn(&str)->Option<String>,&str)=match platform{
            "YouTube"=>(crate::video_link::youtube,crate::i18n::tr("Watch on YouTube","Xem trên YouTube")),
            "TikTok"=>(crate::video_link::canonical,crate::i18n::tr("Watch on TikTok","Xem trên TikTok")),
            "Facebook"=>(crate::video_link::reel,crate::i18n::tr("Watch on Facebook","Xem trên Facebook")),
            _=>(crate::video_link::reel,crate::i18n::tr("Watch on Instagram","Xem trên Instagram")),
        };
        let title=s.title.trim();
        // a reels tab is titled by its site ("Reels | Facebook"): say "Reels"
        let lower=title.to_lowercase();
        let site_title=matches!(platform,"Facebook"|"Instagram") && (title.eq_ignore_ascii_case(platform) || lower.ends_with(&format!("| {}",platform.to_lowercase())));
        let details=if site_title {"Reels"} else if title.starts_with("https://") || title.starts_with("http://") || canonical(title).is_some() {platform}else{title};
        let mut a=json!({"type":3,"details":cut(details),"state":platform,"status_display_type":1,"instance":false});
        let video=f.video.as_deref().and_then(canonical);
        if let Some(url)=&video {
            a["details_url"]=json!(url);
            a["buttons"]=json!([{"label":label,"url":url}]);
        }
        // a YouTube video: its own picture, and every click on the card opens it
        if let Some(url)=video.as_ref().filter(|_| platform=="YouTube") {
            let id=url.rsplit("v=").next().unwrap_or_default();
            a["state_url"]=json!(url);
            a["assets"]=json!({"large_image":format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),"large_text":"YouTube","large_url":url});
        }
        // a TikTok account read from the page: its picture, and its page behind the names
        if let Some(acc)=Some(s.artist.trim()).filter(|_| platform=="TikTok").filter(|a| tiktok_account(a)) {
            // every click on the card opens the video; the account's page only when there is no video link
            let link=video.clone().unwrap_or_else(|| format!("https://www.tiktok.com/@{acc}"));
            a["state_url"]=json!(link);
            a["details_url"]=json!(link);
            let pic=f.cover.clone().unwrap_or_else(|| crate::sys::avatar_url(acc));
            a["assets"]=json!({"large_image":pic,"large_text":cut(&format!("@{acc}")),"large_url":link});
        }
        // a Facebook reel read from the page: who posted it beside "Facebook", and a click opens the
        // reel (no picture: Facebook gives none without signing in)
        if platform=="Facebook" {
            let who=s.artist.trim();
            if !who.is_empty() { a["state"]=json!(cut(&format!("Facebook · {who}"))); }
            if let Some(url)=&video { a["state_url"]=json!(url); }
            if let Some(pic)=&s.avatar { a["assets"]=json!({"large_image":pic,"large_text":cut(who)}); }
        }
        // where the video is and how long it is, as Discord draws it for a song
        if s.duration > 0.0 { a["timestamps"] = times(s.now(), s.duration); }
        return a;
    }
    let mut a = json!({
        "type": 2,
        "details": cut(&s.title),
        "state": cut(&if s.artist.is_empty() { s.source.clone() } else { artist(&s.artist) }),
        // the member list says the song ("Listening to <title>"), not "mig"
        "status_display_type": 2,
        "instance": false,
    });
    // the length: the player's, else the video's (some players tell only where they are),
    // so Discord draws its bar with both times
    a["timestamps"] = times(s.now(), if s.duration > 0.0 { s.duration } else { f.length.unwrap_or(0.0) });
    let q = crate::net::enc(&format!("{} {}", s.title, s.artist));
    let search = format!("https://www.youtube.com/results?search_query={q}");
    // the song's name is a link: a click on it in Discord opens the video (or the search)
    let link = f.video.clone().unwrap_or_else(|| search.clone());
    a["details_url"] = json!(link);
    a["state_url"] = json!(link);
    let mut assets = json!({});
    if let Some(url) = &f.cover {
        assets["large_image"] = json!(url);
        let on = if s.source.is_empty() { "mig".to_string() } else { format!("{} {}", crate::i18n::tr("Playing on", "Đang phát trên"), s.source) };
        assets["large_text"] = json!(cut(&on));
        assets["large_url"] = json!(link);
    }
    if !s.source.is_empty() {
        assets["small_text"] = json!(cut(&s.source));
    }
    a["assets"] = assets;
    a["buttons"] = json!(match &f.video {
        Some(v) => json!([{ "label": crate::i18n::tr("Watch the video", "Xem video bài này"), "url": v }, site()]),
        None => json!([{ "label": crate::i18n::tr("Find this song", "Tìm bài này"), "url": search }, site()]),
    });
    a
}

/// The artist without what YouTube adds to a channel's name ("GREY D - Topic", "…VEVO").
pub(crate) fn artist(a: &str) -> String {
    let a = a.trim();
    let a = a.strip_suffix("- Topic").or_else(|| a.strip_suffix("VEVO")).unwrap_or(a);
    a.trim().to_string()
}

/// The second button: the maker's website.
fn site() -> Value {
    json!({ "label": "ming-dev.id.vn", "url": SITE })
}

/// The name without what players add to it: "(Official MV)", "[Lyrics]", "| Channel", "ft. …".
fn clean(t: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in t.chars() {
        match ch {
            '(' | '[' | '【' => depth += 1,
            ')' | ']' | '】' => depth = (depth - 1i32).max(0),
            '|' if depth == 0 => out.push(' '),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    // and the words players add around the name
    const NOISE: [&str; 9] = ["official", "mv", "m/v", "music", "video", "lyrics", "lyric", "audio", "4k"];
    out.split_whitespace().filter(|w| !NOISE.contains(&w.to_lowercase().as_str())).collect::<Vec<_>>().join(" ")
}

/// The first video YouTube's search gives for the song: its id, and its length (seconds) as
/// the results list shows it ("3:35").
pub(crate) fn youtube(song: &str) -> Option<(String, Option<f64>)> {
    let q = crate::net::enc(song);
    let (status, body) = crate::net::get(&format!("https://www.youtube.com/results?search_query={q}&hl=en"))?;
    if status != 200 {
        return None;
    }
    first_video(&body)
}

fn first_video(body: &str) -> Option<(String, Option<f64>)> {
    let at = body.find("\"videoId\":\"")? + 11;
    let id: String = body[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    if id.len() != 11 {
        return None;
    }
    // its length: the first "lengthText" after it, close by (the same result)
    // (cut between two letters: a title may have a "ế" right there)
    let near = &body[at..body.floor_char_boundary(at + 20_000)];
    let length = near.find("\"lengthText\":").and_then(|i| {
        let rest = &near[i..];
        let j = rest.find("\"simpleText\":\"")? + 14;
        let text: String = rest[j..].chars().take_while(|c| *c != '"').collect();
        clock_secs(&text)
    });
    Some((id, length))
}

/// "3:35" / "1:02:03" → seconds.
fn clock_secs(t: &str) -> Option<f64> {
    let mut secs = 0.0;
    for part in t.split(':') {
        secs = secs * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    (secs > 0.0).then_some(secs)
}


/// The cover (iTunes' album picture; else the video's own picture) and the video, kept for
/// the last 50 songs.
fn lookup(s: &Song) -> Found {
    static CACHE: Mutex<Vec<(String, Found)>> = Mutex::new(Vec::new());
    let key = format!("{}\u{1}{}", s.title, s.artist);
    if let Some((_, f)) = CACHE.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return f.clone();
    }
    let term = crate::net::enc(&format!("{} {}", clean(&s.title), artist(&s.artist)));
    let itunes = crate::net::get(&format!("https://itunes.apple.com/search?term={term}&entity=song&limit=1"))
        .filter(|(status, _)| *status == 200)
        .and_then(|(_, body)| serde_json::from_str::<Value>(&body).ok())
        .and_then(|v| v["results"][0]["artworkUrl100"].as_str().map(|u| u.replace("100x100bb", "512x512bb")));
    let id = youtube(&format!("{} {}", s.title, s.artist));
    let found = Found {
        cover: itunes.or_else(|| id.as_ref().map(|(i, _)| format!("https://i.ytimg.com/vi/{i}/hqdefault.jpg"))),
        length: id.as_ref().and_then(|(_, l)| *l),
        video: id.map(|(i, _)| format!("https://www.youtube.com/watch?v={i}")),
    };
    let mut c = CACHE.lock().unwrap();
    if c.len() > 50 {
        c.remove(0);
    }
    c.push((key, found.clone()));
    found
}


/// The thread that talks to Discord: keeps the pipe (tries again every 15 s while Discord is
/// closed) and sends each new song, or clears it.
fn run(rx: Receiver<Option<Song>>) {
    // Keep blocking browser and artwork lookups off the IPC thread. Results from
    // previous tracks are discarded, and queued lookups collapse to the latest.
    let (jobs, work) = channel::<(u64, Song)>();
    let (done, results) = channel::<(u64, Found)>();
    std::thread::spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        while let Ok(mut job) = work.recv() {
            while let Ok(newer) = work.try_recv() { job = newer; }
            let (id, s) = job;
            let extra = if !s.enabled() {
                Found::default()
            } else if s.video() {
                let video = crate::video_link::current(&s.title, &s.source);
                // a TikTok account: its picture on TikTok's own servers (the avatar service's daily
                // limit is long used up on Discord's side)
                let cover = Some(s.artist.trim()).filter(|a| s.platform() == "TikTok" && tiktok_account(a)).and_then(crate::sys::tiktok_avatar);
                Found { video, cover, ..Found::default() }
            } else {
                lookup(&s)
            };
            if done.send((id, extra)).is_err() { break; }
        }
        if initialized { unsafe { CoUninitialize() }; }
    });
    let mut generation = 0u64;
    let mut waiting = false;
    let mut pending=None;
    let mut retries=0;
    let mut pipe: Option<std::fs::File> = None;
    let mut want: Option<Song> = None;
    let mut dirty = false;
    let mut retry_at = Instant::now();
    let mut enriched: Option<Found> = None;
    let mut enrich_at = None;
    let mut nonce = 0u64;
    let mut sung = String::new();
    let mut sent_at: Option<Instant> = None;
    loop {
        let wait = if want.is_some() && (lyrics_on() || !sung.is_empty()) { Duration::from_millis(200) } else if waiting || enrich_at.is_some() { Duration::from_millis(500) } else { Duration::from_secs(5) };
        match pending.take().map(Ok).unwrap_or_else(||rx.recv_timeout(wait)) {
            Ok(s) => {
                want = s;
                generation += 1;
                waiting = false;
                retries=0;
                enriched = None;
                enrich_at = None;
                dirty = true;
                // A skip or a seek arrives in steps (title, then where it is, then its link), half a
                // second apart. Discord takes only a few updates a minute and lags behind the rest:
                // send once, when they settle.
                let settle = Instant::now() + Duration::from_millis(1500);
                while let Ok(s) = rx.recv_timeout(Duration::from_millis(600)) {
                    want = s;
                    if Instant::now() >= settle { break; }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                while let Ok((id, extra)) = results.try_recv() {
                    if id != generation { continue; }
                    waiting = false;
                    if extra != Found::default() {
                        enriched = Some(extra);
                        dirty = true;
                    } else if retries < 2 && want.as_ref().is_some_and(Song::video) {
                        retries += 1;
                        enrich_at = Some(Instant::now() + Duration::from_secs(5));
                    }
                }
                if enrich_at.is_some_and(|at| Instant::now() >= at) {
                    enrich_at = None;
                    if let Some(s) = want.as_ref().filter(|s| s.enabled()) {
                        waiting = jobs.send((generation, s.clone())).is_ok();
                    }
                }
            }
            Err(_) => return,
        }
        // Discord may restart while the same video is playing. Probe the existing
        // pipe without sending new activity or reading any message contents.
        if !dirty && want.is_some() && pipe.as_ref().is_some_and(|p| !connected(p)) {
            pipe = None;
            dirty = true;
        }
        // the next line, once Discord takes another change
        if !dirty && want.is_some() && sent_at.is_none_or(|t| t.elapsed() >= LINE_EVERY) && *LINE.lock().unwrap() != sung {
            dirty = true;
        }
        if !dirty {
            continue;
        }
        if pipe.is_none() {
            // nothing to show and nothing shown: no need to find Discord
            if want.is_none() || Instant::now() < retry_at {
                if want.is_none() {
                    dirty = false;
                }
                continue;
            }
            report(Delivery::Connecting);
            pipe = connect();
            if pipe.is_none() {
                retry_at = Instant::now() + Duration::from_secs(15);
                continue;
            }
        }
        // Deliver the title first. A slow browser or artwork lookup must not block it.
        // the player's own link (a TikTok video read from its page) beats one looked up earlier
        let mut found = enriched.clone().unwrap_or_default();
        found.video = want.as_ref().and_then(|s| s.video_url.clone()).or(found.video);
        // A slow lookup must not publish a stale clip after a pause or a skip.
        if let Ok(next)=rx.try_recv(){pending=Some(next);continue}
        if want.as_ref().is_some_and(|s|!s.enabled()){want=None;}
        sung = LINE.lock().unwrap().clone();
        let activity = want.as_ref().map_or(Value::Null, |s| with_line(activity(s, &found), s, &sung));
        sent_at = Some(Instant::now());
        if want.is_some() { report(Delivery::Sending); }
        let result = publish(pipe.as_mut().unwrap(), activity, &mut nonce);
        if want.is_some() { report(result); }
        if matches!(result, Delivery::Sent | Delivery::Basic) {
            dirty = false;
            if !waiting && enriched.is_none() && want.as_ref().is_some_and(|s| !s.video() || (s.video_url.is_none() && s.source.contains(" · "))) {
                enrich_at = Some(Instant::now());
            }
        } else {
            // Discord closed: find it again later
            pipe = None;
            retry_at = Instant::now() + Duration::from_secs(15);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Song {
        match std::env::var("DISCORD_SONG") {
            // (a player that tells no length, like the one in the bug report)
            Ok(t) => Song { video_url:None, avatar:None, title: t, artist: std::env::var("DISCORD_ARTIST").unwrap_or_default(), source: "YouTube Music".into(), position: 63.0, duration: 0.0, at: Instant::now() },
            Err(_) => Song { video_url:None, avatar:None, title: "Evening over the hills".into(), artist: "The Paper Lanterns".into(), source: "Spotify".into(), position: 30.0, duration: 200.0, at: Instant::now() },
        }
    }

    #[test]
    fn a_card_sent_again_keeps_the_time() {
        let start = |s: &Song| activity(s, &Found::default())["timestamps"]["start"].as_i64().unwrap();
        let now = song();
        // the same reading, sent 40 s later
        let Some(at) = now.at.checked_sub(std::time::Duration::from_secs(40)) else { return };
        let later = Song { at, ..now.clone() };
        assert!((start(&now) - start(&later) - 40_000).abs() < 200);
    }

    #[test]
    fn the_line_being_sung_goes_under_the_name() {
        let plain = || activity(&song(), &Found::default());
        let a = with_line(plain(), &song(), " a line of the song ");
        assert_eq!((&a["details"], &a["state"], &a["status_display_type"]), (&json!("Evening over the hills · The Paper Lanterns"), &json!("a line of the song"), &json!(1)));
        assert_eq!(with_line(plain(), &song(), &"ế".repeat(300))["state"].as_str().unwrap().chars().count(), 127);
        // no words now: the title again; a video never has a line
        assert_eq!(with_line(plain(), &song(), "")["status_display_type"], 2);
        let clip = Song { source: "YouTube · Chrome".into(), ..song() };
        assert_eq!(with_line(activity(&clip, &Found::default()), &clip, "a line")["state"], "YouTube");
    }

    /// A frame is its kind and length (little-endian) and then the JSON.
    #[test]
    fn independent_discord_switches(){
        let mut clip=song();
        let keys=["DiscordOn","DiscordMusic","DiscordYTMusic","DiscordSoundCloud","DiscordYouTube","DiscordTikTok","DiscordFacebook","DiscordInstagram"];
        for mask in 0..256u32 {
            let settings=|key:&str,_:bool|mask & 1<<keys.iter().position(|k|*k==key).unwrap() !=0;
            for (source,bit) in [("YouTube · Chrome",4),("TikTok · Edge",5),("TikTok",5),("YouTube",4),("YouTube Music",2),("YouTube Music · Edge",2),("Spotify",1),
                ("SoundCloud · Cốc Cốc",3),("Facebook · Edge",6),("Instagram · Edge",7),("Chrome",99),("Cốc Cốc",99)]{
                clip.source=source.into();
                // the source's own switch, and Discord itself
                let want=bit<99 && mask&1!=0 && mask&1<<bit!=0;
                assert_eq!(clip.allowed_by(settings),want,"{source} / {mask}");
            }
        }
    }

    #[test]
    fn youtube_and_music_are_distinct() {
        let mut clip=song();
        assert!(!clip.video());
        clip.source="YouTube · Chrome".into();
        assert!(clip.video());
        let a=activity(&clip,&Found{video:Some("https://youtu.be/ab_cd-12345?si=abc".into()),..Found::default()});
        assert_eq!(a["type"],3);
        assert_eq!(a["state"],"YouTube");
        assert_eq!(a["details"],clip.title);
        assert_eq!(a["buttons"][0]["url"],"https://www.youtube.com/watch?v=ab_cd-12345");
        assert_eq!(a["assets"]["large_image"],"https://i.ytimg.com/vi/ab_cd-12345/hqdefault.jpg");
        assert_eq!((a["assets"]["large_url"].as_str(),a["state_url"].as_str()),(Some("https://www.youtube.com/watch?v=ab_cd-12345"),Some("https://www.youtube.com/watch?v=ab_cd-12345")));
    }

    #[test]
    fn tiktok_shares_title_and_only_the_video_permalink() {
        let mut clip=song();
        clip.source="TikTok · Edge".into();
        clip.title="Mèo con".into();
        let link="https://www.tiktok.com/@abc/video/7420123456789012345";
        let a=activity(&clip,&Found{video:Some(format!("{link}?tracking=1")),..Found::default()});
        assert_eq!(a["type"],3);
        assert_eq!(a["details"],"Mèo con");
        assert_eq!(a["buttons"][0]["url"],link);
        assert_eq!(a["details_url"],link);
        for video in [None,Some("https://www.youtube.com/".into())]{
            let b=activity(&clip,&Found{video,..Found::default()});
            assert!(b.get("buttons").is_none() && b.get("details_url").is_none());
        }
    }

    #[test]
    fn frames() {
        let f = frame(1, &json!({"a": 1}));
        assert_eq!(&f[..4], &1u32.to_le_bytes());
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
        let a = activity(&song(), &Found { cover: Some("https://x/y.jpg".into()), video: Some("https://v".into()), length: None });
        assert_eq!(a["details_url"], "https://v");
        assert_eq!(artist("GREY D - Topic"), "GREY D");
        // YouTube's page, its cut in the middle of a letter or not
        for pad in 0..4 {
            let page = format!("{{\"videoId\":\"dQw4w9WgXcQ\",\"lengthText\":{{\"simpleText\":\"3:35\"}}{}{}", "x".repeat(pad), "ế".repeat(9000));
            assert_eq!(first_video(&page), Some(("dQw4w9WgXcQ".into(), Some(215.0))));
        }
        assert_eq!(clock_secs("3:35"), Some(215.0));
        assert_eq!(clock_secs("1:02:03"), Some(3723.0));
        assert_eq!(a["type"], 2);
        assert_eq!(a["details"], "Evening over the hills");
        assert_eq!(a["state"], "The Paper Lanterns");
        assert_eq!(a["assets"]["large_image"], "https://x/y.jpg");
        let t = &a["timestamps"];
        assert_eq!(t["end"].as_i64().unwrap() - t["start"].as_i64().unwrap(), 200_000);
        // a one-letter title is padded to Discord's least
        let short = activity(&Song { video_url:None, avatar:None, title: "A".into(), ..song() }, &Found::default());
        assert_eq!(clean("Lạc Trôi (Official MV) | Sơn Tùng"), "Lạc Trôi Sơn Tùng");
        assert_eq!(clean("Sơn Tùng M-TP | Chúng Ta Của Hiện Tại | Official MV"), "Sơn Tùng M-TP Chúng Ta Của Hiện Tại");
        assert_eq!(short["details"].as_str().unwrap().chars().count(), 3);
    }

    /// On the real Discord running here: the song shows for 20 s, then goes.
    #[test]
    #[ignore = "talks to the Discord app"]
    fn real_discord() {
        let mut p = connect().expect("Discord running");
        let s = song();
        let found = lookup(&s);
        println!("found: {found:?}");
        let msg = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity(&s, &found) }, "nonce": "1" });
        p.write_all(&frame(1, &msg)).unwrap();
        let (_, v) = read_frame(&mut p).unwrap();
        println!("{v}");
        assert_ne!(v["evt"], "ERROR", "{v}");
        std::thread::sleep(Duration::from_secs(std::env::var("DISCORD_HOLD").ok().and_then(|s| s.parse().ok()).unwrap_or(20)));
    }
}

/// A TikTok account name as in its link (letters, digits, "_" and "."), not "TikTok" itself.
fn tiktok_account(a: &str) -> bool {
    (2..=32).contains(&a.len()) && !a.eq_ignore_ascii_case("tiktok") && a.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
}

#[cfg(test)]
mod tiktok_card_tests {
    use super::*;
    #[test]
    fn a_tiktok_account_gets_its_picture_and_links() {
        let s = Song { video_url: None, avatar: None, title: "Thế giới ngoài kia đang chờ m mà bro".into(), artist: "thichdiphuotvl".into(), source: "TikTok · Edge".into(), position: 3.0, duration: 0.0, at: Instant::now() };
        let a = activity(&s, &Found::default());
        assert_eq!(a["state"], "TikTok");
        assert_eq!(a["details_url"], "https://www.tiktok.com/@thichdiphuotvl");
        assert_eq!(a["assets"]["large_image"], "https://unavatar.io/tiktok/thichdiphuotvl");
        // the account's picture on TikTok's own servers, when it was found
        let a = activity(&s, &Found { cover: Some("https://p16.tiktokcdn.com/c.jpg".into()), ..Found::default() });
        assert_eq!(a["assets"]["large_image"], "https://p16.tiktokcdn.com/c.jpg");
        let reel = Song { avatar: None, title: "Xem Full tại YT".into(), artist: "Hà Nhân Vietsub".into(), source: "Facebook · Edge".into(), ..s.clone() };
        let link = "https://www.facebook.com/reel/1140989558585661";
        let a = activity(&reel, &Found { video: Some(link.into()), ..Found::default() });
        assert_eq!((a["details"].as_str(), a["state"].as_str(), a["state_url"].as_str()), (Some("Xem Full tại YT"), Some("Facebook · Hà Nhân Vietsub"), Some(link)));
        assert!(a["assets"].is_null());
        let v = "https://www.tiktok.com/@thichdiphuotvl/video/7716566590619176210";
        let a = activity(&s, &Found { video: Some(v.into()), ..Found::default() });
        assert_eq!(a["details_url"], v);
        assert_eq!((a["state_url"].as_str(), a["assets"]["large_url"].as_str()), (Some(v), Some(v)));
        assert!(a["timestamps"].is_null());
        let a = activity(&Song { duration: 20.0, ..s.clone() }, &Found::default());
        assert_eq!(a["timestamps"]["end"].as_i64().unwrap() - a["timestamps"]["start"].as_i64().unwrap(), 20_000);
        // the page's title, no account: as before
        let a = activity(&Song { artist: String::new(), ..s }, &Found::default());
        assert!(a["assets"].is_null());
        assert!(!tiktok_account("TikTok") && !tiktok_account("a b"));
    }
}


/// Discord's time bar from where it is and how long it is (0: not known, only the time since).
fn times(position: f64, length: f64) -> Value {
    let start = now_ms() - (position * 1000.0) as i64;
    if length > 0.0 && position <= length + 2.0 {
        json!({ "start": start, "end": start + (length * 1000.0) as i64 })
    } else {
        json!({ "start": start })
    }
}

