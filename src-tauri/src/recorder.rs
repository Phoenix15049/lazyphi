//! Recording sink, fed by the hook thread with sub-millisecond timestamps.
//!
//! Event format (JSON arrays, `t` = seconds since recording start):
//!   ["m",  t, x, y]                 absolute cursor move (physical px)
//!   ["r",  t, dx, dy]               raw relative mouse motion (Raw Input)
//!   ["d",  t, button, x, y]         mouse button down
//!   ["u",  t, button, x, y]         mouse button up
//!   ["w",  t, delta, horiz, x, y]   wheel (120 = one notch)
//!   ["kd", t, vk, scan, ext]        key down (incl. auto-repeat)
//!   ["ku", t, vk, scan, ext]        key up

use std::time::Instant;

use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize)]
pub struct RecordOptions {
    pub moves: bool,
    pub raw: bool,
    pub clicks: bool,
    pub wheel: bool,
    pub keys: bool,
    #[serde(default)]
    pub move_interval_ms: f64,
}

pub struct RecordSink {
    t0: Instant,
    opts: RecordOptions,
    pub events: Vec<Value>,
    last_move: f64,
    pub start_pos: (i32, i32),
}

impl RecordSink {
    pub fn new(opts: RecordOptions, start_pos: (i32, i32)) -> Self {
        RecordSink { t0: Instant::now(), opts, events: Vec::with_capacity(4096), last_move: -1.0, start_pos }
    }

    fn t(&self, at: Instant) -> f64 {
        let s = at.saturating_duration_since(self.t0).as_secs_f64();
        (s * 100_000.0).round() / 100_000.0
    }

    pub fn elapsed(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }

    pub fn on_key(&mut self, at: Instant, vk: u16, scan: u16, ext: bool, down: bool) {
        if self.opts.keys {
            let t = self.t(at);
            self.events.push(json!([if down { "kd" } else { "ku" }, t, vk, scan, ext as u8]));
        }
    }

    pub fn on_move(&mut self, at: Instant, x: i32, y: i32) {
        if !self.opts.moves {
            return;
        }
        let t = self.t(at);
        if self.opts.move_interval_ms > 0.0
            && self.last_move >= 0.0
            && (t - self.last_move) * 1000.0 < self.opts.move_interval_ms
        {
            return;
        }
        self.last_move = t;
        self.events.push(json!(["m", t, x, y]));
    }

    pub fn on_button(&mut self, at: Instant, button: &str, down: bool, x: i32, y: i32) {
        if self.opts.clicks {
            let t = self.t(at);
            self.events.push(json!([if down { "d" } else { "u" }, t, button, x, y]));
        }
    }

    pub fn on_wheel(&mut self, at: Instant, delta: i32, horizontal: bool, x: i32, y: i32) {
        if self.opts.wheel {
            let t = self.t(at);
            self.events.push(json!(["w", t, delta, horizontal as u8, x, y]));
        }
    }

    pub fn on_raw(&mut self, at: Instant, dx: i32, dy: i32) {
        if self.opts.raw {
            let t = self.t(at);
            self.events.push(json!(["r", t, dx, dy]));
        }
    }
}

/// Drop the last mouse press (and everything after it) if it landed inside
/// one of `rects` - i.e. the click on our own window / tray that stopped the
/// recording.
pub fn trim_trailing_click(events: &mut Vec<Value>, inside: impl Fn(i32, i32) -> bool) {
    for i in (0..events.len()).rev() {
        if events[i][0] == "d" {
            let x = events[i][3].as_i64().unwrap_or(0) as i32;
            let y = events[i][4].as_i64().unwrap_or(0) as i32;
            if inside(x, y) {
                events.truncate(i);
            }
            return;
        }
    }
}
