//! High-precision clock that excludes paused time, with interruptible waits.

use std::time::{Duration, Instant};

/// Returned by any wait when playback is stopped.
#[derive(Debug)]
pub struct Cancelled(pub String);

const SPIN: f64 = 0.0015; // the final 1.5 ms of every wait are spun

pub struct Clock<F: FnMut() -> Result<f64, Cancelled>> {
    origin: Instant,
    paused_total: f64,
    check: F,
}

impl<F: FnMut() -> Result<f64, Cancelled>> Clock<F> {
    /// `check` is polled during waits: it returns Err to cancel, or the
    /// number of seconds it blocked while paused.
    pub fn new(check: F) -> Self {
        Clock { origin: Instant::now(), paused_total: 0.0, check }
    }

    pub fn now(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() - self.paused_total
    }

    pub fn poll(&mut self) -> Result<(), Cancelled> {
        let blocked = (self.check)()?;
        self.paused_total += blocked;
        Ok(())
    }

    pub fn wait_until(&mut self, deadline: f64) -> Result<(), Cancelled> {
        loop {
            self.poll()?;
            let remaining = deadline - self.now();
            if remaining <= 0.0 {
                return Ok(());
            }
            if remaining > SPIN {
                std::thread::sleep(Duration::from_secs_f64((remaining - SPIN).min(0.010)));
            } else {
                std::hint::spin_loop();
            }
        }
    }

    pub fn sleep(&mut self, seconds: f64) -> Result<(), Cancelled> {
        if seconds > 0.0 {
            let d = self.now() + seconds;
            self.wait_until(d)
        } else {
            self.poll()
        }
    }
}
