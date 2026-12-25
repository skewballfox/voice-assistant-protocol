//! Combines runs into tables and checks the pass marks from the plan.

use crate::link::Candidate;
use crate::run::{Delays, Record, Workload};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// Audio later than this is too late to be useful.
pub const LATE_MS: f64 = 200.0;

pub struct Stats {
    pub n: usize,
    pub lost: usize,
    /// Arrived, but after `LATE_MS`.
    pub late: usize,
    sorted: Vec<f64>,
}

impl Stats {
    pub fn new<'a>(all: impl IntoIterator<Item = &'a Delays>) -> Self {
        let (mut n, mut sorted) = (0, vec![]);
        for d in all {
            n += d.len();
            sorted.extend(d.iter().flatten().copied());
        }
        sorted.sort_by(f64::total_cmp);
        Stats { n, lost: n - sorted.len(), late: sorted.iter().filter(|d| **d > LATE_MS).count(), sorted }
    }
    /// Counts messages that never arrived as infinitely late, so losing them cannot look good.
    pub fn percentile(&self, p: f64) -> f64 {
        let i = ((p / 100.0 * self.n as f64).ceil() as usize).max(1) - 1;
        self.sorted.get(i).copied().unwrap_or(f64::INFINITY)
    }
    pub fn unusable(&self) -> f64 {
        (self.late + self.lost) as f64 / self.n.max(1) as f64
    }
}

fn ms(v: f64) -> String {
    match v {
        v if v.is_infinite() => "never".into(),
        v if v < 10.0 => format!("{v:.1}"),
        v => format!("{v:.0}"),
    }
}

fn percent(a: usize, n: usize) -> String {
    format!("{:.2}%", 100.0 * a as f64 / n.max(1) as f64)
}

pub fn load(dir: &Path) -> Result<Vec<Record>> {
    let mut v = vec![];
    for e in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "json") {
            let r = serde_json::from_slice(&std::fs::read(&p)?).with_context(|| format!("bad result {}", p.display()))?;
            v.push(r);
        }
    }
    ensure!(!v.is_empty(), "no results in {}", dir.display());
    Ok(v)
}

type Key = (Workload, String, u16, u16, Candidate);

fn short(net: &str) -> String {
    match net.strip_prefix("file:") {
        Some(p) => Path::new(p).file_stem().map_or(p.into(), |s| s.to_string_lossy().into_owned()),
        None => net.into(),
    }
}

pub fn render(records: &[Record]) -> String {
    let mut groups: BTreeMap<Key, Vec<&Record>> = BTreeMap::new();
    for r in records {
        let c = &r.case;
        groups.entry((c.workload, short(&c.net), c.chunk_bytes, c.chunk_ms, c.candidate)).or_default().push(r);
    }
    let mut o = String::new();
    let guess = records.iter().any(|r| r.outcome.guess);
    if guess {
        o += "**These networks are guesses, not recordings. Do not use the results to choose a transport.**\n\n";
    }
    let late = records.iter().map(|r| r.outcome.relay_late_ms).fold(0.0, f64::max);
    let _ = writeln!(o, "{} runs. The test's own relay was never more than {} ms late.\n", records.len(), ms(late));
    let mut section = None;
    for ((w, net, bytes, every, c), rs) in &groups {
        let two = matches!(w, Workload::TwoSatellites | Workload::TwoSatellitesWait);
        if section != Some((*w, *bytes, *every)) {
            section = Some((*w, *bytes, *every));
            let _ = writeln!(o, "\n## {} ({bytes} bytes every {every} ms)\n", clap::ValueEnum::to_possible_value(w).unwrap().get_name());
            o += match w {
                _ if two => {
                    "| Network | Candidate | Requests | Role known: median, p95 (ms) | New primary heard: median, p95 (ms) | Wasted audio per request | Request audio lost |\n|---|---|---|---|---|---|---|\n"
                }
                Workload::Connect => "| Network | Candidate | Connections | Median | p95 | Largest | Failed |\n|---|---|---|---|---|---|---|\n",
                _ => "| Network | Candidate | Chunks | Median | p95 | p99 | Largest | Late | Never | kB/s sent | CPU ms/s: satellite, registry | Stop: median, p99 |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n",
            };
        }
        let _ = write!(o, "| {net} | {} | ", c.name());
        let get = |f: fn(&Record) -> &Delays| Stats::new(rs.iter().map(|r| f(r)));
        if two {
            let (role, sw) = (get(|r| &r.outcome.role), get(|r| &r.outcome.switch));
            let wasted: u64 = rs.iter().flat_map(|r| &r.outcome.wasted).map(|w| *w as u64).sum();
            let (gaps, all) = rs.iter().fold((0, 0), |a, r| (a.0 + r.outcome.gaps, a.1 + r.outcome.expected));
            let _ = writeln!(
                o,
                "{} | {}, {} | {}, {} | {:.1} kB | {} |",
                sw.n,
                ms(role.percentile(50.0)),
                ms(role.percentile(95.0)),
                ms(sw.percentile(50.0)),
                ms(sw.percentile(95.0)),
                wasted as f64 / 1e3 / sw.n.max(1) as f64,
                percent(gaps as usize, all as usize)
            );
        } else if *w == Workload::Connect {
            let s = get(|r| &r.outcome.connect);
            let max = ms(s.percentile(100.0));
            let _ = writeln!(o, "{} | {} | {} | {max} | {} |", s.n, ms(s.percentile(50.0)), ms(s.percentile(95.0)), s.lost);
        } else {
            let s = Stats::new(rs.iter().flat_map(|r| [&r.outcome.up, &r.outcome.down]));
            let sent: u64 = rs.iter().map(|r| r.outcome.bytes.iter().sum::<u64>()).sum();
            let secs: f64 = rs.iter().map(|r| r.case.seconds).sum();
            let cpu = |side: usize| rs.iter().map(|r| r.outcome.cpu_ms[side]).sum::<f64>() / secs;
            let stop = get(|r| &r.outcome.stop);
            let stop = if stop.n == 0 { "".into() } else { format!("{}, {}", ms(stop.percentile(50.0)), ms(stop.percentile(99.0))) };
            let _ = writeln!(
                o,
                "{} | {} | {} | {} | {} | {} | {} | {:.1} | {:.1}, {:.1} | {stop} |",
                s.n,
                ms(s.percentile(50.0)),
                ms(s.percentile(95.0)),
                ms(s.percentile(99.0)),
                s.sorted.last().map_or("".into(), |v| ms(*v)),
                percent(s.late, s.n),
                percent(s.lost, s.n),
                sent as f64 / secs / 1e3,
                cpu(0),
                cpu(1)
            );
        }
    }
    o += &marks(records, guess);
    o
}

fn marks(records: &[Record], guess: bool) -> String {
    let pick = |c: Candidate, nets: &[&str]| {
        let nets: Vec<String> = nets.iter().map(|n| n.to_string()).collect();
        let v: Vec<&Record> = records
            .iter()
            .filter(|r| r.case.candidate == c && nets.contains(&short(&r.case.net)) && r.case.chunk_bytes == 1024)
            .filter(|r| matches!(r.case.workload, Workload::Listen | Workload::Talk | Workload::Both | Workload::Interrupt | Workload::InterruptDown))
            .collect();
        let complete = nets.iter().all(|n| v.iter().any(|r| short(&r.case.net) == *n));
        complete.then(|| {
            (Stats::new(v.iter().flat_map(|r| [&r.outcome.up, &r.outcome.down])), Stats::new(v.iter().map(|r| &r.outcome.stop)))
        })
    };
    let mut o = String::from("\n## Pass marks\n\n");
    if guess {
        o += "The networks are guesses, so these only show how the marks work.\n\n";
    }
    let bad = ["far", "busy", "burst"];
    let tcp = pick(Candidate::Tcp, &bad);
    for c in [Candidate::QuicStream, Candidate::QuicDatagram] {
        let (Some((ta, ts)), Some((qa, qs))) = (&tcp, pick(c, &bad)) else {
            let _ = writeln!(o, "- {} against tcp: needs both, on far, busy and burst.", c.name());
            continue;
        };
        let (t99, q99) = (ts.percentile(99.0), qs.percentile(99.0));
        // If TCP has no problem, there is nothing for QUIC to halve.
        let audio = ta.unusable() > 0.0 && qa.unusable() <= ta.unusable() / 2.0;
        let stop = ts.n > 0 && qs.n > 0 && q99 <= t99 / 2.0;
        let _ = writeln!(
            o,
            "- {} against tcp: **{}**. Late or lost audio {:.2}% against {:.2}%. Slowest 1% of stops from {} ms against {} ms.",
            c.name(),
            if audio || stop { "passes" } else { "does not pass" },
            qa.unusable() * 100.0,
            ta.unusable() * 100.0,
            if qs.n > 0 { ms(q99) } else { "?".into() },
            if ts.n > 0 { ms(t99) } else { "?".into() },
        );
    }
    for c in [Candidate::CoapResend, Candidate::CoapResendFast] {
        for net in ["far", "busy"] {
            let Some((a, _)) = pick(c, &[net]) else { continue };
            let ok = a.late as f64 <= 0.01 * a.n as f64 && a.lost as f64 <= 0.001 * a.n as f64;
            let _ = writeln!(
                o,
                "- {} on {net}: **{}**. {} late, {} never arrived.",
                c.name(),
                if ok { "passes" } else { "does not pass" },
                percent(a.late, a.n),
                percent(a.lost, a.n)
            );
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_messages_count_as_the_slowest() {
        let d: Delays = (1..=98).map(|i| Some(i as f64)).chain([None, None]).collect();
        let s = Stats::new([&d]);
        assert_eq!((s.n, s.lost, s.late), (100, 2, 0));
        assert_eq!(s.percentile(50.0), 50.0);
        assert_eq!(s.percentile(98.0), 98.0);
        assert!(s.percentile(99.0).is_infinite());
    }
}
