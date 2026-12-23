//! What the network does at each moment, decided before the run starts.
//! Every candidate therefore meets the same conditions.

use anyhow::{bail, Context, Result};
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
    /// Add a real queue with `tc`, and other traffic that fills it.
    pub busy: bool,
    /// Made up, not recorded.
    pub guess: bool,
}

pub const BUILT_IN: [&str; 6] = ["clean", "good", "far", "busy", "burst", "roam"];
const SLOT_US: u64 = 4000;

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
        let Some(kind) = BUILT_IN.iter().position(|b| *b == name) else {
            bail!("unknown network {name:?}: use {} or file:PATH", BUILT_IN.join(", "))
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
        Ok(Profile { tracks, busy: name == "busy", guess: true })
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
        Ok(Profile { tracks: raw.map(|t| Track { slot_us, slots: from_samples(&t) }), busy: false, guess: false })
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
    fn isolated_and_consecutive_losses_differ() {
        let l: Vec<_> = from_samples(&[Some(5), None, Some(6), None, None, Some(7)]).iter().map(|s| s.loss).collect();
        let (ok, all) = (Loss::Chance(0.0), Loss::Chance(1.0));
        assert_eq!(l, [ok, Loss::First, ok, all, all, ok]);
    }
}
