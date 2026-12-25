//! Checks the test equipment itself, without any candidate.

use crate::net::{self, REGISTRY, SATELLITE};
use crate::profile::{Loss, Profile, Rng};
use crate::record::{self, Clock};
use anyhow::{ensure, Result};
use std::net::UdpSocket;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

/// Sends plain UDP through a network and compares what arrives with what the profile asked for.
pub fn network(name: &str, seconds: f64) -> Result<()> {
    net::enter()?;
    let p = Profile::load(name, seconds, 0)?;
    let busy = p.queue_ms.is_some();
    let t = crate::profile::Track { slot_us: p.tracks[0].slot_us, slots: p.tracks[0].slots.clone() };
    let used = ((seconds * 1e6) as u64 / t.slot_us) as usize;
    let slots: Vec<_> = t.slots.iter().take(used).copied().collect();
    let want_loss = slots.iter().map(|s| if let Loss::Chance(p) = s.loss { p as f64 } else { 0.0 }).sum::<f64>() / used as f64;
    let every = Duration::from_millis(4);
    let n = (seconds / every.as_secs_f64()) as usize;
    let sender = move |start: Instant| {
        let s = UdpSocket::bind((SATELLITE, 4000)).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let mut sent = vec![];
        for i in 0..n {
            std::thread::sleep((every * i as u32).saturating_sub(start.elapsed()));
            sent.push(Instant::now());
            let _ = s.send_to(&(i as u32).to_be_bytes(), (REGISTRY, 4000));
        }
        sent
    };
    let receiver = move |start: Instant| {
        let s = UdpSocket::bind((REGISTRY, 4000)).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let (mut got, mut b) = (vec![], [0; 16]);
        while start.elapsed().as_secs_f64() < seconds + 1.0 {
            if s.recv(&mut b).is_ok() {
                got.push((u32::from_be_bytes(b[..4].try_into().unwrap()) as usize, Instant::now()));
            }
        }
        got
    };
    let (sent, got, c) = net::between(p, 0, sender, receiver)?;
    let mut have: Vec<f64> = got.iter().map(|(i, t)| (*t - sent[*i]).as_secs_f64() * 1e3).collect();
    let ordered = got.windows(2).all(|w| w[0].0 < w[1].0);
    // What the profile asks for: the same moments many times over, with different packets lost.
    // Packets stay in order, and lost packets do not hold back the others.
    let mut rng = Rng::new(99);
    let mut want: Vec<f64> = vec![];
    for _ in 0..20 {
        let mut last = 0.0f64;
        for (i, s) in slots.iter().enumerate() {
            let at = i as f64 * t.slot_us as f64 / 1e3;
            if !matches!(s.loss, Loss::Chance(p) if rng.unit() < p as f64) {
                last = last.max(at + s.delay_us as f64 / 1e3);
                want.push(last - at);
            }
        }
    }
    have.sort_by(f64::total_cmp);
    want.sort_by(f64::total_cmp);
    let at = |v: &[f64], p: f64| v.get((v.len() as f64 * p) as usize).copied().unwrap_or(f64::NAN);
    println!("{name}: {} packets, in order: {ordered}, relay at most {:.1} ms late", n, c.relay_late_us.load(Relaxed) as f64 / 1e3);
    let lost = 1.0 - got.len() as f64 / n as f64;
    println!("  loss: {:.2}% (asked {:.2}%)", lost * 100.0, want_loss * 100.0);
    for q in [0.5, 0.95, 0.99] {
        println!("  p{:.0} delay: {:.1} ms (asked {:.1})", q * 100.0, at(&have, q), at(&want, q));
        // `busy` adds a real queue, so its delay is not decided in advance.
        if !busy {
            ensure!((at(&have, q) - at(&want, q)).abs() < 1.0 + 0.1 * at(&want, q), "delay is wrong");
        }
    }
    ensure!(ordered, "packets arrived out of order");
    ensure!(busy || (lost - want_loss).abs() < 0.004 + 0.4 * want_loss, "loss is wrong");
    Ok(())
}

/// Records an emulated network with wrong clocks, and prints what the recorder found.
pub fn recorder(name: &str, seconds: u64, out: &Path) -> Result<()> {
    net::enter()?;
    let p = Profile::load(name, seconds as f64 + 20.0, 0)?;
    let client = |_: Instant| {
        std::thread::sleep(Duration::from_millis(300));
        record::record((REGISTRY, 7700).into(), seconds, out, &format!("made from {name}"), Clock::new(0, 0.0))
    };
    let server = |_: Instant| record::serve((REGISTRY, 7700).into(), Clock::new(-7_000_000, 40e-6), true);
    let (a, b, _) = net::between(p, 0, client, server)?;
    b?;
    println!("{}", a?);
    Profile::read(out)?;
    Ok(())
}
