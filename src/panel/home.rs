//! The home tab: the music card (or the wide mini player with lyrics) and what sits around it.

use super::*;


pub fn weather_icon(wt: &weather::Weather) -> char {
    match wt.code {
        0 | 1 if !wt.day => IC_MOON,
        0 | 1 => IC_SUN,
        _ => IC_CLOUD,
    }
}

pub(super) fn home_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let info = cx.info;
    // music on: the island opened wide, a player on the left and the lyrics on the right
    if w > 420.0 && cx.music.home_wide && !(cx.music.big && info.media.is_some()) {
        return home_wide(c, cx, (x, y, w, h), a, hits);
    }
    if w > 420.0 {
        if let Some(m) = &info.media {
            // the card's own height, in the middle of a taller panel
            let natural = super::MUSIC_PANEL_H - super::TOP_BAR - super::PAD + 4.0;
            let extra = ((h - natural) / 2.0).max(0.0).floor();
            return music_wide(c, cx, m, (x, y + extra, w, h - 2.0 * extra), a, hits);
        }
    }
    // one header: the clock on the left; weather, battery and the mic / camera dots on the right
    c.text(&info.clock, x, y - 3.0, 30.0, 0.0, 0.0, WHITE, a);
    let head = y + 15.0;
    let mut right = x + w;
    if let Some(b) = info.battery {
        let col = if b.charging { GREEN } else { WHITE };
        let txt = format!("{}%", b.percent);
        c.text(&txt, right, head, 13.0, 1.0, 0.5, col, a * 0.8);
        right -= c.text_width(&txt, 13.0) + 14.0;
    }
    if let Some(wt) = &cx.weather {
        let t = format!("{:.0}°", wt.temp);
        c.text(&t, right, head, 13.0, 1.0, 0.5, WHITE, a * 0.8);
        right -= c.text_width(&t, 13.0) + 12.0;
        ic(c, weather_icon(wt), "", right, head, 14.0, WHITE, a * 0.8);
        right -= 22.0;
    }
    crate::draw_dots(c, info, right, head, a);
    let (yy, mm, dd, dow) = info.ymd;
    let date = i18n::date_line(yy, mm, dd, dow);
    let line = y + 43.0;
    c.rrect(x,line-10.,22.,20.,10.,cx.accent,a*(0.16+0.22*cx.hv(Hit::GreetingReplay)));
    ic(c,'\u{E768}',">",x+11.,line,10.,cx.accent,a);
    hits.add(x,line-10.,22.,20.,Hit::GreetingReplay);
    c.text(&date, x+28., line, 12.5, 0.0, 0.5, WHITE, a * 0.55);

    // Bluetooth battery: the weakest device on the date line, "+N" for the others
    if let Some((name, pct)) = cx.bt.first() {
        let col = if *pct < crate::bt::LOW { RED } else { WHITE };
        let more = if cx.bt.len() > 1 { format!("  +{}", cx.bt.len() - 1) } else { String::new() };
        let tail = format!("{pct}%{more}");
        let room = w - c.text_width(&date, 12.5) - c.text_width(&tail, 12.0) - 68.0;
        let name = c.fit(name, 12.0, room.max(30.0));
        let tw = c.text_width(&tail, 12.0);
        c.text(&tail, x + w, line, 12.0, 1.0, 0.5, col, a * 0.8);
        let nx = x + w - tw - 6.0;
        c.text(&name, nx, line, 12.0, 1.0, 0.5, WHITE, a * 0.55);
        ic(c, IC_HEADSET, "", nx - c.text_width(&name, 12.0) - 10.0, line, 12.0, WHITE, a * 0.55);
    }

    // the music, in a card
    let top = y + 58.0;
    let bottom = (y + h).max(top + 170.0);
    c.rrect(x - 4.0, top, w + 8.0, bottom - top, 16.0, WHITE, a * 0.06);
    let Some(m) = &info.media else {
        let mid = (top + bottom) / 2.0;
        c.text(tr("Nothing playing", "Không có nhạc đang phát"), x + w / 2.0, mid, 13.0, 0.5, 0.5, WHITE, a * 0.4);
        return;
    };
    let (x, w) = (x + 8.0, w - 16.0);
    // album art beside the title, when the player provides it
    let tx = if let Some(px) = &m.cover {
        c.cover(px, crate::sys::COVER_PX, x, top + 12.0, 44.0, 44.0, 10.0, a);
        x + 56.0
    } else {
        x
    };
    let title = c.fit(&m.title, 15.0, x + w - tx);
    // the player (Spotify, YouTube Music…) on the right of the artist line
    let pw = player_row(c, cx, m, x + w, top + 45.0, a, hits);
    let artist = c.fit(&m.artist, 12.5, x + w - tx - pw - 8.0);
    c.text(&title, tx, top + 26.0, 15.0, 0.0, 0.5, WHITE, a);
    c.text(&artist, tx, top + 45.0, 12.5, 0.0, 0.5, WHITE, a * 0.55);
    let cy = bottom - 26.0;
    let by = cy - 50.0;
    lyrics_toggle(c,cx,x+w-9.,top+76.,a,hits);
    if let Some(l) = &cx.lyric {
        let w=w-30.;
        // lines roll up like a music app's lyrics: the sung line leaves upward, the next one
        // rises into its place (growing, turning green), and a new next line comes up from below.
        // A lone "♪" (a break in the song) is left out.
        let clean = |s: &str| if s.trim() == "♪" { String::new() } else { s.to_string() };
        let (old, cur, next) = (clean(&l.old), clean(&l.cur), clean(&l.next));
        let p = l.p;
        let (ltop, low) = (top + 72.0, top + 92.0);
        if p < 1.0 && !old.is_empty() {
            let old = c.fit(&old, 14.0, w);
            c.text(&old, x, ltop - 12.0 * p, 14.0, 0.0, 0.0, GREEN, a * 0.95 * (1.0 - p) * (1.0 - p));
        }
        let size = 12.0 + 2.0 * p;
        let cur = c.fit(&cur, 14.0, w); // cut at its final size, so the "…" stays put while it grows
        // karaoke: the sung part green, the rest still white
        let al = a * mix(0.4, 0.95, p);
        c.text_sweep(&cur, x, low + (ltop - low) * p, size, 0.0, 0.0, (WHITE, al * 0.6), (mix_rgb(WHITE, GREEN, p), al), l.k);
        if low + 14.0 + 14.0 < by {
            let next = c.fit(&next, 12.0, w);
            c.text(&next, x, low + 14.0 * (1.0 - p), 12.0, 0.0, 0.0, WHITE, a * 0.4 * p);
        }
    }
    if m.duration > 0.0 {
        // while dragging, show where it will jump to
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 7.0 } else { 4.0 };
        let ty = by + 2.5 - th / 2.0;
        c.rrect(x, ty, w, th, th / 2.0, WHITE, a * 0.18);
        c.rrect(x, ty, (w * frac).max(th), th, th / 2.0, WHITE, a * 0.9);
        if active {
            c.circle(x + w * frac, by + 2.5, 6.5, WHITE, a);
        }
        hits.add(x - 6.0, by - 10.0, w + 12.0, 25.0, Hit::Seek);
        // where the song is: click it and type a time (m:ss) to jump there
        num_field(c, cx, N_SEEK, &crate::mmss(pos), (x, by + 15.5), 0.0, 11.0, 0.45, a, hits);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x + w, by + 10.0, 11.0, 1.0, 0.0, WHITE, a * 0.45);
    }
    // volume right in the music card: speaker to mute, slider to set
    let muted = cx.audio.muted;
    let (vx, vw) = (x + w - 80.0, 52.0);
    slider(c, cx, vx, cy, vw, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    let sx = x + w - 10.0;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 15.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 14.0, if muted { RED } else { WHITE }, a * 0.8);
    hits.add(sx - 16.0, cy - 16.0, 32.0, 32.0, Hit::VolumeMute);
    transport(c,cx,m,x+(w-88.)/2.,cy,39.,a,hits);
}

fn lyrics_toggle(c:&mut Canvas,cx:&Ctx,x:f32,y:f32,a:f32,hits:&mut Hits){
    let hidden=cx.lyrics_hidden;
    let hit=Hit::LyricsHide(!hidden);
    let hv=cx.hv(hit);
    if hv>0. {
        let text=if hidden{tr("Show lyrics","Hiện lời")}else{tr("Hide lyrics","Ẩn lời")};
        let w=c.text_width(text,11.)+16.;
        c.rrect(x-w-17.,y-10.,w,20.,7.,[23,24,31],a*hv);
        c.text(text,x-w/2.-17.,y,11.,0.5,0.5,WHITE,a*hv);
    }
    ic(c,if hidden{'\u{e7b3}'}else{IC_HIDE},"L",x,y,14.,if hidden{cx.accent}else{WHITE},a*(0.7+0.3*hv));
    hits.add(x-12.,y-12.,24.,24.,hit);
}

/// Opens the lyrics over the whole screen.
fn stage_button(c: &mut Canvas, cx: &Ctx, x: f32, y: f32, a: f32, hits: &mut Hits) {
    let hv = cx.hv(Hit::Stage);
    if hv > 0.0 {
        let text = tr("Full screen", "Toàn màn hình");
        let w = c.text_width(text, 11.0) + 16.0;
        c.rrect(x - w - 17.0, y - 10.0, w, 20.0, 7.0, [23, 24, 31], a * hv);
        c.text(text, x - w / 2.0 - 17.0, y, 11.0, 0.5, 0.5, WHITE, a * hv);
    }
    ic(c, '\u{E740}', "F", x, y, 12.0, WHITE, a * (0.7 + 0.3 * hv));
    hits.add(x - 12.0, y - 12.0, 24.0, 24.0, Hit::Stage);
}

fn shuffle(c:&mut Canvas,cx:&Ctx,m:&crate::sys::Media,x:f32,y:f32,a:f32,hits:&mut Hits){
    let hit=Hit::Media(MediaCmd::Shuffle);
    let on=m.shuffle==Some(true);
    if on || cx.hv(hit)>0. {c.circle(x,y,12.,cx.accent,a*(0.18+0.1*cx.hv(hit)));}
    ic(c,'\u{e8b1}',"S",x,y,15.,if on{cx.accent}else{WHITE},a*if on{1.0}else{0.84});
    hits.add(x-13.,y-13.,26.,26.,hit);
    if let Some(n)=crate::sys::shuffle::notice(){
        let text=n.text();
        let w=c.text_width(text,11.)+20.;
        let left=if x>300. {x+12.-w} else {x-16.};
        c.rrect(left,y-40.,w,24.,8.,[35,34,46],a);
        c.text(text,left+w/2.,y-28.,11.,0.5,0.5,WHITE,a);
    }
}

fn transport(c:&mut Canvas, cx:&Ctx, m:&crate::sys::Media, mid:f32, cy:f32, step:f32, a:f32, hits:&mut Hits) {
    let half=(step/2.).min(19.);
    for (i,cmd) in [MediaCmd::Prev, MediaCmd::Toggle, MediaCmd::Next].into_iter().enumerate() {
        let x=mid+(i as f32-1.)*step;
        let hit=Hit::Media(cmd);
        let hv=cx.hv(hit);
        let k=super::bump(cx,hit)*(1.+0.05*hv);
        if cmd==MediaCmd::Toggle {
            let radius=(half-1.).min(18.)*k;
            c.circle(x,cy,radius,WHITE,a);
            let ink=[19,19,28];
            let s=radius/17.;
            if m.playing {
                for dx in [-4.,4.] {
                    c.rrect(x+(dx-1.9)*s,cy-6.6*s,3.8*s,13.2*s,1.6*s,ink,a);
                }
            } else {
                c.poly(&[(x-4.6*s,cy-7.*s),(x-4.6*s,cy+7.*s),(x+7.3*s,cy)],ink,a);
            }
        } else {
            if hv>0. {c.circle(x,cy,half-1.,WHITE,a*0.11*hv);}
            crate::icon(c,cmd,m.playing,x,cy,a,0.96*k);
        }
        hits.add(x-half,cy-18.,2.*half,36.,hit);
    }
    for (ahead,x) in [(false,mid-step*2.),(true,mid+step*2.)]{
        let hit=Hit::Skip(ahead);
        let hv=cx.hv(hit);
        if hv>0. {c.circle(x,cy,half-1.,WHITE,a*0.11*hv);}
        skip_icon(c,x,cy,ahead,a*if m.duration>0.{0.9}else{0.30});
        if m.duration>0.{hits.add(x-half,cy-18.,2.*half,36.,hit);}
    }
}

/// The player on the music card, right-aligned to `right` on the line `cy`: shuffle and repeat
/// (when the player lets them change), then a chip with the player's name and color — Spotify,
/// YouTube Music, on the web or the app — which switches to the next player when several are
/// open. Returns how wide it is.
fn player_row(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, right: f32, cy: f32, a: f32, hits: &mut Hits) -> f32 {
    if m.source.is_empty() {
        shuffle(c,cx,m,right-13.,cy,a,hits);
        return 26.;
    }
    let low = m.source.to_ascii_lowercase();
    let brand: Rgb = if low.starts_with("spotify") {
        [30, 215, 96]
    } else if low.starts_with("youtube") {
        [255, 68, 68]
    } else if m.is_tiktok() {
        [37, 230, 218]
    } else {
        [160, 160, 170]
    };
    let many = m.players > 1;
    let name = c.fit(&m.source, 10.5, 86.0);
    let cw = c.text_width(&name, 10.5) + if many { 34.0 } else { 20.0 };
    let x0 = right - cw;
    let hit = Hit::Media(MediaCmd::Switch);
    let hv = if many { cx.hv(hit) } else { 0.0 };
    c.rrect(x0, cy - 9.0, cw, 18.0, 9.0, WHITE, a * mix(0.08, 0.16, hv));
    c.circle(x0 + 9.0, cy, 3.0, brand, a);
    c.text(&name, x0 + 16.0, cy, 10.5, 0.0, 0.5, WHITE, a * 0.75);
    if many {
        ic(c, '\u{E8AB}', "\u{21C4}", right - 10.0, cy, 9.5, WHITE, a * 0.6);
        hits.add(x0 - 2.0, cy - 12.0, cw + 4.0, 24.0, hit);
    }
    let mut bx=x0-14.;
    if let Some(mode)=m.repeat {
        let hit=Hit::Media(MediaCmd::Repeat);
        if cx.hv(hit)>0. {c.circle(bx,cy,11.,WHITE,a*0.14*cx.hv(hit));}
        ic(c,if mode==1{'\u{e8ed}'}else{'\u{e8ee}'},"R",bx,cy,13.,if mode>0{brand}else{WHITE},a*if mode>0{1.}else{0.55});
        hits.add(bx-12.,cy-12.,24.,24.,hit);
        bx-=26.;
    }
    shuffle(c,cx,m,bx,cy,a,hits);
    bx-=26.;
    right - (bx + 12.0)
}

/// The wide music panel: the cover (the player's badge on its corner), the title and the artist
/// in the album's color; on the right ⏪ ⏯ ⏩ over the volume. Under them a seek bar across the
/// whole width, the part played a wave that moves with the song, the time played and the time
/// left below it; then the line being sung, centered, and the next one dim under it.
fn music_wide(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = super::mix_rgb(cx.accent, WHITE, 0.25);
    let cs = 84.0;
    let y = y - 4.0;
    // the cover, rounded, and the badge on its corner
    if let Some(px) = &m.cover {
        c.cover(px, crate::sys::COVER_PX, x, y, cs, cs, 14.0, a);
    } else {
        c.rrect(x, y, cs, cs, 14.0, acc, a * 0.25);
        ic(c, '\u{EC4F}', "", x + cs / 2.0, y + cs / 2.0, 28.0, acc, a);
    }
    let (bx, by) = (x + cs - 6.0, y + cs - 6.0);
    c.circle(bx, by, 13.5, [24, 22, 30], a);
    c.circle(bx, by, 11.0, acc, a);
    ic(c, '\u{EC4F}', "", bx, by, 11.0, [40, 24, 20], a);
    if cx.music.home_wide {
        // opened from the wide Home page: the cover takes you back to it
        let hit = Hit::MusicBig(false);
        let hv = cx.hv(hit);
        if hv > 0.0 {
            c.rrect(x, y, cs, cs, 14.0, BLACK, a * 0.55 * hv);
            ic(c, '\u{E73F}', "<", x + cs / 2.0, y + cs / 2.0, 18.0, WHITE, a * hv);
        }
        hits.add(x, y, cs, cs, hit);
    }

    // Center the transport row and volume track together.
    let right=x+w-6.;
    let cy=y+26.;
    let play_x=right-84.;
    transport(c,cx,m,play_x,cy,38.,a,hits);
    let vy = cy + 44.0;
    let muted = cx.audio.muted;
    let vx = play_x - 96.;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(vx, vy, 12.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", vx, vy, 11.0, if muted { RED } else { WHITE }, a * 0.6);
    hits.add(vx - 13.0, vy - 13.0, 26.0, 26.0, Hit::VolumeMute);
    {
        let (sx,sw)=(play_x-76.,152.);
        let v = if muted { 0.0 } else { cx.volume };
        let hov = cx.hv(Hit::Volume);
        let th = mix(4.0, 6.0, hov);
        c.rrect(sx, vy - th / 2.0, sw, th, th / 2.0, WHITE, a * 0.22);
        if v > 0.0 {
            c.rrect(sx, vy - th / 2.0, (sw * v).max(th), th, th / 2.0, acc, a);
        }
        c.circle(sx + sw * v, vy, mix(6.0, 7.0, hov), WHITE, a);
        hits.add(sx - 6.0, vy - 14.0, sw + 12.0, 28.0, Hit::Volume);
    }

    // the title and the artist between the cover and the buttons
    let tx = x + cs + 18.0;
    let room = play_x - 111. - tx;
    let title = c.fit(&m.title, 17.0, room);
    bold(c, &title, tx, y + 26.0, 17.0, 0.0, 0.5, WHITE, a);
    let artist = c.fit(&m.artist, 12.5, room);
    c.text(&artist, tx, y + 50.0, 12.5, 0.0, 0.5, acc, a);
    crate::draw_dots(c, cx.info, tx + c.text_width(&artist, 12.5) + 14.0, y + 50.0, a);
    // the player (Spotify, YouTube Music…), small, under the artist
    if !m.source.is_empty() {
        let name = c.fit(&m.source, 10.5, 86.0);
        let pw = c.text_width(&name, 10.5) + if m.players > 1 { 34.0 } else { 20.0 };
        // (shuffle and repeat, when there, come first: the whole row starts under the artist)
        let icons = 1.0 + m.repeat.is_some() as u8 as f32;
        player_row(c, cx, m, tx + pw + icons * 26.0, y + 72.0, a, hits);
    } else {shuffle(c,cx,m,tx+12.,y+72.,a,hits);}

    // the seek bar: a wave up to where the song is, a white tick there, a thin line after
    let sy = y + cs + 24.0;
    let (l0, l1) = (x, x + w);
    if m.duration > 0.0 {
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let px = l0 + (l1 - l0) * frac;
        c.line(px, sy, l1, sy, if active { 3.0 } else { 2.0 }, WHITE, a * 0.22);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 1_000_000) as f32 / 1000.0);
        let phase = if m.playing { t * 5.0 } else { 0.0 };
        let amp = if m.playing { 3.2 } else { 1.2 };
        let mut pts = Vec::new();
        let mut wx = l0;
        while wx < px {
            // the wave flattens toward the tick so it meets it at the middle
            let fade = ((px - wx) / 14.0).min(1.0);
            pts.push((wx, sy + amp * fade * ((wx - l0) * 0.42 - phase).sin()));
            wx += 1.5;
        }
        pts.push((px, sy));
        if pts.len() > 1 {
            c.polyline(&pts, 2.6, acc, a);
        }
        let th = if active { 20.0 } else { 16.0 };
        c.rrect(px - 2.0, sy - th / 2.0, 4.0, th, 2.0, WHITE, a);
        hits.add(l0 - 6.0, sy - 14.0, l1 - l0 + 12.0, 28.0, Hit::Seek);
        bold(c, &crate::mmss(pos), l0, sy + 20.0, 11.5, 0.0, 0.5, WHITE, a * 0.75);
        bold(c, &format!("-{}", crate::mmss(m.duration - pos)), l1, sy + 20.0, 11.5, 1.0, 0.5, WHITE, a * 0.75);
    }

    // the lyrics, centered: the line being sung (karaoke-lit), the next one dim
    let ly = sy + 44.0;
    let mid = x + w / 2.0;
    if !cx.lyrics_hidden {match &cx.lyric {
        Some(l) if !l.cur.trim().is_empty() || !l.next.trim().is_empty() => {
            let clean = |s: &str| if s.trim() == "\u{266a}" { String::new() } else { s.to_string() };
            let (cur, next) = (clean(&l.cur), clean(&l.next));
            let p = l.p.clamp(0.0, 1.0);
            let lift = 8.0 * (1.0 - p);
            let cur = c.fit(&cur, 14.5, w - 168.0);
            let cw = c.text_width(&cur, 14.5);
            let lo = (WHITE, a * 0.45 * p);
            let hi = (WHITE, a * p);
            c.text_sweep(&cur, mid - cw / 2.0, ly + lift, 14.5, 0.0, 0.5, lo, hi, l.k);
            c.text_sweep(&cur, mid - cw / 2.0 + 0.45, ly + lift, 14.5, 0.0, 0.5, (WHITE, lo.1 * 0.8), (WHITE, hi.1 * 0.8), l.k);
            if ly + 20.0 < y + h + 10.0 {
                let next = c.fit(&next, 12.0, w - 168.0);
                c.text(&next, mid, ly + 20.0 + lift, 12.0, 0.5, 0.5, WHITE, a * 0.45 * p);
            }
            if l.jump {
                hits.add(x + 84.0, ly - 12.0, w - 168.0, 24.0, Hit::LyricJump(0));
                hits.add(x + 84.0, ly + 12.0, w - 168.0, 22.0, Hit::LyricJump(1));
            }
        }
        _ => c.text(tr("No lyrics for this song", "Bài này chưa có lời"), mid, ly + 8.0, 12.0, 0.5, 0.5, WHITE, a * 0.35),
    }
    }
    let hy = ly + 8.0;
    stage_button(c, cx, x + w - 36.0, hy, a, hits);
    lyrics_toggle(c,cx,x+w-10.,hy,a,hits);
    // the lyrics too early or late for this recording: − sync + at the left end, shown on hover
    if let Some(l) = cx.lyric.as_ref().filter(|l| l.jump) {
        let near = [Hit::LyricShift(false), Hit::LyricShift(true), Hit::LyricNow].iter().map(|h| cx.hv(*h)).fold(0.0, f32::max);
        let on = if l.shift.abs() < 0.01 { 0.0 } else { 1.0 };
        let k = near.max(on).max(0.35);
        let (mx_, px_) = (x + 8.0, x + 66.0);
        for (bx, sooner) in [(mx_, false), (px_, true)] {
            let hit = Hit::LyricShift(sooner);
            c.circle(bx, hy, 9.0, WHITE, a * mix(0.06, 0.18, cx.hv(hit)) * k);
            c.text(if sooner { "+" } else { "\u{2212}" }, bx, hy - 0.5, 12.0, 0.5, 0.5, WHITE, a * 0.7 * k);
            hits.add(bx - 11.0, hy - 12.0, 22.0, 24.0, hit);
        }
        let t = if l.shift.abs() < 0.01 { tr("Sync", "Khớp lời").to_string() } else { format!("{:+.1}s", l.shift) };
        // between them: pressed the moment the next line is sung, the whole song falls in step
        let now = cx.hv(Hit::LyricNow);
        c.text(&t, (px_ + mx_) / 2.0, hy, 9.5, 0.5, 0.5, WHITE, a * mix(0.6, 1.0, now) * k);
        c.text(tr("Press as the next line starts", "Bấm đúng lúc vào câu tiếp"), x - 2.0, hy + 26.0, 9.5, 0.0, 0.5, WHITE, a * 0.75 * now);
        hits.add(mx_ + 11.0, hy - 12.0, px_ - mx_ - 22.0, 24.0, Hit::LyricNow);
    }
}

/// Text a little heavier: drawn twice, a hair apart.
pub(super) fn bold(c: &mut Canvas, s: &str, x: f32, y: f32, px: f32, ha: f32, va: f32, col: Rgb, a: f32) {
    c.text(s, x, y, px, ha, va, col, a);
    c.text(s, x + 0.45, y, px, ha, va, col, a * 0.8);
}

/// The digit stays upright while the arrow reverses direction.
fn skip_icon(c:&mut Canvas,x:f32,y:f32,ahead:bool,a:f32){
    let dir=if ahead{1.}else{-1.};
    let mut path=tiny_skia::PathBuilder::new();
    for i in 0..=32 {
        let t=-0.76+5.52*i as f32/32.;
        let (px,py)=(x+dir*8.6*t.cos(),y+0.7+8.6*t.sin());
        if i==0{path.move_to(px,py);}else{path.line_to(px,py);}
    }
    if let Some(p)=path.finish(){c.stroke(&p,1.55,WHITE,a);}
    c.poly(&[(x-0.9*dir,y-11.2),(x+4.1*dir,y-7.9),(x-0.9*dir,y-4.8)],WHITE,a);
    bold(c,"5",x-0.2,y+1.,10.5,0.5,0.5,WHITE,a);
}

pub const GREETING: u8 = 90;
/// the text field of the QR list: Enter makes a QR code of it
pub const QR_EDIT: u8 = 92;
const EMPTY: u8 = 12;
pub struct Layout {
    pub slots: [u8; 8],
    pub edit: Option<usize>,
    pub drag: Option<(usize, (f32, f32), bool)>,
    pub key: String,
    /// the QR tile was clicked: it shows Scan | Make
    pub qr: bool,
}

impl Layout {
    pub fn load(key: String) -> Self {
        let saved = crate::reg::get_string(&key).unwrap_or_default();
        let slots = saved.split(',').filter_map(|v| v.parse::<u8>().ok().filter(|&i| (i as usize) < TOOLS.len()))
            .collect::<Vec<_>>().try_into().unwrap_or([0,1,2,3,4,5,6,7]);
        Self { slots, edit: None, drag: None, key, qr: false }
    }
    pub fn save(&self) {
        crate::reg::set_string(&self.key, &self.slots.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
    }
    pub fn pick(&mut self, id: u8) {
        let Some(slot) = self.edit else { return };
        if let Some(other) = self.slots.iter().position(|&i| i == id && id != EMPTY) {
            self.slots.swap(slot, other);
        } else {
            self.slots[slot] = id;
        }
        self.save();
    }
}

pub const TOOLS: [(char, &str, &str, &str); 15] = [
    ('\u{E7A8}', "[]", "Region", "Chụp vùng"),
    ('\u{E740}', "F", "Full screen", "Cả màn hình"),
    ('\u{E8D2}', "T", "Text from screen", "Chữ từ màn hình"),
    ('\u{ED14}', "Q", "QR code", "Mã QR"),
    ('\u{E790}', "C", "Color picker", "Lấy màu"),
    ('\u{E8E9}', "A", "Plain text", "Chữ trơn"),
    (IC_RECORD, "R", "Record screen", "Quay màn hình"),
    ('\u{E756}', ">", "Ask", "Hỏi nhanh"),
    ('\u{E950}', "C", "CPU", "CPU"),
    ('\u{E950}', "R", "RAM", "RAM"),
    ('\u{E83F}', "B", "Battery", "Pin"),
    (IC_PHONE, "P", "Phone", "Điện thoại"),
    ('+', "+", "Empty", "Để trống"),
    // (saved by place: new tools go after Empty)
    ('\u{F2B7}', "T", "Translate", "Dịch"),
    (crate::love::IC_HEART, "\u{2665}", "Love days", "Ngày yêu"),
];
/// ... the days together or single, counted right on the tile.
pub const LOVE: u8 = 14;

/// Each tool's own color (its icon and the square behind it), by its place in TOOLS.
fn tool_color(id: u8) -> Rgb {
    const C: [Rgb; 15] = [
        [10, 132, 255], [90, 200, 250], [48, 209, 88], [255, 214, 10], [191, 90, 242], [102, 212, 207], [255, 69, 58],
        [94, 92, 230], [255, 159, 10], [255, 55, 95], [52, 199, 89], [48, 176, 199], [152, 152, 162], [138, 180, 248], crate::love::COLOR,
    ];
    C.get(id as usize).copied().unwrap_or(WHITE)
}

/// What the left of the wide Home page can show (Settings: the chips above it).
const LEFT: [(&str, &str); 4] = [("Music", "Nhạc"), ("Recent copies", "Vừa copy"), ("Sound", "Âm lượng"), ("Saved", "Đã lưu")];

/// The wide Home page: on the left the music (or the latest copies, or the sound), a choice of
/// which above it; on the right eight tool tiles; along the bottom the pinned apps and a "+".
pub(super) fn home_wide(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let lw = 252.0;
    let (rx, rw) = (x + lw + 12.0, w - lw - 12.0);
    let top_h = 184.0;

    // ---- the left: chips choosing what shows, then a card with it
    if let Some(slot) = cx.home.edit {
        let title = format!("{} {} · {}", tr("Slot","Ô"), slot+1, tr("Drag to swap", "Kéo để đổi chỗ"));
        bold(c, &title, x+4., y+11., 11.5, 0., 0.5, WHITE, a);
        for (i, &(_,_,en,vi)) in TOOLS.iter().enumerate() {
            let px = x + (i % 2) as f32 * 127.;
            let py = y + 27. + (i / 2) as f32 * 20.;
            let hit = Hit::HomePick(i as u8);
            let on = cx.home.slots[slot] == i as u8;
            c.rrect(px,py,123.,18.,7.,if on { acc } else { WHITE },a * if on { 0.32 } else { 0.08+0.09*cx.hv(hit) });
            c.text(tr(en,vi),px+61.5,py+9.,10.5,0.5,0.5,WHITE,a*0.95);
            hits.add(px,py,123.,18.,hit);
        }
    } else {
    let mut chx = x;
    for (i, (en, vi)) in LEFT.iter().enumerate() {
        let name = tr(en, vi);
        let on = cx.music.home_left == i as u8;
        let hit = Hit::HomeLeft(i as u8);
        let cw = c.text_width(name, 11.0) + 12.0;
        c.rrect(chx, y, cw, 22.0, 11.0, WHITE, a * if on { 0.92 } else { mix(0.07, 0.15, cx.hv(hit)) });
        c.text(name, chx + cw / 2.0, y + 11.0, 11.0, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.7 });
        hits.add(chx, y - 4.0, cw, 30.0, hit);
        chx += cw + 6.0;
    }
    let (cy0, ch) = (y + 30.0, top_h - 30.0);
    c.rrect(x, cy0, lw, ch, 16.0, WHITE, a * 0.06);
    match cx.music.home_left {
        1 => left_clips(c, cx, (x, cy0, lw, ch), a, hits),
        2 => left_sound(c, cx, (x, cy0, lw, ch), a, hits),
        3 => left_qr(c, cx, (x, cy0, lw, ch), a, hits),
        _ => match &cx.info.media {
            Some(m) => left_player(c, cx, m, (x, cy0, lw, ch), a, hits),
            _ => left_clock(c, cx, (x, cy0, lw, ch), a),
        },
    }

    }
    let editing = cx.home.edit.is_some();
    let edit_x = x + lw - if editing { 50. } else { 24. };
    let edit_w = x + lw - edit_x;
    c.rrect(edit_x,y,edit_w,22.,11.,acc,a*(0.18+0.2*cx.hv(Hit::HomeEdit)));
    if editing {
        bold(c,tr("Done","Xong"),edit_x+25.,y+11.,11.,0.5,0.5,acc,a);
    } else {
        ic(c,'\u{E70F}',"*",edit_x+12.,y+11.,11.,acc,a);
    }
    hits.add(edit_x,y,edit_w,22.,Hit::HomeEdit);
    if !editing {
        let bx=edit_x-28.;
        c.rrect(bx,y,24.,22.,11.,acc,a*(0.14+0.22*cx.hv(Hit::GreetingReplay)));
        ic(c,'\u{E768}',">",bx+12.,y+11.,11.,acc,a);
        hits.add(bx,y,24.,22.,Hit::GreetingReplay);
    }
    // ---- the right: 2 × 4 tool tiles
    let (tw, th, gap) = ((rw - 8.0) / 2.0, 40.0, 8.0);
    let stats = cx.home.slots.iter().any(|i| matches!(i,8|9)).then(crate::widgets::stats).flatten();
    for (i, &id) in cx.home.slots.iter().enumerate() {
        let (code,fb,en,vi) = &TOOLS[id as usize];
        if id == EMPTY && !editing { continue; }
        let (col, row) = (i % 2, i / 2);
        let (pa, dy) = super::pop(cx, i);
        let a = a * pa;
        let (tx, ty) = (rx + col as f32 * (tw + gap), y + dy + row as f32 * (th + gap));
        if id == 3 && cx.home.qr && !editing {
            // opened: two halves, scan a code on screen | make one from the last copy
            let hw = (tw - 6.0) / 2.0;
            for (k, (scan, icon, en, vi)) in [(true, '\u{E7A8}', "Scan", "Quét"), (false, '\u{ED14}', "Make", "Tạo")].into_iter().enumerate() {
                let (bx, hit) = (tx + k as f32 * (hw + 6.0), Hit::QrTool(scan));
                c.rrect(bx, ty, hw, th, 12.0, acc, a * mix(0.2, 0.34, cx.hv(hit)));
                ic(c, icon, "Q", bx + hw / 2.0, ty + 14.0, 12.0, WHITE, a * 0.95);
                c.text(tr(en, vi), bx + hw / 2.0, ty + 30.0, 10.5, 0.5, 0.5, WHITE, a * 0.95);
                hits.add(bx, ty, hw, th, hit);
            }
            continue;
        }
        let hit = if editing { Hit::HomeSlot(i as u8) } else { Hit::Tool(id) };
        let hv = cx.hv(hit);
        c.rrect(tx, ty, tw, th, 12.0, WHITE, a * mix(0.07, 0.14, hv));
        if cx.home.edit == Some(i) { c.rrect(tx,ty,tw,th,12.,acc,a*0.25); }
        let (fl, _, _) = super::flash(cx, hit);
        if fl > 0.0 {
            c.rrect(tx, ty, tw, th, 12.0, WHITE, a * fl);
        }
        // the icon in a small tinted square (it bumps when clicked)
        let k = super::bump(cx, hit);
        let q = 26.0 * k;
        let tc = tool_color(id);
        c.rrect(tx + 20.0 - q / 2.0, ty + 20.0 - q / 2.0, q, q, 8.0 * k, tc, a * mix(0.2, 0.32, hv));
        ic(c, *code, fb, tx + 20.0, ty + 20.0, 13.0 * k, tc, a);
        let name = tr(en, vi);
        let room = tw - 44.0;
        if (8..=11).contains(&id) || id == LOVE {
            let love = (id == LOVE).then(|| crate::love::pin((cx.info.ymd.0, cx.info.ymd.1, cx.info.ymd.2))).flatten();
            let name = match &love {
                Some((crate::love::Kind::Single, ..)) => tr("Single", "Độc thân"),
                _ => name,
            };
            let value = match id {
                LOVE => love.map(|(_, n, _)| format!("{n} {}", tr("days", "ngày"))),
                8 | 9 => stats.as_ref().map(|s| format!("{:.0}%",100.*if id == 8 {s.cpu} else {s.ram})),
                10 => cx.info.battery.as_ref().map(|b| format!("{}%", b.percent)),
                _ => Some(crate::remote::battery().map(|v| format!("● {v}%"))
                    .unwrap_or_else(|| if cx.clients > 0 {tr("Online","Đã nối")} else {tr("Offline","Chưa nối")}.to_string())),
            };
            c.text(name,tx+40.,ty+12.,10.,0.,0.5,WHITE,a*0.65);
            bold(c,value.as_deref().unwrap_or("—"),tx+40.,ty+27.,11.5,0.,0.5,WHITE,a);
        } else if c.text_width(name, 11.0) <= room {
            c.text(name, tx + 40.0, ty + th / 2.0, 11.0, 0.0, 0.5, WHITE, a * 0.9);
        } else {
            // two short lines
            let l = wrap(c, name, 10.5, room, 2);
            for (k, ln) in l.iter().enumerate() {
                c.text(ln, tx + 40.0, ty + th / 2.0 + (k as f32 - (l.len() as f32 - 1.0) / 2.0) * 12.0, 10.5, 0.0, 0.5, WHITE, a * 0.9);
            }
        }
        hits.add(tx, ty, tw, th, hit);
    }

    // ---- the bottom: the pinned apps, then "+"
    let by = y + top_h + 12.0;
    let bh = 52.0;
    c.rrect(x, by, w, bh, 16.0, WHITE, a * 0.06);
    if editing {
        let message = crate::reg::get_string("GreetingText").unwrap_or_default();
        c.text(tr("Personal greeting · Enter to save, clear for random", "Lời chào riêng · Enter để lưu, để trống cho ngẫu nhiên"),x+14.,by+13.,10.5,0.,0.5,WHITE,a*0.65);
        super::widget::edit_text(c,cx,GREETING,&message,tr("Type a name or greeting…","Nhập tên hoặc lời chào…"),(x+14.,by+34.,w-144.),12.,1.,a,hits);
        let bx=x+w-116.;
        c.rrect(bx,by+12.,106.,28.,12.,acc,a*(0.18+0.2*cx.hv(Hit::GreetingReplay)));
        c.text(tr("Play greeting","Xem lời chào"),bx+53.,by+26.,12.,0.5,0.5,acc,a);
        hits.add(bx,by+12.,106.,28.,Hit::GreetingReplay);
        return;
    }
    let step = 50.0;
    let mut px = x + 10.0;
    let mid = by + bh / 2.0;
    // like a dock: the icons near the pointer grow (most under it, less a step or two away),
    // fading in and out with the row's hover
    let row_hv = (0..cx.pins.len()).map(|i| cx.hv(Hit::AppPin(i)).max(cx.hv(Hit::AppPinDel(i)))).fold(0.0, f32::max);
    let near = cx.mouse.filter(|m| m.1 >= by - 6.0 && m.1 <= by + bh + 6.0).map(|m| m.0);
    for (i, p) in cx.pins.iter().enumerate() {
        let hit = Hit::AppPin(i);
        let hv = cx.hv(hit).max(cx.hv(Hit::AppPinDel(i)));
        let (pa, dy) = super::pop(cx, TOOLS.len() + i);
        let a = a * pa;
        let grow = near.map_or(0.0, |mx| {
            let d = (1.0 - ((mx - (px + 20.0)).abs() / (step * 2.2)).min(1.0)).max(0.0);
            d * d * (3.0 - 2.0 * d)
        }) * row_hv;
        // opened: a hop up, a smaller one, then still (like a dock's bounce)
        let hop = cx.hop.filter(|h| h.0 == i).map_or(0.0, |(_, t)| {
            let t = t / crate::HOP_SECS;
            if t < 0.55 {
                -(std::f32::consts::PI * t / 0.55).sin() * 13.0
            } else if t < 1.0 {
                -(std::f32::consts::PI * (t - 0.55) / 0.45).sin() * 5.0
            } else {
                0.0
            }
        });
        if hv > 0.0 {
            c.rrect(px - 2.0, mid - 22.0 + dy, 44.0, 44.0, 12.0, WHITE, a * 0.12 * hv);
        }
        // it grows up from its foot
        let s = 32.0 * (1.0 + 0.3 * grow);
        let foot = mid + 16.0 + dy + hop;
        match &p.icon {
            Some(icon) => c.image_wh(&icon.2, icon.0, icon.1, px + 20.0 - s / 2.0, foot - s, s, s, 0.0, a),
            None => {
                c.rrect(px + 20.0 - s / 2.0, foot - s, s, s, 9.0 * s / 32.0, acc, a * 0.3);
                let first: String = p.name.chars().take(1).collect();
                c.text(&first, px + 20.0, foot - s / 2.0, 14.0 * s / 32.0, 0.5, 0.5, WHITE, a * 0.9);
            }
        }
        hits.add(px - 4.0, by, 48.0, bh, hit);
        if hv > 0.0 {
            // the app's name above, a small × in the corner to take it off
            let nw = c.text_width(&p.name, 10.0) + 12.0;
            c.rrect(px + 20.0 - nw / 2.0, by - 20.0, nw, 17.0, 8.5, BLACK, a * 0.85 * hv);
            c.text(&p.name, px + 20.0, by - 11.5, 10.0, 0.5, 0.5, WHITE, a * hv);
            let (dx, dy) = (px + 38.0, mid - 18.0);
            let dh = cx.hv(Hit::AppPinDel(i));
            c.circle(dx, dy, 7.5, if dh > 0.0 { RED } else { [90, 90, 96] }, a * hv);
            ic(c, IC_X, "x", dx, dy, 7.0, WHITE, a * hv);
            hits.add(dx - 9.0, dy - 9.0, 18.0, 18.0, Hit::AppPinDel(i));
        }
        px += step;
    }
    if cx.pins.len() < crate::pins::MAX {
        let hit = Hit::AppPinAdd;
        let hv = cx.hv(hit);
        c.rrect(px + 4.0, mid - 16.0, 32.0, 32.0, 10.0, WHITE, a * mix(0.08, 0.18, hv));
        c.text("+", px + 20.0, mid - 1.0, 18.0, 0.5, 0.5, WHITE, a * 0.8);
        hits.add(px - 4.0, by, 48.0, bh, hit);
        if cx.pins.is_empty() {
            c.text(tr("Pin your apps here", "Ghim app hay dùng vào đây"), px + 50.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.45);
        }
    }
    // the date on the right end of the row
    let (yy, mm, dd, dow) = cx.info.ymd;
    if yy != 0 && px + 60.0 < x + w - 120.0 {
        c.text(&cx.info.clock, x + w - 14.0, mid - 8.0, 15.0, 1.0, 0.5, WHITE, a * 0.9);
        let d = i18n::date_line(yy, mm, dd, dow);
        let d = c.fit(&d, 10.5, x + w - 14.0 - px - 60.0);
        c.text(&d, x + w - 14.0, mid + 10.0, 10.5, 1.0, 0.5, WHITE, a * 0.5);
    }
}

/// The music on the left of the wide Home page: the cover, the title, the sung line, the progress, the buttons.
fn left_player(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let (x0, w0) = (x + 12.0, w - 24.0);
    let cs = 44.0;
    match &m.cover {
        Some(px) => c.cover(px, crate::sys::COVER_PX, x0, y + 12.0, cs, cs, 9.0, a),
        None => {
            c.rrect(x0, y + 12.0, cs, cs, 9.0, acc, a * 0.25);
            ic(c, '\u{EC4F}', "", x0 + cs / 2.0, y + 12.0 + cs / 2.0, 18.0, acc, a);
        }
    }
    let hit = Hit::MusicBig(true);
    let hv = cx.hv(hit);
    if hv > 0.0 {
        c.rrect(x0, y + 12.0, cs, cs, 9.0, BLACK, a * 0.5 * hv);
        ic(c, '\u{E740}', "+", x0 + cs / 2.0, y + 12.0 + cs / 2.0, 15.0, WHITE, a * hv);
    }
    hits.add(x0 - 4.0, y + 8.0, w0 + 8.0, cs + 8.0, hit);
    let tx = x0 + cs + 10.0;
    let room = x0 + w0 - tx;
    let title = c.fit(&m.title, 13.5, room);
    bold(c, &title, tx, y + 26.0, 13.5, 0.0, 0.5, WHITE, a);
    let artist = c.fit(&m.artist, 11.5, room);
    c.text(&artist, tx, y + 44.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);
    lyrics_toggle(c,cx,x0+w0-9.,y+72.,a,hits);
    // the sung line, swept like karaoke
    if let Some(l) = cx.lyric.as_ref().filter(|l| !l.cur.trim().is_empty() && l.cur.trim() != "\u{266a}") {
        let line = c.fit(&l.cur, 12.0, w0-30.);
        c.text_sweep(&line, x0, y + 72.0, 12.0, 0.0, 0.5, (WHITE, a * 0.45), (WHITE, a), l.k);
    }
    let by = y + h - 56.0;
    if m.duration > 0.0 {
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 6.0 } else { 4.0 };
        let (l0, bw) = (x0 + 34.0, w0 - 72.0);
        c.rrect(l0, by - th / 2.0, bw, th, th / 2.0, WHITE, a * 0.16);
        c.rrect(l0, by - th / 2.0, (bw * frac).max(th), th, th / 2.0, acc, a);
        if active {
            c.circle(l0 + bw * frac, by, 6.0, WHITE, a);
        }
        hits.add(l0 - 6.0, by - 12.0, bw + 12.0, 24.0, Hit::Seek);
        c.text(&crate::mmss(pos), x0, by, 10.5, 0.0, 0.5, WHITE, a * 0.5);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x0 + w0, by, 10.5, 1.0, 0.5, WHITE, a * 0.5);
    }
    let cy = y + h - 24.0;
    let mid = x + w / 2.0;
    shuffle(c,cx,m,mid-99.,cy,a,hits);
    transport(c,cx,m,mid,cy,33.,a,hits);
    // mute on the right end of the buttons
    let sx = mid+99.;
    let muted = cx.audio.muted;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 13.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 12.0, if muted { RED } else { WHITE }, a * 0.6);
    hits.add(sx - 14.0, cy - 14.0, 28.0, 28.0, Hit::VolumeMute);
}

/// Nothing playing: a big clock, the date and the weather.
fn left_clock(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let info = cx.info;
    bold(c, &info.clock, x + 16.0, y + 38.0, 34.0, 0.0, 0.5, WHITE, a);
    let (yy, mm, dd, dow) = info.ymd;
    if yy != 0 {
        let d = i18n::date_line(yy, mm, dd, dow);
        let d = c.fit(&d, 12.0, w - 32.0);
        c.text(&d, x + 16.0, y + 70.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
    }
    if let Some(wt) = &cx.weather {
        ic(c, weather_icon(wt), "", x + 26.0, y + h - 32.0, 18.0, [255, 205, 110], a);
        c.text(&format!("{:.0}°", wt.temp), x + 44.0, y + h - 32.0, 16.0, 0.0, 0.5, WHITE, a);
        let desc = c.fit(&format!("{} · {}", i18n::weather_text(wt.code), wt.city), 11.0, w - 110.0);
        c.text(&desc, x + 88.0, y + h - 32.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
    }
    c.text(tr("Nothing playing", "Không có nhạc"), x + w - 14.0, y + 22.0, 10.5, 1.0, 0.5, WHITE, a * 0.4);
}

/// The newest four copies: a click copies one again.
fn left_clips(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.clips.is_empty() {
        c.text(tr("Nothing copied yet", "Chưa copy gì"), x + w / 2.0, y + h / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.4);
        return;
    }
    let rh = (h - 12.0) / 4.0;
    for (i, it) in cx.clips.iter().take(4).enumerate() {
        let ry = y + 6.0 + i as f32 * rh;
        let hit = Hit::Clip(i);
        let hv = cx.hv(hit);
        if hv > 0.0 {
            c.rrect(x + 6.0, ry, w - 12.0, rh, 10.0, WHITE, a * 0.08 * hv);
        }
        let mid = ry + rh / 2.0;
        let tx = match &it.image {
            Some(img) => {
                c.image(&img.thumb, crate::clip::THUMB, x + 14.0, mid - 13.0, 26.0, 26.0, 6.0, a);
                x + 48.0
            }
            None => {
                let (code, col) = if it.files { (IC_FILE, [255, 200, 80]) } else { (IC_PASTE, [120, 170, 255]) };
                ic(c, code, "", x + 27.0, mid, 13.0, col, a * 0.85);
                x + 48.0
            }
        };
        let label = match &it.image {
            Some(img) => format!("{} {}×{}", tr("Image", "Ảnh"), img.w, img.h),
            None => it.text.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let label = c.fit(&label, 11.5, x + w - 37.0 - tx);
        c.text(&label, tx, mid, 11.5, 0.0, 0.5, WHITE, a * 0.85);
        hits.add(x + 6.0, ry, w - 12.0, rh, hit);
        delete_button(c, cx, (x + w - 21., mid), Hit::ClipDelete(i), a, hits);
    }
}

/// The sound: the volume and the screen brightness as two wide sliders, mute beside the volume.
fn left_sound(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let muted = cx.audio.muted;
    let rows = [(y + h * 0.32, true), (y + h * 0.72, false)];
    for (ry, vol) in rows {
        let (code, label, v, hit) = if vol {
            (if muted { IC_MUTE } else { IC_VOL }, tr("Volume", "Âm lượng"), Some(if muted { 0.0 } else { cx.volume }), Hit::Volume)
        } else {
            (IC_SUN, tr("Brightness", "Độ sáng"), cx.bright, Hit::Bright)
        };
        c.text(label, x + 16.0, ry - 20.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        let ix = x + 24.0;
        if vol {
            if cx.hv(Hit::VolumeMute) > 0.0 {
                c.circle(ix, ry, 14.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
            }
            hits.add(ix - 15.0, ry - 15.0, 30.0, 30.0, Hit::VolumeMute);
        }
        ic(c, code, "", ix, ry, 14.0, if vol && muted { RED } else { WHITE }, a * 0.8);
        match v {
            Some(v) => {
                slider(c, cx, x + 46.0, ry, w - 100.0, v, hit, a, hits);
                num_field(c, cx, if vol { N_VOL } else { N_BRIGHT }, &pct(v), (x + w - 16.0, ry), 1.0, 11.5, 0.7, a, hits);
            }
            None => {
                c.text(tr("Not on this screen", "Màn này không chỉnh được"), x + 46.0, ry, 11.0, 0.0, 0.5, WHITE, a * 0.4);
            }
        }
    }
}

/// The Saved list: the QR field, the codes read from the screen (saved), newest first: a click shows one again, × deletes it.
fn left_qr(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    // the field on top: type, Enter makes the code
    c.rrect(x + 8.0, y + 8.0, w - 16.0, 28.0, 10.0, WHITE, a * 0.07);
    ic(c, '\u{E710}', "+", x + 24.0, y + 22.0, 11.0, cx.accent, a);
    super::widget::edit_text(c, cx, QR_EDIT, "", tr("Type text or a link · Enter makes a QR", "Nhập chữ hoặc link · Enter để tạo mã QR"), (x + 40.0, y + 22.0, w - 56.0), 11.5, 1.0, a, hits);
    // the colors picked along the bottom: a click copies one, its × deletes it
    let cy = y + h - 18.0;
    let colors = crate::saved::colors();
    if colors.is_empty() {
        c.text(tr("Colors you pick show here", "Màu đã lấy sẽ hiện ở đây"), x + 16.0, cy, 11.0, 0.0, 0.5, WHITE, a * 0.35);
    }
    for (i, rgb) in colors.iter().enumerate() {
        let sx = x + 22.0 + i as f32 * 29.0;
        let hit = Hit::ColorSwatch(i);
        let hv = cx.hv(hit).max(cx.hv(Hit::ColorDel(i)));
        c.circle(sx, cy, 10.0 + 1.5 * hv, *rgb, a);
        c.ring(sx, cy, 10.0 + 1.5 * hv, 1.0, WHITE, a * 0.25, 1.0);
        hits.add(sx - 13.0, cy - 13.0, 26.0, 26.0, hit);
        if hv > 0.0 {
            // the little × on the swatch under the pointer
            let (dx, dy) = (sx + 9.0, cy - 9.0);
            c.circle(dx, dy, 6.0, [60, 60, 66], a * hv);
            c.text("×", dx, dy - 0.5, 10.0, 0.5, 0.5, WHITE, a * hv);
            hits.add(dx - 7.0, dy - 7.0, 14.0, 14.0, Hit::ColorDel(i));
        }
    }
    let items = crate::saved::list();
    let (y, h) = (y + 40.0, h - 40.0 - 36.0);
    if items.is_empty() {
        c.text(tr("Scanned QR codes show here", "Mã QR đã quét sẽ hiện ở đây"), x + w / 2.0, y + h / 2.0, 11.5, 0.5, 0.5, WHITE, a * 0.4);
        return;
    }
    let rh = h / crate::saved::MAX as f32;
    for (i, text) in items.iter().enumerate() {
        let ry = y + i as f32 * rh;
        let hit = Hit::QrLog(i);
        let hv = cx.hv(hit);
        if hv > 0.0 {
            c.rrect(x + 6.0, ry, w - 12.0, rh, 10.0, WHITE, a * 0.08 * hv);
        }
        let mid = ry + rh / 2.0;
        ic(c, '\u{ED14}', "Q", x + 27.0, mid, 13.0, [120, 170, 255], a * 0.85);
        let label = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let label = c.fit(&label, 11.5, x + w - 37.0 - (x + 48.0));
        c.text(&label, x + 48.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.85);
        hits.add(x + 6.0, ry, w - 12.0, rh, hit);
        delete_button(c, cx, (x + w - 21., mid), Hit::QrLogDel(i), a, hits);
    }
}
