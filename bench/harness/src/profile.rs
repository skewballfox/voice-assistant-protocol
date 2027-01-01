//! What the network does at each moment, decided before the run starts.
//! Every candidate therefore meets the same conditions.

use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_add(0x9e3779b97f4a7c15))
    }
    /// SplitMix64.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb);
        z ^ z >> 31
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub fn exp(&mut self, mean: f64) -> f64 {
        -mean * (1.0 - self.unit()).ln()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loss {
    /// Each packet is lost with this probability.
    Chance(f32),
    /// Only the first packet is lost.
    First,
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub delay_us: u32,
    pub loss: Loss,
}

/// One direction. The pattern repeats if the run is longer.
pub struct Track {
    pub slot_us: u64,
    pub slots: Vec<Slot>,
}

pub struct Profile {
    /// 0: satellites to registry. 1: registry to satellites.
    pub tracks: [Track; 2],
    /// Add a real queue with `tc` of this many milliseconds, and other traffic that fills it.
    pub queue_ms: Option<u32>,
    /// Made up, not recorded.
    pub guess: bool,
}

pub const BUILT_IN: [&str; 6] = ["clean", "good", "far", "busy", "burst", "roam"];
const SLOT_US: u64 = 4000;
/// A guess at a modest home access point.
const BUSY_QUEUE_MS: u32 = 100;

/// A network with settings that can be varied. It is either good or bad at each moment, in both directions at once.
/// Example: `sim:every=1500/lasts=60/delay=80/badloss=0.3/loss=0.001/queue=100`.
#[derive(Clone, Copy, Debug)]
pub struct Sim {
    /// Mean time from the end of one bad period to the start of the next, in ms.
    every: f64,
    /// Mean length of a bad period, in ms.
    lasts: f64,
    /// Mean extra delay in a bad period, in ms.
    delay: f64,
    /// Chance that a packet is lost in a bad period.
    badloss: f64,
    /// The same, at other times.
    loss: f64,
    /// The access point's queue in ms, filled by other traffic. 0 means no other traffic.
    queue: f64,
}

impl Sim {
    fn parse(settings: &str) -> Result<Self> {
        let mut s = Sim { every: 1000.0, lasts: 0.0, delay: 0.0, badloss: 0.0, loss: 0.0, queue: 0.0 };
        for part in settings.split('/') {
            let (key, v) = part.split_once('=').with_context(|| format!("{part:?} is not name=number"))?;
            let v: f64 = v.parse().ok().filter(|v| *v >= 0.0 && *v < 1e6).with_context(|| format!("bad number in {part:?}"))?;
            match key {
                "every" => s.every = v,
                "lasts" => s.lasts = v,
                "delay" => s.delay = v,
                "badloss" => s.badloss = v,
                "loss" => s.loss = v,
                "queue" => s.queue = v,
                _ => bail!("unknown setting {key:?}"),
            }
        }
        ensure!(s.loss <= 1.0 && s.badloss <= 1.0, "a loss is a chance from 0 to 1");
        ensure!(s.every >= 1.0, "every must be at least 1 ms");
        Ok(s)
    }

    fn profile(&self, seconds: f64, repeat: u32) -> Profile {
        // Short, so that pulses of a few milliseconds are possible.
        const US: u64 = 1000;
        let n = ((seconds + 10.0) * 1e3) as usize;
        let mut shared = Rng::new((repeat as u64) << 8 | 0x51);
        // For each moment: the extra delay if it is bad.
        let mut bad = vec![None; n];
        let mut at = shared.exp(self.every);
        while self.lasts > 0.0 && at < n as f64 {
            let end = at + shared.exp(self.lasts).max(1.0);
            let extra = shared.exp(self.delay);
            for b in bad.iter_mut().take(end as usize).skip(at as usize) {
                *b = Some(extra);
            }
            at = end + shared.exp(self.every);
        }
        let tracks = [1, 2].map(|d| {
            let mut r = Rng::new((repeat as u64) << 16 | 0x5100 | d);
            let slot = |b: &Option<f64>| Slot {
                delay_us: ((1.5 + r.exp(1.0) + b.unwrap_or(0.0)) * 1e3) as u32,
                loss: Loss::Chance(if b.is_some() { self.badloss } else { self.loss } as f32),
            };
            Track { slot_us: US, slots: bad.iter().map(slot).collect() }
        });
        Profile { tracks, queue_ms: (self.queue > 0.0).then_some(self.queue as u32), guess: true }
    }
}

impl Profile {
    /// `name` is a built-in profile or `file:PATH`. `repeat` selects a different part of the pattern.
    pub fn load(name: &str, seconds: f64, repeat: u32) -> Result<Self> {
        if let Some(path) = name.strip_prefix("file:") {
            let mut p = Self::read(Path::new(path))?;
            for t in &mut p.tracks {
                let shift = (repeat as f64 * seconds * 1e6 / t.slot_us as f64) as usize % t.slots.len();
                t.slots.rotate_left(shift);
            }
            return Ok(p);
        }
        if let Some(settings) = name.strip_prefix("sim:") {
            return Ok(Sim::parse(settings)?.profile(seconds, repeat));
        }
        let Some(kind) = BUILT_IN.iter().position(|b| *b == name) else {
            bail!("unknown network {name:?}: use {}, sim:SETTINGS or file:PATH", BUILT_IN.join(", "))
        };
        let n = ((seconds + 10.0) * 1e6) as usize / SLOT_US as usize;
        let mut shared = Rng::new((repeat as u64) << 8 | kind as u64);
        // Interference and dropouts affect both directions at once.
        let mut bad = vec![false; n];
        let mut at = 0.0;
        let (gap, length) = match name {
            "far" => (700.0, 120.0),
            "burst" => (1500.0, 60.0),
            "roam" => (15000.0, 1000.0),
            _ => (f64::INFINITY, 0.0),
        };
        while gap.is_finite() && at < n as f64 {
            at += if name == "roam" { shared.range(0.5, 1.0) * gap } else { shared.exp(gap) } / 4.0;
            let end = at + if name == "roam" { length } else { shared.exp(length) } / 4.0;
            for b in bad.iter_mut().take(end as usize).skip(at as usize) {
                *b = true;
            }
            at = end;
        }
        let tracks = [1, 2].map(|d| {
            let mut r = Rng::new((repeat as u64) << 16 | (kind as u64) << 8 | d);
            let mut spike = 0.0;
            let slots = (0..n)
                .map(|i| {
                    if i > 0 && bad[i] && !bad[i - 1] {
                        spike = r.range(20.0, 150.0);
                    }
                    let (delay_ms, loss) = match (name, bad[i]) {
                        ("clean", _) => (0.2, 0.0),
                        ("far", true) => (3.0 + spike, 0.03),
                        ("far", false) => (3.0 + r.exp(3.0), 0.002),
                        ("burst", true) => (5.0 + r.exp(10.0), 0.6),
                        ("roam", true) => (2.0, 1.0),
                        _ => (1.5 + r.exp(1.0), 0.001),
                    };
                    Slot { delay_us: (delay_ms * 1000.0) as u32, loss: Loss::Chance(loss) }
                })
                .collect();
            Track { slot_us: SLOT_US, slots }
        });
        Ok(Profile { tracks, queue_ms: (name == "busy").then_some(BUSY_QUEUE_MS), guess: true })
    }

    /// Reads a file written by `vap-bench record`.
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        let mut lines = text.lines();
        let slot_us = lines
            .next()
            .and_then(|l| l.strip_prefix("# vap-bench trace 1 slot_us="))
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .context("not a vap-bench trace")?;
        let mut raw = [vec![], vec![]];
        for (i, l) in lines.enumerate().filter(|(_, l)| !l.starts_with('#')) {
            let mut f = l.split(',');
            let mut parse = || {
                let d: usize = f.next()?.parse().ok().filter(|d| *d < 2)?;
                let v = f.next()?;
                Some((d, if v == "lost" { None } else { Some(v.parse::<u32>().ok()?) }))
            };
            let (d, v) = parse().with_context(|| format!("{}: bad line {}", path.display(), i + 2))?;
            raw[d].push(v);
        }
        if raw.iter().any(|t| t.iter().all(|v| v.is_none())) {
            bail!("{}: a direction has no received packets", path.display());
        }
        Ok(Profile { tracks: raw.map(|t| Track { slot_us, slots: from_samples(&t) }), queue_ms: None, guess: false })
    }
}

/// One lost probe between two received ones says little about the rest of that moment,
/// so only the first packet is dropped then. Several in a row mean that nothing got through.
fn from_samples(v: &[Option<u32>]) -> Vec<Slot> {
    let mut last = v.iter().flatten().next().copied().unwrap_or(0);
    (0..v.len())
        .map(|i| {
            let lost = |j: Option<usize>| j.and_then(|j| v.get(j)).is_some_and(|x| x.is_none());
            let loss = match v[i] {
                Some(d) => {
                    last = d;
                    Loss::Chance(0.0)
                }
                None if lost(i.checked_sub(1)) || lost(Some(i + 1)) => Loss::Chance(1.0),
                None => Loss::First,
            };
            Slot { delay_us: last, loss }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_for_every_candidate_but_not_every_repeat() {
        let d = |r| Profile::load("far", 60.0, r).unwrap().tracks[0].slots.iter().map(|s| s.delay_us).collect::<Vec<_>>();
        assert_eq!(d(0), d(0));
        assert_ne!(d(0), d(1));
    }

    #[test]
    fn a_simulated_network_follows_its_settings() {
        let p = Profile::load("sim:every=900/lasts=100/delay=50/badloss=0.5/loss=0.01/queue=80", 2000.0, 0).unwrap();
        assert_eq!(p.queue_ms, Some(80));
        let bad = |t: &Track| t.slots.iter().map(|s| s.loss == Loss::Chance(0.5)).collect::<Vec<_>>();
        assert_eq!(bad(&p.tracks[0]), bad(&p.tracks[1]), "both directions are bad at once");
        let slots = &p.tracks[0].slots;
        let share = bad(&p.tracks[0]).iter().filter(|b| **b).count() as f64 / slots.len() as f64;
        assert!((0.08..0.12).contains(&share), "{share}");
        let mean = |x: Loss| {
            let v: Vec<f64> = slots.iter().filter(|s| s.loss == x).map(|s| s.delay_us as f64 / 1e3).collect();
            v.iter().sum::<f64>() / v.len() as f64
        };
        let extra = mean(Loss::Chance(0.5)) - mean(Loss::Chance(0.01));
        assert!((42.0..58.0).contains(&extra), "{extra}");
        for wrong in ["sim:every", "sim:evry=5", "sim:loss=2", "sim:every=0", "sim:delay=-1"] {
            assert!(Profile::load(wrong, 10.0, 0).is_err(), "{wrong}");
        }
    }

    #[test]
    fn isolated_and_consecutive_losses_differ() {
        let l: Vec<_> = from_samples(&[Some(5), None, Some(6), None, None, Some(7)]).iter().map(|s| s.loss).collect();
        let (ok, all) = (Loss::Chance(0.0), Loss::Chance(1.0));
        assert_eq!(l, [ok, Loss::First, ok, all, all, ok]);
    }
}
