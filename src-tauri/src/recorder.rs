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
//!
//! Motion precision (cursor path and raw motion):
//!   high      every event the mouse reports (up to 1000 Hz)
//!   balanced  at most one sample per 4 ms (~250 Hz), raw deltas summed
//!   smooth    at most one sample per 10 ms, then the path is simplified
//!             (points on a straight, constant-speed line are dropped) and
//!             playback glides between the remaining points - compact
//!             recordings that still replay smoothly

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
    pub precision: Precision,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Precision {
    High,
    #[default]
    Balanced,
    Smooth,
}

impl Precision {
    /// Minimum seconds between two recorded samples.
    fn interval(self) -> f64 {
        match self {
            Precision::High => 0.0,
            Precision::Balanced => 0.004,
            Precision::Smooth => 0.010,
        }
    }
}

pub struct RecordSink {
    t0: Instant,
    opts: RecordOptions,
    pub events: Vec<Value>,
    last_move: f64,
    last_pos: (i32, i32),
    /// Index of the newest "m" sample that may still be updated in place.
    last_m_idx: Option<usize>,
    /// Raw motion summed since the last emitted "r" sample: (t of first, dx, dy).
    raw_acc: Option<(f64, i32, i32)>,
    last_raw: f64,
    pub start_pos: (i32, i32),
}

impl RecordSink {
    pub fn new(opts: RecordOptions, start_pos: (i32, i32)) -> Self {
        RecordSink {
            t0: Instant::now(),
            opts,
            events: Vec::with_capacity(4096),
            last_move: -1.0,
            last_pos: start_pos,
            last_m_idx: None,
            raw_acc: None,
            last_raw: -1.0,
            start_pos,
        }
    }

    fn t(&self, at: Instant) -> f64 {
        let s = at.saturating_duration_since(self.t0).as_secs_f64();
        (s * 100_000.0).round() / 100_000.0
    }

    pub fn elapsed(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }

    pub fn precision(&self) -> Precision {
        self.opts.precision
    }

    fn flush_raw(&mut self) {
        if let Some((t, dx, dy)) = self.raw_acc.take() {
            self.events.push(json!(["r", t, dx, dy]));
        }
    }

    /// Before a click/key/wheel: pending motion must land before it, and no
    /// later move may be merged into a sample from before it.
    fn flush(&mut self) {
        self.flush_raw();
        self.last_m_idx = None;
    }

    /// Call when recording stops: flushes and, for `smooth`, simplifies.
    pub fn finish(&mut self) {
        self.flush();
        // in-place updated samples can be slightly out of order
        self.events.sort_by(|a, b| {
            a[1].as_f64().partial_cmp(&b[1].as_f64()).unwrap_or(std::cmp::Ordering::Equal)
        });
        if self.opts.precision == Precision::Smooth {
            simplify_moves(&mut self.events, 1.5);
        }
    }

    pub fn on_key(&mut self, at: Instant, vk: u16, scan: u16, ext: bool, down: bool) {
        if self.opts.keys {
            self.flush();
            let t = self.t(at);
            self.events.push(json!([if down { "kd" } else { "ku" }, t, vk, scan, ext as u8]));
        }
    }

    pub fn on_move(&mut self, at: Instant, x: i32, y: i32) {
        if !self.opts.moves {
            return;
        }
        if (x, y) == self.last_pos {
            return; // no actual movement (e.g. a repeated hook event)
        }
        let t = self.t(at);
        let iv = self.opts.precision.interval();
        self.last_pos = (x, y);
        if iv > 0.0 && self.last_move >= 0.0 && t - self.last_move < iv {
            // Too soon: move the newest sample here instead of adding one, so
            // the path always ends exactly where (and when) the cursor was.
            if let Some(i) = self.last_m_idx {
                self.events[i] = json!(["m", t, x, y]);
                return;
            }
        }
        self.last_move = t;
        self.last_m_idx = Some(self.events.len());
        self.events.push(json!(["m", t, x, y]));
    }

    pub fn on_button(&mut self, at: Instant, button: &str, down: bool, x: i32, y: i32) {
        if self.opts.clicks {
            self.flush();
            let t = self.t(at);
            self.events.push(json!([if down { "d" } else { "u" }, t, button, x, y]));
        }
    }

    pub fn on_wheel(&mut self, at: Instant, delta: i32, horizontal: bool, x: i32, y: i32) {
        if self.opts.wheel {
            self.flush();
            let t = self.t(at);
            self.events.push(json!(["w", t, delta, horizontal as u8, x, y]));
        }
    }

    pub fn on_raw(&mut self, at: Instant, dx: i32, dy: i32) {
        if !self.opts.raw {
            return;
        }
        let t = self.t(at);
        let iv = self.opts.precision.interval();
        if iv == 0.0 {
            self.events.push(json!(["r", t, dx, dy]));
            return;
        }
        match self.raw_acc.as_mut() {
            Some(acc) => {
                acc.1 += dx;
                acc.2 += dy;
            }
            None => self.raw_acc = Some((t, dx, dy)),
        }
        if self.last_raw < 0.0 || t - self.last_raw >= iv {
            self.last_raw = t;
            self.flush_raw();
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

/// Simplify runs of consecutive "m" samples (between other events) with
/// Ramer-Douglas-Peucker in (x, y, time) space. A point is only dropped when
/// it lies on the straight line between its neighbours *and* is reached at
/// the matching time, so gliding between the kept points (which the player
/// does for smooth recordings) reproduces the path and its speed. Pauses and
/// direction/speed changes are kept.
pub fn simplify_moves(events: &mut Vec<Value>, eps_px: f64) {
    // 1 ms of timing error weighs like `MS_PX` pixels of position error.
    const MS_PX: f64 = 0.25;
    let pt = |e: &Value| -> [f64; 3] {
        [
            e[2].as_f64().unwrap_or(0.0),
            e[3].as_f64().unwrap_or(0.0),
            e[1].as_f64().unwrap_or(0.0) * 1000.0 * MS_PX,
        ]
    };
    let mut keep = vec![true; events.len()];
    // runs of "m" samples; raw "r" samples in between do not break a run,
    // clicks / keys / wheel do
    let mut run: Vec<usize> = Vec::new();
    let close = |run: &mut Vec<usize>, keep: &mut Vec<bool>| {
        if run.len() > 2 {
            let pts: Vec<[f64; 3]> = run.iter().map(|&i| pt(&events[i])).collect();
            let mut k = vec![false; pts.len()];
            rdp(&pts, 0, pts.len() - 1, eps_px, &mut k);
            for (j, kk) in k.into_iter().enumerate() {
                keep[run[j]] = kk;
            }
        }
        run.clear();
    };
    for i in 0..events.len() {
        match events[i][0].as_str() {
            Some("m") => run.push(i),
            Some("r") => {}
            _ => close(&mut run, &mut keep),
        }
    }
    close(&mut run, &mut keep);
    let mut it = keep.into_iter();
    events.retain(|_| it.next().unwrap_or(true));
}

fn rdp(p: &[[f64; 3]], a: usize, b: usize, eps: f64, keep: &mut [bool]) {
    keep[a] = true;
    keep[b] = true;
    // iterative to stay safe on very long paths
    let mut stack = vec![(a, b)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (pa, pb) = (p[a], p[b]);
        let d = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let (mut best, mut bi) = (0.0, a);
        for (j, q) in p.iter().enumerate().take(b).skip(a + 1) {
            let v = [q[0] - pa[0], q[1] - pa[1], q[2] - pa[2]];
            let dist2 = if len2 == 0.0 {
                v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
            } else {
                let u = ((v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) / len2).clamp(0.0, 1.0);
                let w = [v[0] - u * d[0], v[1] - u * d[1], v[2] - u * d[2]];
                w[0] * w[0] + w[1] * w[1] + w[2] * w[2]
            };
            if dist2 > best {
                best = dist2;
                bi = j;
            }
        }
        if best > eps * eps {
            keep[bi] = true;
            stack.push((a, bi));
            stack.push((bi, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_constant_speed_line_collapses() {
        let mut ev: Vec<Value> = (0..=100).map(|i| json!(["m", i as f64 * 0.005, 100 + i, 200 + 2 * i])).collect();
        ev.push(json!(["d", 0.6, "left", 200, 400]));
        simplify_moves(&mut ev, 1.5);
        assert_eq!(ev.len(), 3, "{ev:?}");
        assert_eq!(ev[0][2], 100);
        assert_eq!(ev[1][2], 200);
    }

    #[test]
    fn pause_and_corner_are_kept() {
        let mut ev = Vec::new();
        for i in 0..=50 {
            ev.push(json!(["m", i as f64 * 0.005, 100 + i, 100])); // right
        }
        for i in 1..=50 {
            ev.push(json!(["m", 0.25 + 0.5 + i as f64 * 0.005, 150, 100 + i])); // pause, then down
        }
        simplify_moves(&mut ev, 1.5);
        let xs: Vec<(i64, i64)> = ev.iter().map(|e| (e[2].as_i64().unwrap(), e[3].as_i64().unwrap())).collect();
        assert!(xs.contains(&(150, 100)), "corner kept: {xs:?}");
        assert!(ev.len() <= 5, "{xs:?}");
    }

    #[test]
    fn throttling_keeps_final_position() {
        let opts = RecordOptions { moves: true, raw: true, clicks: true, wheel: true, keys: true, precision: Precision::Balanced };
        let mut s = RecordSink::new(opts, (0, 0));
        let t0 = s.t0;
        for i in 1..=10 {
            s.on_move(t0 + std::time::Duration::from_micros(i * 500), i as i32, 0);
            s.on_raw(t0 + std::time::Duration::from_micros(i * 500), 1, 0);
        }
        s.finish();
        let last_m = s.events.iter().rev().find(|e| e[0] == "m").unwrap();
        assert_eq!(last_m[2], 10);
        let raw_sum: i64 = s.events.iter().filter(|e| e[0] == "r").map(|e| e[2].as_i64().unwrap()).sum();
        assert_eq!(raw_sum, 10, "no raw motion lost");
        assert!(s.events.iter().filter(|e| e[0] == "m").count() <= 3);
    }
}
