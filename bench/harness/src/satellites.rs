//! Two satellites hear the same request. The registry picks one, then changes its mind.
//!
//! How the registry chooses is not part of the protocol. The times below only drive the test.

use crate::link::{self, In, Link};
use crate::net::{self, REGISTRY};
use crate::profile::{Profile, Rng};
use crate::run::{Case, Outcome, Record, Workload};
use anyhow::{Context, Result};
use bytes::Bytes;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;
use tokio::time::{interval, sleep, sleep_until, timeout};

/// How long the registry waits for other satellites.
const WINDOW: Duration = Duration::from_millis(100);
const REQUEST: Duration = Duration::from_millis(3000);
const SWITCH: Duration = Duration::from_millis(1500);
const PAUSE: Duration = Duration::from_millis(1500);
/// How far apart the satellites notice the wake word.
const SKEW_MS: f64 = 60.0;

const START: u8 = 1;
const PRIMARY: u8 = 2;
const RELEASED: u8 = 3;

#[derive(Clone)]
struct Trial {
    wake: [Instant; 2],
    role: [Option<Instant>; 2],
    first_primary: Option<u8>,
    switched: Option<Instant>,
    new_audio: Option<Instant>,
    got: Vec<bool>,
}

type Trials = Arc<Mutex<Vec<Trial>>>;
/// For each satellite, the trial, position and time of every chunk it sent.
type Index = Arc<Mutex<[Vec<(u16, u16, Instant)>; 2]>>;

fn message(kind: u8, trial: u16, value: u16) -> Bytes {
    let (t, v) = (trial.to_be_bytes(), value.to_be_bytes());
    // Padded to about the size of a real ListenStart.
    [&[kind, t[0], t[1], v[0], v[1]][..], &[0; 27]].concat().into()
}

fn parse(b: &[u8]) -> Option<(u8, u16, u16)> {
    Some((*b.first()?, u16::from_be_bytes(b.get(1..3)?.try_into().ok()?), u16::from_be_bytes(b.get(3..5)?.try_into().ok()?)))
}

pub fn run(case: &Case, profile: Profile) -> Result<Record> {
    let trials: Trials = Default::default();
    let index: Index = Default::default();
    let guess = profile.guess;
    let count = (case.seconds / (REQUEST + PAUSE).as_secs_f64()).ceil() as u16;
    let chunks = (REQUEST.as_millis() / case.chunk_ms as u128) as u16;
    let (ready, wait_ready) = tokio::sync::oneshot::channel::<()>();
    let (t1, t2, i1, i2) = (trials.clone(), trials.clone(), index.clone(), index.clone());

    let satellites = |start: Instant| {
        rt().block_on(async {
            wait_ready.await.context("registry did not start")?;
            sleep_until((start + Duration::from_millis(300)).into()).await;
            let mut wakes = vec![];
            for s in 0..2u16 {
                let addr = (REGISTRY, 5000 + s).into();
                let l = timeout(Duration::from_secs(20), link::connect(case.candidate, addr, message(0, 0, 0)))
                    .await
                    .context("connecting took too long")??;
                let (tx, rx) = unbounded_channel();
                wakes.push(tx);
                tokio::spawn(satellite(s as usize, l, rx, t1.clone(), i1.clone(), case.clone(), chunks));
            }
            sleep(Duration::from_millis(500)).await;
            let mut rng = Rng::new(case.repeat as u64);
            for t in 0..count {
                let now = Instant::now();
                let skew = Duration::from_secs_f64(rng.range(0.0, SKEW_MS) / 1e3);
                let late = (rng.next() & 1) as usize;
                let mut wake = [now; 2];
                wake[late] += skew;
                let strong = (rng.next() & 1) as usize;
                t1.lock().unwrap().push(Trial {
                    wake,
                    role: [None; 2],
                    first_primary: None,
                    switched: None,
                    new_audio: None,
                    got: vec![false; chunks as usize],
                });
                for s in 0..2 {
                    let _ = wakes[s].send((t, now, wake[s], if s == strong { 60 } else { 50 }));
                }
                sleep(REQUEST + PAUSE).await;
            }
            sleep(Duration::from_secs(3)).await;
            anyhow::Ok(())
        })
    };
    let registry = |_: Instant| {
        rt().block_on(async {
            let mut listening = vec![];
            for s in 0..2 {
                listening.push(link::listen(case.candidate, (REGISTRY, 5000 + s).into()).await?);
            }
            let _ = ready.send(());
            let (tx, rx) = unbounded_channel();
            let mut control = vec![];
            for (s, l) in listening.into_iter().enumerate() {
                let mut l = timeout(Duration::from_secs(25), l.accept()).await.context("nobody connected")??;
                control.push(l.control.clone());
                let tx = tx.clone();
                tokio::spawn(async move {
                    let _keep = l.audio;
                    while let Some(m) = l.rx.recv().await {
                        let _ = tx.send((s, m));
                    }
                });
            }
            let end = Duration::from_millis(3500) + (REQUEST + PAUSE) * count as u32;
            let _ = timeout(end, decide(control, rx, t2, i2, case.chunk_ms, chunks)).await;
            anyhow::Ok(())
        })
    };
    let (a, b, c) = net::between(profile, case.repeat as u64, satellites, registry)?;
    a.context("satellites")?;
    b.context("registry")?;

    let mut o = Outcome { guess, ..Default::default() };
    let ms = |a: Instant, b: Option<Instant>| b.map(|b| b.saturating_duration_since(a).as_secs_f64() * 1e3);
    let index = index.lock().unwrap();
    for (i, t) in trials.lock().unwrap().iter().enumerate() {
        // Audio is wasted if the registry had already chosen, or later chose, the other satellite.
        let wasted = (0..2).flat_map(|s| index[s].iter().map(move |c| (s, c))).filter(|(s, c)| {
            let first = t.first_primary.is_none_or(|p| p as usize == *s);
            let after_change = t.switched.is_some_and(|w| c.2 >= w);
            c.0 as usize == i && first == after_change
        });
        o.wasted.push(wasted.count() as u32 * case.chunk_bytes as u32);
        o.role.extend((0..2).map(|s| ms(t.wake[s], t.role[s])));
        // If the registry never heard a request, there was no change to measure.
        o.switch.push(t.switched.and_then(|s| ms(s, t.new_audio)));
        o.gaps += t.got.iter().filter(|g| !**g).count() as u32;
        o.expected += chunks as u32;
    }
    o.count(&c);
    Ok(Record { case: case.clone(), outcome: o })
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime")
}

/// Trial, start of the audio, time of the wake word, loudness.
type Wake = (u16, Instant, Instant, u16);

async fn satellite(
    me: usize,
    mut link: Link,
    mut wakes: tokio::sync::mpsc::UnboundedReceiver<Wake>,
    trials: Trials,
    index: Index,
    case: Case,
    chunks: u16,
) {
    let eager = case.workload == Workload::TwoSatellites;
    let chunk = Duration::from_millis(case.chunk_ms as u64);
    let mut tick = interval(Duration::from_millis(4));
    let mut now: Option<Wake> = None;
    let (mut started, mut next, mut role) = (false, 0u16, None::<u8>);
    let data = Bytes::from(vec![0x5a; case.chunk_bytes as usize]);
    loop {
        tokio::select! {
            w = wakes.recv() => {
                let Some(w) = w else { return };
                (now, started, next, role) = (Some(w), false, 0, None);
            }
            m = link.rx.recv() => {
                let Some(m) = m else { return };
                let In::Control(b) = m else { continue };
                let Some((kind, t, from)) = parse(&b) else { continue };
                if now.is_none_or(|n| n.0 != t) || !matches!(kind, PRIMARY | RELEASED) {
                    continue;
                }
                trials.lock().unwrap()[t as usize].role[me].get_or_insert_with(Instant::now);
                if kind == PRIMARY && role != Some(PRIMARY) {
                    // Both satellites keep the audio in memory, so the new primary can go back.
                    next = if role.is_none() && eager { next.max(from) } else { from };
                }
                role = Some(kind);
            }
            _ = tick.tick() => {
                let Some((t, start, wake, loud)) = now else { continue };
                if Instant::now() < wake {
                    continue;
                }
                if !started {
                    let _ = link.control.send(message(START, t, loud));
                    started = true;
                }
                let may_send = role == Some(PRIMARY) || (eager && role.is_none());
                while may_send && next < chunks && start + chunk * (next as u32 + 1) <= Instant::now() {
                    index.lock().unwrap()[me].push((t, next, Instant::now()));
                    let _ = link.audio.send(data.clone());
                    next += 1;
                }
            }
        }
    }
}

#[derive(Default)]
struct Choice {
    heard: Vec<(usize, u16)>,
    first: Option<Instant>,
    primary: Option<usize>,
    chosen_at: Option<Instant>,
    switched: bool,
    /// First chunk wanted from the new primary.
    from: u16,
}

async fn decide(
    control: Vec<tokio::sync::mpsc::UnboundedSender<Bytes>>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<(usize, In)>,
    trials: Trials,
    index: Index,
    chunk_ms: u16,
    chunks: u16,
) {
    let mut choices: HashMap<u16, Choice> = HashMap::new();
    let mut tick = interval(Duration::from_millis(5));
    loop {
        tokio::select! {
            m = rx.recv() => {
                let Some((s, m)) = m else { return };
                match m {
                    In::Control(b) => {
                        let Some((START, t, loud)) = parse(&b) else { continue };
                        let c = choices.entry(t).or_default();
                        c.first.get_or_insert_with(Instant::now);
                        c.heard.push((s, loud));
                        if c.primary.is_some() {
                            // Too late to be chosen first.
                            let _ = control[s].send(message(RELEASED, t, 0));
                        }
                    }
                    In::Audio(seq, _) => {
                        let Some(&(t, at, _)) = index.lock().unwrap()[s].get(seq as usize) else { continue };
                        let c = choices.entry(t).or_default();
                        let trial = &mut trials.lock().unwrap()[t as usize];
                        if c.switched && c.primary == Some(s) && at >= c.from {
                            trial.new_audio.get_or_insert_with(Instant::now);
                        }
                        // Any satellite's copy will do: both hear the same request.
                        trial.got[at as usize] = true;
                    }
                }
            }
            _ = tick.tick() => {
                for (&t, c) in choices.iter_mut() {
                    let Some(first) = c.first else { continue };
                    if c.primary.is_none() && first.elapsed() >= WINDOW {
                        let best = c.heard.iter().max_by_key(|h| h.1).unwrap().0;
                        c.primary = Some(best);
                        c.chosen_at = Some(Instant::now());
                        trials.lock().unwrap()[t as usize].first_primary = Some(best as u8);
                        for &(s, _) in &c.heard {
                            let _ = control[s].send(message(if s == best { PRIMARY } else { RELEASED }, t, 0));
                        }
                    }
                    if !c.switched && c.heard.len() == 2 && first.elapsed() >= SWITCH && c.chosen_at.is_some() {
                        let old = c.primary.unwrap();
                        let trial = &mut trials.lock().unwrap()[t as usize];
                        // Ask for everything after the last chunk received without a gap.
                        c.from = trial.got.iter().position(|g| !g).unwrap_or(chunks as usize) as u16;
                        c.from = c.from.min((first.elapsed().as_millis() / chunk_ms as u128) as u16);
                        c.primary = Some(1 - old);
                        c.switched = true;
                        trial.switched = Some(Instant::now());
                        let _ = control[old].send(message(RELEASED, t, 0));
                        let _ = control[1 - old].send(message(PRIMARY, t, c.from));
                    }
                }
            }
        }
    }
}
