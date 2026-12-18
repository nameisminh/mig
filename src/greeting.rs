//! Handwriting at startup and after pulling the island up from the taskbar.
use crate::{
    App, Motion, WIN_W,
    draw::{self, Canvas},
    smoothstep, sys,
};
use std::time::Instant;
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Stroke, Transform};

const WIDTH: f32 = 196.;
const HEIGHT: f32 = 55.;
const START: f32 = 0.29;
const WRITTEN: f32 = 2.76;
const RETRACT: f32 = 3.79;
const END: f32 = 4.10;

type Point = (f32, f32);

pub(crate) fn enabled(reduced: bool, args: &[String], preview: bool) -> bool {
    !reduced && !preview && !args.iter().any(|a| a == "--after" || a == "--settings")
}

pub(crate) fn skip(start: &mut Option<Greeting>, in_settings: bool) -> bool {
    !in_settings && start.take().is_some()
}

const WORDS: [&str; 13] = [
    "hello",
    "xin chào",
    "hola",
    "ciao",
    "salut",
    "olá",
    "hallo",
    "aloha",
    "hej",
    "sveiki",
    "ahoj",
    "salve",
    "halo",
];

struct Ink {
    custom: Option<String>,
    // A pen lift has zero travel distance. Dots, accents and spaces stay separate.
    points: Vec<(Point, f32)>,
    width: f32,
    descender: bool,
}

pub(crate) struct Greeting {
    at: Instant,
    ink: Ink,
    still: bool,
}

impl Greeting {
    pub(crate) fn startup(at: Instant) -> Self {
        Self::new(at, &WORDS, crate::extras::greeting())
    }

    pub(crate) fn preview(reduced: bool) -> Self {
        let mut greeting = Self::startup(Instant::now());
        greeting.still = reduced;
        greeting
    }

    fn time(&self) -> f32 {
        if self.still {
            WRITTEN
        } else {
            self.at.elapsed().as_secs_f32()
        }
    }

    pub(crate) fn pull_up() -> Self {
        Self::new(Instant::now(), &["xin chào", "hello"], None)
    }

    fn new(at: Instant, words: &[&str], occasion: Option<&str>) -> Self {
        let mut seed = [0u8; 4];
        unsafe {
            let _ = windows::Win32::Security::Cryptography::BCryptGenRandom(
                None,
                &mut seed,
                windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            );
        }
        let custom = occasion.map(String::from).unwrap_or_else(||crate::reg::get_string("GreetingText").unwrap_or_default());
        let word = words[u32::from_ne_bytes(seed) as usize % words.len()];
        if !custom.trim().is_empty() {
            let text: String = custom
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(32)
                .collect();
            if WORDS.contains(&text.as_str()) {
                return Self {
                    at,
                    still: false,
                    ink: trace(&text),
                };
            }
            return Self {
                at,
                still: false,
                ink: Ink {
                    custom: Some(text),
                    points: vec![],
                    width: 0.,
                    descender: false,
                },
            };
        }
        Self {
            at,
            still: false,
            ink: trace(word),
        }
    }
}

fn trace(word: &str) -> Ink {
    let mut points = vec![((0., 39.), 0.)];
    let mut x = 0.;
    let mut marks = Vec::new();
    for ch in word.chars() {
        // Cubic control points relative to each letter's entry on the baseline.
        let mut curve = |bx: i32, by: i32, cx: i32, cy: i32, dx: i32, dy: i32| {
            let (a, _) = *points.last().unwrap();
            for i in 1..=20 {
                let t = i as f32 / 20.;
                let u = 1. - t;
                let mix = |a, b, c, d| u * u * u * a + 3. * u * t * (u * b + t * c) + t * t * t * d;
                let p: Point = (
                    mix(a.0, x + bx as f32, x + cx as f32, x + dx as f32),
                    mix(a.1, by as f32, cy as f32, dy as f32),
                );
                let ((px, py), len) = *points.last().unwrap();
                points.push((p, len + (p.0 - px).hypot(p.1 - py)));
            }
        };
        match ch {
            ' ' => {
                x += 12.;
                points.push(((x, 39.), points.last().unwrap().1));
                continue;
            }
            'h' | 'l' | 'k' => {
                curve(8, 36, 21, 13, 21, 5);
                curve(21, -3, 11, -1, 9, 16);
                match ch {
                    'l' => curve(7, 29, 8, 41, 22, 39),
                    'h' => {
                        curve(8, 24, 7, 35, 6, 39);
                        curve(9, 27, 14, 20, 19, 20);
                        curve(29, 20, 16, 41, 30, 39);
                    }
                    _ => {
                        curve(8, 24, 7, 35, 6, 39);
                        curve(9, 22, 23, 14, 23, 24);
                        curve(23, 29, 16, 31, 12, 31);
                        curve(22, 29, 17, 43, 30, 38);
                    }
                }
            }
            'e' => {
                curve(6, 39, 18, 31, 18, 25);
                curve(18, 17, 7, 18, 7, 30);
                curve(7, 37, 13, 41, 22, 39);
            }
            'c' => {
                curve(7, 37, 11, 15, 20, 23);
                curve(8, 12, -2, 47, 24, 38);
            }
            'o' | 'a' | 'à' | 'á' => {
                curve(6, 38, 5, 20, 16, 20);
                curve(27, 20, 24, 39, 14, 39);
                curve(3, 39, 5, 20, 16, 20);
                if ch == 'o' {
                    curve(21, 20, 28, 26, 34, 19);
                } else {
                    curve(20, 20, 22, 22, 23, 24);
                    curve(21, 34, 19, 42, 31, 38);
                    if ch == 'à' {
                        marks.push((x + 10., 6., x + 17., 13.));
                    }
                    if ch == 'á' {
                        marks.push((x + 17., 13., x + 24., 6.));
                    }
                }
            }
            'i' | 'j' | 't' => {
                let top = if ch == 't' { 6 } else { 21 };
                curve(6, 35, 11, top + 4, 12, top);
                if ch == 'j' {
                    curve(11, 36, 8, 55, 1, 53);
                    curve(-7, 51, 11, 38, 22, 33);
                } else {
                    curve(11, 26, 2, 46, 21, 38);
                }
                if ch == 't' {
                    marks.push((x + 4., 17., x + 21., 16.));
                } else {
                    marks.push((x + 13., 12., x + 13.5, 11.));
                }
            }
            'n' => {
                curve(6, 35, 9, 25, 10, 21);
                curve(10, 26, 7, 36, 6, 39);
                curve(10, 25, 18, 16, 22, 22);
                curve(26, 27, 16, 43, 32, 38);
            }
            's' => {
                curve(8, 37, 13, 23, 14, 19);
                curve(14, 26, 24, 31, 17, 37);
                curve(10, 43, 5, 35, 11, 35);
                curve(16, 35, 18, 41, 26, 38);
            }
            'u' | 'v' => {
                curve(6, 36, 9, 27, 10, 21);
                curve(3, 43, 18, 47, 23, 21);
                if ch == 'u' {
                    curve(21, 32, 17, 43, 31, 38);
                } else {
                    curve(20, 30, 26, 30, 31, 25);
                }
            }
            'x' => {
                curve(7, 33, 8, 20, 13, 21);
                curve(21, 21, 13, 43, 28, 38);
                marks.push((x + 25., 21., x + 8., 39.));
            }
            _ => unreachable!(),
        }
        x = points.last().unwrap().0.0;
    }
    for (x1, y1, x2, y2) in marks {
        let len = points.last().unwrap().1;
        points.push(((x1, y1), len));
        points.push(((x2, y2), len + (x2 - x1).hypot(y2 - y1)));
    }
    Ink {
        custom: None,
        points,
        width: x,
        descender: word.contains('j'),
    }
}

fn bounds(cx: f32, t: f32) -> (f32, f32, f32, f32) {
    let k = (1. - (1. - t / START).clamp(0., 1.).powi(3)) * (1. - smoothstep(RETRACT, END, t));
    let w = 90. + (WIDTH - 90.) * k;
    (cx - w / 2., 0., w, HEIGHT * k)
}

fn frame_bounds(cx: f32, t: f32, bar: Option<(f32, f32)>) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = bounds(cx, t);
    if let Some((bottom, height)) = bar {
        let h = h * (height - 6.).clamp(18., HEIGHT) / HEIGHT;
        (x, bottom - (height + h) * 0.5, w, h)
    } else {
        (x, y, w, h)
    }
}

#[cfg(test)]
fn draw_frame(c: &mut Canvas, cx: f32, t: f32, ink: &Ink) {
    draw_at(c, cx, t, ink, None);
}

fn draw_at(c: &mut Canvas, cx: f32, t: f32, ink: &Ink, bar: Option<(f32, f32)>) {
    let (x, top, w, h) = frame_bounds(cx, t, bar);
    let ratio = h / HEIGHT;
    if h < 0.5 {
        return;
    }
    c.fill_vgrad(
        if bar.is_some() {
            draw::rrect_path(x, top, w, h, h * 0.5)
        } else {
            draw::hanging_path(x, 0., w, h, 17., h.min(7.))
        },
        top,
        [30, 34, 44],
        0.98,
        top + h,
        [17, 19, 26],
        0.99,
    );
    let fade = 1. - smoothstep(RETRACT - 0.10, RETRACT + 0.06, t);
    if t <= START || fade <= 0. {
        return;
    }
    let points = &ink.points;
    let u = ((t - START) / (WRITTEN - START)).min(1.);
    if let Some(text) = &ink.custom {
        let size = (28. * 174. / c.text_width(text, 28.).max(1.)).clamp(10., 28. * ratio.max(0.36));
        let line = c.fit(text, size, 174.);
        c.text_sweep(
            &line,
            cx,
            top + h / 2.,
            size,
            0.5,
            0.5,
            ([255; 3], 0.),
            ([255; 3], fade),
            u,
        );
        return;
    }
    let length = (0.72 * u + 0.28 * smoothstep(0., 1., u)) * points.last().unwrap().1;
    let scale = (171. / ink.width).min(if ink.descender { 0.79 } else { 0.95 }) * ratio;
    let pen = |(x, y): Point| {
        (
            cx + (x - ink.width * 0.5) * scale,
            top + 7. * ratio + y * scale,
        )
    };
    let mut pb = PathBuilder::new();
    let (mut x, mut y) = pen(points[0].0);
    let mut prev = 0.;
    pb.move_to(x, y);
    for &(p, d) in &points[1..] {
        let (nx, ny) = pen(p);
        if d == prev {
            pb.move_to(nx, ny);
            (x, y) = (nx, ny);
            continue;
        }
        if d > length {
            let k = (length - prev) / (d - prev);
            pb.line_to(x + (nx - x) * k, y + (ny - y) * k);
            break;
        }
        pb.line_to(nx, ny);
        (x, y, prev) = (nx, ny, d);
    }
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color_rgba8(248, 249, 255, (255. * fade) as u8);
    let stroke = Stroke {
        width: 3.8 * ratio,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    c.pm.stroke_path(
        &path,
        &paint,
        &stroke,
        Transform::from_scale(c.scale, c.scale),
        None,
    );
}

impl App {
    fn greeting_bar(&self) -> Option<(f32, f32)> {
        self.taskbar.then_some((crate::WIN_H, self.tb_h))
    }

    pub(crate) fn greeting_bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.greeting
            .as_ref()
            .map(|g| frame_bounds(WIN_W * 0.5, g.time(), self.greeting_bar()))
    }

    pub(crate) fn draw_greeting(&mut self) -> Option<Motion> {
        let greeting = self.greeting.as_ref()?;
        let at = greeting.at;
        let now = std::time::Instant::now();
        let t = greeting.time();
        let bar = self.greeting_bar();
        let interrupted = self.open
            || self.sw.is_some()
            || self.act.is_some()
            || self.ringing
            || self.fs_line
            || self.fs_popup
            || self.user_hidden
            || self.quitting
            || self.drag.is_some()
            || self.switch.is_some()
            || (!greeting.still && sys::reduce_motion());
        if interrupted || t >= END || (greeting.still && at.elapsed().as_secs_f32() >= 2.5) {
            self.greeting = None;
            if !interrupted && !sys::reduce_motion() {
                self.appear = 0.;
            }
            self.dirty = true;
            return None;
        }
        // Keep servicing input during the pause without repainting the same ink every refresh.
        if (WRITTEN..RETRACT - 0.1).contains(&t)
            && self.last_render.saturating_duration_since(at).as_secs_f32() >= WRITTEN
            && self.rows.1 != usize::MAX
        {
            return Some(Motion::Still);
        }
        let rows = if bar.is_some() {
            self.canvas.pm.height() as usize
        } else {
            ((HEIGHT + 2.) * self.canvas.scale).ceil() as usize
        };
        self.rows_now = (
            0,
            self.rows.1.max(rows).min(self.canvas.pm.height() as usize),
        );
        self.rows = (0, rows);
        self.canvas.clear_rows(0, self.rows_now.1);
        draw_at(&mut self.canvas, WIN_W * 0.5, t, &greeting.ink, bar);
        self.present();
        self.last_render = now;
        Some(Motion::Shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_and_skip() {
        let args = ["mig.exe".into(), "--island".into()];
        assert!(enabled(false, &args, false));
        assert!(!enabled(true, &args, false));
        assert!(!enabled(false, &args, true));
        assert!(!enabled(false, &["--after".into()], false));
        let mut at = Some(Greeting::startup(Instant::now()));
        assert!(!skip(&mut at, true));
        assert!(skip(&mut at, false));
        assert!(!skip(&mut at, false));
    }

    #[test]
    fn pull_up_after_startup() {
        let mut current = Some(Greeting::startup(Instant::now()));
        assert!(skip(&mut current, false));
        let hello = trace("hello");
        let xin_chao = trace("xin chào");
        for _ in 0..4 {
            let next = Greeting::pull_up();
            assert!(next.ink.points == hello.points || next.ink.points == xin_chao.points);
            current = Some(next);
            assert!(skip(&mut current, false));
        }
    }

    #[test]
    fn taskbar_preview() {
        let mut preview = Some(Greeting::preview(true));
        assert_eq!(preview.as_ref().unwrap().time(), WRITTEN);
        assert!(skip(&mut preview, false));
        for height in [24., 40., 48., 64.] {
            let bar = Some((84., height));
            let (_, top, _, h) = frame_bounds(150., WRITTEN, bar);
            assert!(top >= 84. - height && top + h <= 84.);
            let mut c = Canvas::new(300., 84., 2.);
            draw_at(&mut c, 150., WRITTEN, &trace("xin chào"), bar);
            assert!(c.pm.data().chunks_exact(4).filter(|p| p[0] > 190).count() > 100);
            if let Some(dir) = std::env::var_os("MIG_GREETING_FRAMES") {
                c.pm.save_png(std::path::PathBuf::from(dir).join(format!("taskbar-{height}.png")))
                    .unwrap();
            }
        }
    }

    #[test]
    fn greeting_trace() {
        for word in WORDS {
            let ink = trace(word);
            assert!(ink.points.windows(2).all(|p| p[1].1 >= p[0].1));
            assert_eq!(bounds(300., END).3, 0.);
            let mut c = Canvas::new(260., 64., 2.);
            let mut last = 0;
            for i in 0..=40 {
                c.clear_rows(0, 128);
                draw_frame(
                    &mut c,
                    130.,
                    START + (WRITTEN - START) * i as f32 / 40.,
                    &ink,
                );
                let white = c.pm.data().chunks_exact(4).filter(|p| p[0] > 190).count();
                assert!(white + 8 >= last, "{word}");
                last = white;
            }
            assert!(last > 1500, "{word}");
        }
    }

    #[test]
    #[ignore = "render frames into MIG_GREETING_FRAMES for visual review"]
    fn greeting_preview() {
        let dir = std::path::PathBuf::from(std::env::var_os("MIG_GREETING_FRAMES").unwrap());
        let mut c = Canvas::new(300., 84., 2.);
        for (i, word) in WORDS.iter().enumerate() {
            c.pm.fill(tiny_skia::Color::from_rgba8(111, 156, 198, 255));
            draw_frame(&mut c, 150., WRITTEN, &trace(word));
            c.pm.save_png(dir.join(format!("{i:03}.png"))).unwrap();
        }
    }
}
