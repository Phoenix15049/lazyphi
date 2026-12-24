//! Playback engine: runs a list of actions (JSON objects, same format as the
//! .lzm file) on a worker thread with precise timing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::input::{InputSim, WHEEL_DELTA};
use crate::keys::{parse_combo, KeySpec};
use crate::timing::{Cancelled, Clock};
use crate::win::{self, Rng};

// Game-friendly input. Games read the keyboard and mouse once per frame or
// tick (GTA San Andreas: 25-30 fps, Minecraft: 20 ticks/s = 50 ms), so a press
// or a gap shorter than that can be missed completely.
const GAME_PRESS: f64 = 0.060; // shortest press
const GAME_GAP: f64 = 0.055; // shortest release before the same key again
const GAME_STAGGER: f64 = 0.012; // between the keys of a combo

const MOVE_STEP: f64 = 0.004; // ~250 Hz cursor updates while gliding

#[derive(Clone, Debug, Deserialize)]
pub struct Playback {
    #[serde(default = "d_mode")]
    pub repeat_mode: String, // times | forever | duration
    #[serde(default = "d_one")]
    pub repeat_count: u64,
    #[serde(default = "d_60")]
    pub duration_s: f64,
    #[serde(default)]
    pub loop_delay_ms: f64,
    #[serde(default = "d_speed")]
    pub speed: f64,
}
fn d_mode() -> String {
    "times".into()
}
fn d_one() -> u64 {
    1
}
fn d_60() -> f64 {
    60.0
}
fn d_speed() -> f64 {
    1.0
}

impl Default for Playback {
    fn default() -> Self {
        Playback { repeat_mode: d_mode(), repeat_count: 1, duration_s: 60.0, loop_delay_ms: 0.0, speed: 1.0 }
    }
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    State(&'static str), // idle | running | paused
    Step(i64),           // original row index, -1 = none
    Iteration(u64, u64), // current, total (0 = unlimited)
    Finished(String),
}

pub type Emit = Arc<dyn Fn(EngineEvent) + Send + Sync>;

struct Inner {
    stop: AtomicBool,
    paused: AtomicBool,
    running: AtomicBool,
    failsafe: AtomicBool,
    game_input: AtomicBool,
    reason: Mutex<String>,
    last_set: Mutex<Option<(i32, i32)>>,
    sim: InputSim,
    emit: Emit,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

// ---------------------------------------------------------- value helpers
fn gi(a: &Value, k: &str, d: i64) -> i64 {
    a.get(k).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))).unwrap_or(d)
}
fn gf(a: &Value, k: &str, d: f64) -> f64 {
    a.get(k).and_then(|v| v.as_f64()).unwrap_or(d)
}
fn gs<'a>(a: &'a Value, k: &str, d: &'a str) -> &'a str {
    a.get(k).and_then(|v| v.as_str()).unwrap_or(d)
}
fn gb(a: &Value, k: &str, d: bool) -> bool {
    a.get(k).and_then(|v| v.as_bool()).unwrap_or(d)
}

/// Check repeat-block pairing (on enabled steps only).
pub fn validate(actions: &[Value]) -> Result<(), String> {
    let mut stack = Vec::new();
    for (i, a) in actions.iter().enumerate() {
        if !gb(a, "enabled", true) {
            continue;
        }
        match gs(a, "type", "") {
            "repeat_start" => stack.push(i),
            "repeat_end" => {
                if stack.pop().is_none() {
                    return Err(format!("Step {}: 'Repeat end' has no matching 'Repeat start'.", i + 1));
                }
            }
            _ => {}
        }
    }
    if let Some(i) = stack.pop() {
        return Err(format!("Step {}: 'Repeat start' has no matching 'Repeat end'.", i + 1));
    }
    Ok(())
}

impl Engine {
    pub fn new(emit: Emit) -> Self {
        Engine {
            inner: Arc::new(Inner {
                stop: AtomicBool::new(false),
                paused: AtomicBool::new(false),
                running: AtomicBool::new(false),
                failsafe: AtomicBool::new(true),
                game_input: AtomicBool::new(true),
                reason: Mutex::new(String::new()),
                last_set: Mutex::new(None),
                sim: InputSim::new(),
                emit,
            }),
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner.running.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.inner.paused.load(Ordering::SeqCst)
    }

    pub fn set_failsafe(&self, on: bool) {
        self.inner.failsafe.store(on, Ordering::SeqCst);
    }

    /// Keep every press long enough for games to notice it.
    pub fn set_game_input(&self, on: bool) {
        self.inner.game_input.store(on, Ordering::SeqCst);
    }

    /// Start playback after `lead_s` seconds. `rows[i]` is the original row index of `actions[i]`
    /// (used for highlighting); disabled steps are skipped.
    pub fn play(&self, actions: Vec<Value>, rows: Vec<i64>, playback: Playback, lead_s: f64) -> Result<(), String> {
        if self.is_running() {
            return Err("Already running".into());
        }
        validate(&actions)?;
        let items: Vec<(i64, Value)> = actions
            .into_iter()
            .zip(rows)
            .filter(|(a, _)| gb(a, "enabled", true))
            .map(|(a, r)| (r, a))
            .collect();
        if items.is_empty() {
            return Err("Nothing to play: there are no enabled steps.".into());
        }
        let inner = self.inner.clone();
        inner.stop.store(false, Ordering::SeqCst);
        inner.paused.store(false, Ordering::SeqCst);
        inner.running.store(true, Ordering::SeqCst);
        *inner.reason.lock().unwrap() = String::new();
        (inner.emit)(EngineEvent::State("running"));
        std::thread::Builder::new()
            .name("lazyphi-player".into())
            .spawn(move || run(inner, items, playback, lead_s))
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn stop(&self) {
        self.inner.stop.store(true, Ordering::SeqCst);
    }

    pub fn toggle_pause(&self) {
        if !self.is_running() {
            return;
        }
        let now = !self.inner.paused.load(Ordering::SeqCst);
        self.inner.paused.store(now, Ordering::SeqCst);
        (self.inner.emit)(EngineEvent::State(if now { "paused" } else { "running" }));
    }

    pub fn sim(&self) -> &InputSim {
        &self.inner.sim
    }
}

// ------------------------------------------------------------------ runner

fn run(inner: Arc<Inner>, items: Vec<(i64, Value)>, pb: Playback, lead_s: f64) {
    let ci = inner.clone();
    let check = move || -> Result<f64, Cancelled> {
        let reason = || {
            let r = ci.reason.lock().unwrap().clone();
            Cancelled(if r.is_empty() { "Stopped".into() } else { r })
        };
        if ci.stop.load(Ordering::SeqCst) {
            return Err(reason());
        }
        if ci.failsafe.load(Ordering::SeqCst) && win::cursor_pos() == (0, 0) && *ci.last_set.lock().unwrap() != Some((0, 0)) {
            *ci.reason.lock().unwrap() = "Fail-safe: mouse pushed into the top-left corner".into();
            ci.stop.store(true, Ordering::SeqCst);
            return Err(reason());
        }
        if ci.paused.load(Ordering::SeqCst) {
            let t0 = Instant::now();
            ci.sim.release_all();
            while ci.paused.load(Ordering::SeqCst) && !ci.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(15));
            }
            if ci.stop.load(Ordering::SeqCst) {
                return Err(reason());
            }
            return Ok(t0.elapsed().as_secs_f64());
        }
        Ok(0.0)
    };
    let game = inner.game_input.load(Ordering::SeqCst);
    let mut r = Runner {
        inner: inner.clone(),
        clock: Clock::new(check),
        speed: pb.speed.max(0.01),
        rng: Rng::new(),
        game,
        released: Default::default(),
    };
    let result = r.clock.sleep(lead_s).and_then(|_| r.run_all(&items, &pb));
    inner.sim.release_all();
    inner.running.store(false, Ordering::SeqCst);
    inner.paused.store(false, Ordering::SeqCst);
    let reason = match result {
        Ok(()) => "Finished".to_string(),
        Err(Cancelled(r)) => r,
    };
    (inner.emit)(EngineEvent::Step(-1));
    (inner.emit)(EngineEvent::State("idle"));
    (inner.emit)(EngineEvent::Finished(reason));
}

struct Runner<F: FnMut() -> Result<f64, Cancelled>> {
    inner: Arc<Inner>,
    clock: Clock<F>,
    speed: f64,
    rng: Rng,
    /// Game-friendly input is on.
    game: bool,
    /// When each key / button was last released (clock time).
    released: std::collections::HashMap<String, f64>,
}

type R = Result<(), Cancelled>;

impl<F: FnMut() -> Result<f64, Cancelled>> Runner<F> {
    fn emit(&self, e: EngineEvent) {
        (self.inner.emit)(e)
    }

    fn run_all(&mut self, items: &[(i64, Value)], pb: &Playback) -> R {
        let mode = pb.repeat_mode.as_str();
        let total = if mode == "times" { pb.repeat_count.max(1) } else { 0 };
        let end = if mode == "duration" { Some(self.clock.now() + pb.duration_s) } else { None };
        let mut it = 0u64;
        loop {
            it += 1;
            self.emit(EngineEvent::Iteration(it, total));
            self.run_once(items)?;
            if mode == "times" && it >= total {
                return Ok(());
            }
            if let Some(e) = end {
                if self.clock.now() >= e {
                    return Ok(());
                }
            }
            self.clock.sleep(pb.loop_delay_ms / 1000.0 / self.speed)?;
            if let Some(e) = end {
                if self.clock.now() >= e {
                    return Ok(());
                }
            }
        }
    }

    fn run_once(&mut self, items: &[(i64, Value)]) -> R {
        let mut pair = vec![0usize; items.len()];
        let mut stack = Vec::new();
        for (p, (_, a)) in items.iter().enumerate() {
            match gs(a, "type", "") {
                "repeat_start" => stack.push(p),
                "repeat_end" => {
                    let s = stack.pop().unwrap_or(0);
                    pair[s] = p;
                    pair[p] = s;
                }
                _ => {}
            }
        }
        let mut remaining: std::collections::HashMap<usize, i64> = Default::default();
        let mut pc = 0;
        while pc < items.len() {
            let (row, a) = &items[pc];
            self.clock.poll()?;
            self.emit(EngineEvent::Step(*row));
            match gs(a, "type", "") {
                "repeat_start" => {
                    let c = gi(a, "count", 1);
                    remaining.insert(pc, if c <= 0 { -1 } else { c });
                    pc += 1;
                }
                "repeat_end" => {
                    let s = pair[pc];
                    let rem = *remaining.get(&s).unwrap_or(&1);
                    if rem == -1 || rem > 1 {
                        if rem > 1 {
                            remaining.insert(s, rem - 1);
                        }
                        pc = s + 1;
                    } else {
                        remaining.remove(&s);
                        pc += 1;
                    }
                }
                t => {
                    self.exec(t, a)?;
                    pc += 1;
                }
            }
        }
        Ok(())
    }

    fn exec(&mut self, t: &str, a: &Value) -> R {
        match t {
            "click" => self.click(a),
            "hold_mouse" => {
                self.go(a)?;
                let b = gs(a, "button", "left");
                self.press_button(b)?;
                self.sleep_ms(gf(a, "duration_ms", 1000.0))?;
                self.release_button(b);
                Ok(())
            }
            "mouse_down" | "mouse_up" => {
                self.go(a)?;
                let b = gs(a, "button", "left");
                if t == "mouse_down" {
                    self.press_button(b)
                } else {
                    self.release_button(b);
                    Ok(())
                }
            }
            "move" => {
                let (x, y) = self.point(a, "x", "y");
                self.glide(x, y, gf(a, "move_ms", 0.0), gs(a, "curve", "smooth"))
            }
            "move_rel" => self.move_rel(a),
            "drag" => self.drag(a),
            "scroll" => self.scroll(a),
            "key_press" => self.key_press(a),
            "hold_key" => {
                let keys = parse_combo(gs(a, "keys", "")).unwrap_or_default();
                self.press_keys(&keys)?;
                self.sleep_ms(gf(a, "duration_ms", 1000.0))?;
                self.release_keys(&keys);
                Ok(())
            }
            "key_down" => self.press_keys(&parse_combo(gs(a, "keys", "")).unwrap_or_default()),
            "key_up" => {
                self.release_keys(&parse_combo(gs(a, "keys", "")).unwrap_or_default());
                Ok(())
            }
            "type_text" => {
                let delay = gf(a, "char_delay_ms", 15.0) / 1000.0 / self.speed;
                let text = gs(a, "text", "").to_string();
                let inner = self.inner.clone();
                let clock = &mut self.clock;
                inner.sim.text(&text, || clock.sleep(delay))
            }
            "wait" => {
                let ms = gf(a, "ms", 0.0) + self.rng.f64() * gf(a, "random_ms", 0.0);
                self.sleep_ms(ms)
            }
            "wait_pixel" => self.wait_pixel(a),
            "recording" => self.recording(a),
            _ => Ok(()), // comment / unknown
        }
    }

    // -------------------------------------------------------------- helpers
    fn sim(&self) -> &InputSim {
        &self.inner.sim
    }

    fn sleep_ms(&mut self, ms: f64) -> R {
        self.clock.sleep(ms / 1000.0 / self.speed)
    }

    /// How long a tap stays down.
    fn hold_tap(&mut self, a: &Value) -> R {
        let s = gf(a, "hold_ms", 60.0) / 1000.0 / self.speed;
        self.clock.sleep(if self.game { s.max(GAME_PRESS) } else { s })
    }

    /// Games: the release must last a frame too, or two quick taps of the same
    /// key look like one long press.
    fn gap_before(&mut self, id: &str) -> R {
        if self.game {
            if let Some(t) = self.released.get(id) {
                let until = t + GAME_GAP;
                return self.clock.wait_until(until);
            }
        }
        Ok(())
    }

    fn press_button(&mut self, b: &str) -> R {
        self.gap_before(b)?;
        self.sim().button(b, true);
        Ok(())
    }

    fn release_button(&mut self, b: &str) {
        self.sim().button(b, false);
        self.released.insert(b.to_string(), self.clock.now());
    }

    /// Press all keys in order and keep them down.
    fn press_keys(&mut self, keys: &[KeySpec]) -> R {
        for k in keys {
            self.gap_before(&format!("vk{}", k.vk))?;
        }
        for (i, k) in keys.iter().enumerate() {
            if i > 0 && self.game {
                self.clock.sleep(GAME_STAGGER)?;
            }
            self.sim().key(*k, true);
        }
        Ok(())
    }

    fn release_keys(&mut self, keys: &[KeySpec]) {
        let now = self.clock.now();
        for k in keys.iter().rev() {
            self.sim().key(*k, false);
            self.released.insert(format!("vk{}", k.vk), now);
        }
    }

    fn move_abs(&self, x: i32, y: i32) {
        *self.inner.last_set.lock().unwrap() = Some((x, y));
        self.inner.sim.move_abs(x, y);
    }

    fn point(&mut self, a: &Value, kx: &str, ky: &str) -> (i32, i32) {
        if gs(a, "target", "point") == "current" {
            return win::cursor_pos();
        }
        let j = gi(a, "jitter", 0);
        (
            (gi(a, kx, 0) + self.rng.spread(j)) as i32,
            (gi(a, ky, 0) + self.rng.spread(j)) as i32,
        )
    }

    fn glide(&mut self, x: i32, y: i32, ms: f64, curve: &str) -> R {
        let dur = ms / 1000.0 / self.speed;
        if dur <= 0.0 {
            self.move_abs(x, y);
            return Ok(());
        }
        let (sx, sy) = win::cursor_pos();
        let (sx, sy, fx, fy) = (sx as f64, sy as f64, x as f64, y as f64);
        let (dx, dy) = (fx - sx, fy - sy);
        let dist = (dx * dx + dy * dy).sqrt().max(1.0);
        let off = (self.rng.f64() - 0.5) * 0.5 * dist;
        let (cx, cy) = (sx + dx / 2.0 - dy / dist * off, sy + dy / 2.0 + dx / dist * off);
        let t0 = self.clock.now();
        loop {
            let p = ((self.clock.now() - t0) / dur).min(1.0);
            let e = ease(curve, p);
            let (px, py) = if curve == "human" {
                let u = 1.0 - e;
                (u * u * sx + 2.0 * u * e * cx + e * e * fx, u * u * sy + 2.0 * u * e * cy + e * e * fy)
            } else {
                (sx + dx * e, sy + dy * e)
            };
            self.move_abs(px.round() as i32, py.round() as i32);
            if p >= 1.0 {
                break;
            }
            self.clock.sleep(MOVE_STEP)?;
        }
        self.move_abs(x, y);
        Ok(())
    }

    /// Move to the action's position (if any) and return it.
    fn go(&mut self, a: &Value) -> Result<(i32, i32), Cancelled> {
        if gs(a, "target", "point") == "current" {
            return Ok(win::cursor_pos());
        }
        if self.game && win::cursor_locked() {
            // A 3D game owns the mouse: a jump to a screen position would spin
            // the camera instead of moving a cursor. Click where it looks.
            return Ok(win::cursor_pos());
        }
        let (x, y) = self.point(a, "x", "y");
        self.glide(x, y, gf(a, "move_ms", 0.0), gs(a, "curve", "smooth"))?;
        if self.game {
            self.clock.sleep(GAME_STAGGER)?; // let the target notice the cursor
        }
        Ok((x, y))
    }

    fn click(&mut self, a: &Value) -> R {
        self.go(a)?;
        let b = gs(a, "button", "left");
        let n = gi(a, "clicks", 1).max(1);
        for i in 0..n {
            self.press_button(b)?;
            self.hold_tap(a)?;
            self.release_button(b);
            if i + 1 < n {
                self.sleep_ms(gf(a, "interval_ms", 80.0))?;
            }
        }
        Ok(())
    }

    fn move_rel(&mut self, a: &Value) -> R {
        let (dx, dy) = (gi(a, "dx", 0) as i32, gi(a, "dy", 0) as i32);
        let dur = gf(a, "move_ms", 0.0) / 1000.0 / self.speed;
        if dur <= 0.0 {
            self.sim().move_rel(dx, dy);
            return Ok(());
        }
        let curve = if gs(a, "curve", "linear") == "linear" { "linear" } else { "smooth" };
        let (mut sx, mut sy) = (0, 0);
        let t0 = self.clock.now();
        loop {
            let p = ((self.clock.now() - t0) / dur).min(1.0);
            let e = ease(curve, p);
            let (tx, ty) = ((dx as f64 * e).round() as i32, (dy as f64 * e).round() as i32);
            self.sim().move_rel(tx - sx, ty - sy);
            sx = tx;
            sy = ty;
            if p >= 1.0 {
                return Ok(());
            }
            self.clock.sleep(MOVE_STEP)?;
        }
    }

    fn drag(&mut self, a: &Value) -> R {
        let b = gs(a, "button", "left");
        let pause = gf(a, "pause_ms", 60.0);
        self.move_abs(gi(a, "x", 0) as i32, gi(a, "y", 0) as i32);
        self.sleep_ms(pause.min(30.0))?;
        self.sim().button(b, true);
        self.sleep_ms(pause)?;
        self.glide(gi(a, "x2", 0) as i32, gi(a, "y2", 0) as i32, gf(a, "move_ms", 500.0), gs(a, "curve", "smooth"))?;
        self.sleep_ms(pause)?;
        self.sim().button(b, false);
        Ok(())
    }

    fn scroll(&mut self, a: &Value) -> R {
        self.go(a)?;
        let d = gs(a, "direction", "down");
        let delta = if d == "up" || d == "right" { WHEEL_DELTA } else { -WHEEL_DELTA };
        let horiz = d == "left" || d == "right";
        let n = gi(a, "amount", 1).max(1);
        for i in 0..n {
            self.sim().wheel(delta, horiz);
            if i + 1 < n {
                self.sleep_ms(gf(a, "interval_ms", 30.0))?;
            }
        }
        Ok(())
    }

    fn key_press(&mut self, a: &Value) -> R {
        let keys = parse_combo(gs(a, "keys", "")).unwrap_or_default();
        let n = gi(a, "count", 1).max(1);
        for i in 0..n {
            self.press_keys(&keys)?;
            self.hold_tap(a)?;
            self.release_keys(&keys);
            if i + 1 < n {
                self.sleep_ms(gf(a, "interval_ms", 80.0))?;
            }
        }
        Ok(())
    }

    fn wait_pixel(&mut self, a: &Value) -> R {
        let (x, y) = (gi(a, "x", 0) as i32, gi(a, "y", 0) as i32);
        let target = win::parse_hex(gs(a, "color", "#ffffff"));
        let tol = gi(a, "tolerance", 10) as i32;
        let want = gs(a, "mode", "match") == "match";
        let timeout = gf(a, "timeout_ms", 0.0) / 1000.0;
        let poll = (gf(a, "poll_ms", 50.0) / 1000.0).max(0.001);
        let t0 = self.clock.now();
        loop {
            let c = win::pixel_color(x, y);
            let m = (c.0 as i32 - target.0 as i32).abs() <= tol
                && (c.1 as i32 - target.1 as i32).abs() <= tol
                && (c.2 as i32 - target.2 as i32).abs() <= tol;
            if m == want {
                return Ok(());
            }
            if timeout > 0.0 && self.clock.now() - t0 >= timeout {
                if gs(a, "on_timeout", "continue") == "stop" {
                    return Err(Cancelled(format!("Stopped: pixel ({x}, {y}) did not change in time")));
                }
                return Ok(());
            }
            self.clock.sleep(poll)?;
        }
    }

    fn recording(&mut self, a: &Value) -> R {
        let Some(events) = a.get("events").and_then(|e| e.as_array()) else { return Ok(()) };
        if events.is_empty() {
            return Ok(());
        }
        let speed = self.speed * gf(a, "speed", 1.0).max(0.01);
        let mode = gs(a, "mode", "absolute");
        let absolute = mode == "absolute";
        let relative = mode == "relative";
        if absolute && gb(a, "restore_start", true) {
            if let Some(s) = a.get("start").and_then(|s| s.as_array()) {
                if s.len() == 2 {
                    self.move_abs(s[0].as_i64().unwrap_or(0) as i32, s[1].as_i64().unwrap_or(0) as i32);
                }
            }
        }
        // Smooth recordings keep only the corners of the path: glide between
        // them so the cursor moves continuously at the recorded speed.
        let smooth = absolute && gb(a, "smooth", false);
        let mut prev: Option<(f64, i32, i32)> = None;
        let t0 = self.clock.now();
        let n = |e: &Value, i: usize| e.get(i).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        for e in events {
            let k = e.get(0).and_then(|v| v.as_str()).unwrap_or("");
            if (k == "m" && !absolute) || (k == "r" && !relative) {
                continue;
            }
            let t = e.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0);
            if smooth && k == "m" {
                let (x, y) = (n(e, 2), n(e, 3));
                if let Some((tp, px, py)) = prev {
                    let dt = t - tp;
                    let (dx, dy) = ((x - px) as f64, (y - py) as f64);
                    let dist = dx.hypot(dy);
                    if dt > 0.006 && dist >= 2.0 {
                        // one sub-step per ~4 ms, never more than one per pixel
                        let steps = ((dt / 0.004).ceil()).min(dist.ceil()).max(2.0) as usize;
                        for s in 1..steps {
                            let f = s as f64 / steps as f64;
                            self.clock.wait_until(t0 + (tp + dt * f) / speed)?;
                            self.move_abs(px + (dx * f).round() as i32, py + (dy * f).round() as i32);
                        }
                    }
                }
                prev = Some((t, x, y));
            } else if smooth && matches!(k, "d" | "u") {
                prev = Some((t, n(e, 3), n(e, 4)));
            } else if smooth && k == "w" {
                prev = Some((t, n(e, 4), n(e, 5)));
            }
            self.clock.wait_until(t0 + t / speed)?;
            match k {
                "m" => self.move_abs(n(e, 2), n(e, 3)),
                "r" => self.sim().move_rel(n(e, 2), n(e, 3)),
                "d" | "u" => {
                    let (x, y) = (n(e, 3), n(e, 4));
                    if !relative && *self.inner.last_set.lock().unwrap() != Some((x, y)) {
                        self.move_abs(x, y);
                    }
                    let b = e.get(2).and_then(|v| v.as_str()).unwrap_or("left");
                    self.sim().button(b, k == "d");
                }
                "w" => {
                    let (x, y) = (n(e, 4), n(e, 5));
                    if !relative && *self.inner.last_set.lock().unwrap() != Some((x, y)) {
                        self.move_abs(x, y);
                    }
                    self.sim().wheel(n(e, 2), n(e, 3) != 0);
                }
                "kd" | "ku" => self.sim().key_raw(n(e, 2) as u16, n(e, 3) as u16, n(e, 4) != 0, k == "kd"),
                _ => {}
            }
        }
        Ok(())
    }
}

fn ease(curve: &str, p: f64) -> f64 {
    if curve == "linear" {
        p
    } else {
        p * p * (3.0 - 2.0 * p)
    }
}
