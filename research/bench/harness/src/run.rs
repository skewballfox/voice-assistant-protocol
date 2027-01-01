//! One run: a candidate, a workload and a network. Results are raw, so that `report` can combine runs.

use crate::link::{self, Candidate, In, Link};
use crate::net::{self, REGISTRY};
use crate::profile::{Profile, Rng};
use anyhow::{Context, Result};
use bytes::Bytes;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::time::{sleep, sleep_until, timeout};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize, Deserialize, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Workload {
    /// Audio to the registry
    Listen,
    /// Audio to the satellite
    Talk,
    /// Audio both ways
    Both,
    /// `talk`, with stop messages from the satellite at random times
    Interrupt,
    /// `talk`, with stop messages from the registry, so in the same direction as the audio
    InterruptDown,
    /// Connect again and again
    Connect,
    /// Two satellites hear the same request, and the primary changes halfway
    TwoSatellites,
    /// As two-satellites, but audio waits until the registry gives a role
    TwoSatellitesWait,
}

#[derive(Clone, Debug, clap::Args, Serialize, Deserialize)]
pub struct Case {
    #[arg(long, value_enum)]
    pub candidate: Candidate,
    #[arg(long, value_enum)]
    pub workload: Workload,
    /// Built-in network, or file:PATH from `record`
    #[arg(long, default_value = "good")]
    pub net: String,
    #[arg(long, default_value_t = 60.0)]
    pub seconds: f64,
    /// Bytes of audio in each chunk
    #[arg(long, default_value_t = 1024, value_parser = clap::value_parser!(u16).range(8..=1024))]
    pub chunk_bytes: u16,
    #[arg(long, default_value_t = 32, value_parser = clap::value_parser!(u16).range(5..))]
    pub chunk_ms: u16,
    /// Selects a different part of the network's pattern
    #[arg(long, default_value_t = 0)]
    pub repeat: u32,
}

/// Milliseconds from sending to arrival. `None` means that it never arrived.
pub type Delays = Vec<Option<f64>>;

#[derive(Default, Serialize, Deserialize)]
pub struct Outcome {
    /// Audio to the registry.
    pub up: Delays,
    /// Audio to the satellite.
    pub down: Delays,
    /// Stop messages.
    pub stop: Delays,
    /// From starting to connect until the registry has the first message.
    pub connect: Delays,
    /// Two satellites: from wake word to each satellite knowing its role.
    pub role: Delays,
    /// Two satellites: from the decision to change until audio from the new primary.
    pub switch: Delays,
    /// Two satellites: audio bytes sent by the released satellite, for each request.
    pub wasted: Vec<u32>,
    /// Two satellites: chunks of the request that no primary delivered, out of `expected`.
    pub gaps: u32,
    pub expected: u32,
    /// IP bytes and packets sent, to the registry and to the satellites.
    pub bytes: [u64; 2],
    pub packets: [u64; 2],
    pub dropped: [u64; 2],
    pub relay_late_ms: f64,
    /// Processor time used after connecting, by the satellite and by the registry.
    #[serde(default)]
    pub cpu_ms: [f64; 2],
    pub guess: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Record {
    pub case: Case,
    pub outcome: Outcome,
}

/// Times at which numbered things were sent and first received.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<Times>>>);
type Times = (Instant, Option<Instant>);

impl Log {
    fn sent(&self) -> usize {
        let mut l = self.0.lock().unwrap();
        l.push((Instant::now(), None));
        l.len() - 1
    }
    fn received(&self, i: usize) {
        if let Some(e) = self.0.lock().unwrap().get_mut(i) {
            e.1.get_or_insert_with(Instant::now);
        }
    }
    fn delays(&self) -> Delays {
        self.0.lock().unwrap().iter().map(|(s, r)| r.map(|r| (r - *s).as_secs_f64() * 1e3)).collect()
    }
}

/// Processor time used by the calling thread, including the kernel's work for it.
/// Each side of a test runs on one thread.
fn cpu_ms() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is valid for the call. This clock always exists on Linux.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

/// How long to wait for late messages at the end.
const DRAIN: Duration = Duration::from_secs(3);
const CONNECT_LIMIT: Duration = Duration::from_secs(20);

fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime").block_on(f)
}

async fn play(audio: tokio::sync::mpsc::UnboundedSender<Bytes>, case: Case, log: Log) {
    let mut t = tokio::time::interval(Duration::from_millis(case.chunk_ms as u64));
    let end = Instant::now() + Duration::from_secs_f64(case.seconds);
    // Not all zeros, in case anything compresses.
    let mut rng = Rng::new(1);
    while Instant::now() < end {
        t.tick().await;
        let chunk: Vec<u8> = (0..case.chunk_bytes).map(|_| rng.next() as u8).collect();
        log.sent();
        if audio.send(chunk.into()).is_err() {
            return;
        }
    }
}

/// Sends stop messages at random times.
async fn stops(control: &tokio::sync::mpsc::UnboundedSender<Bytes>, case: &Case, log: &Log) {
    let mut rng = Rng::new(case.repeat as u64);
    let end = Instant::now() + Duration::from_secs_f64(case.seconds);
    loop {
        sleep(Duration::from_secs_f64(rng.range(0.3, 1.0))).await;
        if Instant::now() > end {
            break;
        }
        let _ = control.send(numbered(b's', log.sent()));
    }
}

async fn hear(mut rx: tokio::sync::mpsc::UnboundedReceiver<In>, audio: Log, control: Log) {
    while let Some(m) = rx.recv().await {
        match m {
            In::Audio(seq, _) => audio.received(seq as usize),
            In::Control(b) => {
                // The first message can arrive here too, after the audio. Do not count it as a stop.
                if let (Some(b's'), Some(Ok(i))) = (b.first(), b.get(1..5).map(|b| b.try_into())) {
                    control.received(u32::from_be_bytes(i) as usize);
                }
            }
        }
    }
}

fn numbered(kind: u8, i: usize) -> Bytes {
    [&[kind][..], &(i as u32).to_be_bytes()].concat().into()
}

pub fn run(case: &Case) -> Result<Record> {
    net::enter()?;
    link::prepare();
    let limit = case.seconds + 60.0;
    let profile = Profile::load(&case.net, limit, case.repeat)?;
    let guess = profile.guess;
    if matches!(case.workload, Workload::TwoSatellites | Workload::TwoSatellitesWait) {
        return crate::satellites::run(case, profile);
    }
    let (up, down, stop, hello) = (Log::default(), Log::default(), Log::default(), Log::default());
    let stop_down = case.workload == Workload::InterruptDown;
    let (l1, l2) = ((up.clone(), down.clone(), stop.clone(), hello.clone()), (up.clone(), down.clone(), stop.clone(), hello.clone()));
    let (ready, wait_ready) = tokio::sync::oneshot::channel::<()>();
    let (up_on, down_on, stop_on) = match case.workload {
        Workload::Listen => (true, false, false),
        Workload::Talk => (false, true, false),
        Workload::Both => (true, true, false),
        Workload::InterruptDown => (false, true, false),
        _ => (false, true, true),
    };
    let connects = if case.workload == Workload::Connect { (case.seconds / 0.5).ceil() as u16 } else { 0 };

    let satellite = |start: Instant| {
        block_on(async {
            let (up, down, stop, hello) = l1;
            wait_ready.await.context("registry did not start")?;
            sleep_until((start + Duration::from_millis(300)).into()).await;
            if connects > 0 {
                let mut tasks = vec![];
                for i in 0..connects {
                    let n = hello.sent();
                    let c = case.candidate;
                    tasks.push(tokio::spawn(async move {
                        let l = timeout(CONNECT_LIMIT, link::connect(c, (REGISTRY, 5000 + i).into(), numbered(b'h', n))).await;
                        sleep(DRAIN).await;
                        drop(l);
                    }));
                    sleep(Duration::from_millis(500)).await;
                }
                for t in tasks {
                    t.await?;
                }
                return Ok(0.0);
            }
            let n = hello.sent();
            let Link { audio, control, rx } =
                timeout(CONNECT_LIMIT, link::connect(case.candidate, (REGISTRY, 5000).into(), numbered(b'h', n)))
                    .await
                    .context("connecting took too long")??;
            let before = cpu_ms();
            tokio::spawn(hear(rx, down, stop.clone()));
            let play = async {
                if up_on {
                    play(audio.clone(), case.clone(), up).await
                } else {
                    sleep(Duration::from_secs_f64(case.seconds)).await
                }
            };
            let stops = async {
                if stop_on {
                    stops(&control, case, &stop).await
                }
            };
            tokio::join!(play, stops);
            sleep(DRAIN + Duration::from_secs(1)).await;
            anyhow::Ok(cpu_ms() - before)
        })
    };
    let registry = |_: Instant| {
        block_on(async {
            let (up, down, stop, hello) = l2;
            if connects > 0 {
                let mut tasks = vec![];
                for i in 0..connects {
                    let l = link::listen(case.candidate, (REGISTRY, 5000 + i).into()).await?;
                    let hello = hello.clone();
                    tasks.push(tokio::spawn(async move {
                        let Ok(Ok(mut l)) = timeout(Duration::from_secs(600), l.accept()).await else { return };
                        if let Some(In::Control(b)) = l.rx.recv().await {
                            hello.received(u32::from_be_bytes(b[1..5].try_into().unwrap()) as usize);
                        }
                        sleep(DRAIN).await;
                    }));
                }
                let _ = ready.send(());
                sleep(Duration::from_secs_f64(connects as f64 * 0.5) + DRAIN * 2).await;
                return Ok(0.0);
            }
            let l = link::listen(case.candidate, (REGISTRY, 5000).into()).await?;
            let _ = ready.send(());
            let mut link = timeout(CONNECT_LIMIT + Duration::from_secs(5), l.accept()).await.context("nobody connected")??;
            let first = timeout(CONNECT_LIMIT, link.rx.recv()).await?.context("connection closed")?;
            if let In::Control(_) = first {
                hello.received(0);
            }
            // With datagrams, audio can overtake the first message.
            if let In::Audio(seq, _) = first {
                up.received(seq as usize);
            }
            let before = cpu_ms();
            tokio::spawn(hear(link.rx, up, stop.clone()));
            if stop_down {
                tokio::join!(play(link.audio.clone(), case.clone(), down), stops(&link.control, case, &stop));
            } else if down_on {
                play(link.audio.clone(), case.clone(), down).await;
            } else {
                sleep(Duration::from_secs_f64(case.seconds)).await;
            }
            sleep(DRAIN).await;
            drop(link.control);
            anyhow::Ok(cpu_ms() - before)
        })
    };
    let (a, b, c) = net::between(profile, case.repeat as u64, satellite, registry)?;
    let cpu = [a.context("satellite")?, b.context("registry")?];
    let mut outcome =
        Outcome { up: up.delays(), down: down.delays(), stop: stop.delays(), connect: hello.delays(), cpu_ms: cpu, guess, ..Default::default() };
    outcome.count(&c);
    Ok(Record { case: case.clone(), outcome })
}

impl Outcome {
    pub fn count(&mut self, c: &net::Counters) {
        for d in 0..2 {
            self.bytes[d] = c.bytes[d].load(Relaxed);
            self.packets[d] = c.packets[d].load(Relaxed);
            self.dropped[d] = c.dropped[d].load(Relaxed);
        }
        self.relay_late_ms = c.relay_late_us.load(Relaxed) as f64 / 1e3;
    }
}
