//! When should a lost reliable message be sent again? Tries many rules in virtual time, on the networks of `sweep`.
//!
//! `timing links FILE` reads lines of `group name`, and tests one connection on each network.
//! `timing crowd` tests many devices that all want something from one small coordinator at the same moment.
//! Results go to standard output as tab-separated lines. `sweep/timing.py` calls this and writes the report.

#[allow(dead_code)]
#[path = "../src/profile.rs"]
mod profile;

use profile::{Loss, Profile, Rng, Track};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use vap_bench_core::timing::Timing;

// ---- The rules. Whole numbers only, no division, so that they show what a small device would run.

#[derive(Clone, Copy, PartialEq, Debug)]
enum Estimate {
    /// Always the first wait.
    Fixed,
    /// The mean and the variation of the round trip (RFC 6298), plus this many ms for a slow answer, as in QUIC.
    Smooth { extra: u32 },
    /// Twice the largest of the last 8 round trips.
    Largest,
}

/// What a round trip teaches if the message was sent more than once. Nobody knows which copy was answered.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Unclear {
    /// Nothing (Karn).
    Ignore,
    /// Nothing, but the next message starts with the wait that worked, until there is a clear round trip (RFC 6298).
    Keep,
    /// The time since the first copy, as in CoCoA. It is never too short.
    First,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Backoff {
    None,
    Half,
    Double,
    Triple,
    /// One early copy, and then doubling.
    TwiceThenDouble,
    /// The window grows by a factor of 1 + 1 / log2(w), or 1 + 1 / log2(log2(w)), for a window of w packets ("log" and
    /// "loglog-iterated" backoff, Bender and others, 2005). In theory, a crowd is done sooner than with doubling.
    Log,
    LogLog,
    /// The first wait times n * log2(n), for the n-th copy.
    NLogN,
    /// Rule X33: four times 40 ms, and then doubling, up to 1 s.
    Burst,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Jitter {
    None,
    /// CoAP: up to half longer. Chosen once for each message.
    Once,
    /// Up to a quarter, or half, longer. Chosen again for each copy.
    Quarter,
    Each,
    /// Between nothing and the whole wait ("full jitter").
    Full,
    /// A random moment in the window, and the next window starts when this one ends, as in that theory.
    /// But never sooner than an answer can come.
    Window,
    /// Between the first wait and three times the last one ("decorrelated jitter"). Replaces the backoff.
    Decorrelated,
}

#[derive(Clone, Copy, Debug)]
struct Rule {
    first: u32,
    floor: u32,
    estimate: Estimate,
    unclear: Unclear,
    backoff: Backoff,
    /// The longest wait.
    cap: u32,
    jitter: Jitter,
    /// The most copies after the first.
    copies: u32,
    /// Stop after this many ms.
    limit: u32,
    /// Use the code in `core` instead, which a device would run. Only `limit` still counts.
    core: bool,
}

const COAP: Rule = Rule {
    first: 2000,
    floor: 0,
    estimate: Estimate::Fixed,
    unclear: Unclear::Ignore,
    backoff: Backoff::Double,
    cap: u32::MAX,
    jitter: Jitter::Once,
    copies: 4,
    limit: u32::MAX,
    core: false,
};
const BASE: Rule = Rule {
    first: 1000,
    floor: 200,
    estimate: Estimate::Smooth { extra: 100 },
    unclear: Unclear::Keep,
    backoff: Backoff::Double,
    cap: 2000,
    jitter: Jitter::Quarter,
    copies: u32::MAX,
    limit: vap_bench_core::timing::LIMIT_MS,
    core: false,
};

/// The rules to compare, each with one change from `BASE`.
fn rules() -> Vec<(&'static str, Rule)> {
    use {Backoff::*, Estimate::*, Unclear::*};
    let b = BASE;
    vec![
        ("coap", COAP),
        ("fixed-1000", Rule { first: 1000, ..COAP }),
        ("fixed-500", Rule { first: 500, ..COAP }),
        ("fixed-200", Rule { first: 200, ..COAP }),
        ("x33", Rule { first: 40, estimate: Fixed, floor: 0, backoff: Burst, jitter: Jitter::None, ..b }),
        ("chosen", Rule { core: true, ..b }),
        ("base", b),
        ("floor-50", Rule { floor: 50, ..b }),
        ("floor-100", Rule { floor: 100, ..b }),
        ("floor-300", Rule { floor: 300, ..b }),
        ("floor-500", Rule { floor: 500, ..b }),
        ("no-extra", Rule { estimate: Smooth { extra: 0 }, ..b }),
        ("no-extra-floor-100", Rule { estimate: Smooth { extra: 0 }, floor: 100, ..b }),
        ("largest-of-8", Rule { estimate: Largest, ..b }),
        ("unclear-ignore", Rule { unclear: Ignore, ..b }),
        ("unclear-first", Rule { unclear: First, ..b }),
        ("backoff-none", Rule { backoff: None, ..b }),
        ("backoff-half", Rule { backoff: Half, ..b }),
        ("backoff-triple", Rule { backoff: Triple, ..b }),
        ("backoff-twice-then-double", Rule { backoff: TwiceThenDouble, ..b }),
        ("cap-1000", Rule { cap: 1000, ..b }),
        ("cap-none", Rule { cap: u32::MAX, ..b }),
        ("jitter-none", Rule { jitter: Jitter::None, ..b }),
        ("jitter-once", Rule { jitter: Jitter::Once, ..b }),
        ("jitter-each", Rule { jitter: Jitter::Each, ..b }),
        ("jitter-full", Rule { jitter: Jitter::Full, ..b }),
        ("jitter-decorrelated", Rule { jitter: Jitter::Decorrelated, ..b }),
        ("log", Rule { backoff: Log, cap: 1000, ..b }),
        ("loglog", Rule { backoff: LogLog, cap: 1000, ..b }),
        ("nlogn", Rule { backoff: NLogN, cap: 1000, ..b }),
        ("log-cap-none", Rule { backoff: Log, cap: u32::MAX, ..b }),
        ("loglog-cap-none", Rule { backoff: LogLog, cap: u32::MAX, ..b }),
        ("nlogn-cap-none", Rule { backoff: NLogN, cap: u32::MAX, ..b }),
        ("window-double", Rule { jitter: Jitter::Window, cap: u32::MAX, ..b }),
        ("window-log", Rule { backoff: Log, jitter: Jitter::Window, cap: u32::MAX, ..b }),
        ("window-loglog", Rule { backoff: LogLog, jitter: Jitter::Window, cap: u32::MAX, ..b }),
        ("window-double-1000", Rule { jitter: Jitter::Window, cap: 1000, ..b }),
        ("window-loglog-1000", Rule { backoff: LogLog, jitter: Jitter::Window, cap: 1000, ..b }),
        ("cap-500", Rule { cap: 500, ..b }),
        ("cap-1000-half", Rule { cap: 1000, backoff: Half, ..b }),
        ("cap-1000-twice", Rule { cap: 1000, backoff: TwiceThenDouble, ..b }),
        ("cap-1000-ignore", Rule { cap: 1000, unclear: Ignore, ..b }),
        ("cap-1000-jitter-none", Rule { cap: 1000, jitter: Jitter::None, ..b }),
        ("cap-1000-jitter-each", Rule { cap: 1000, jitter: Jitter::Each, ..b }),
        ("cap-1000-first-500", Rule { cap: 1000, first: 500, ..b }),
    ]
}

/// What a device keeps for each connection.
struct Timer {
    rule: Rule,
    core: Timing,
    /// 8 times the mean, and 4 times the variation, as in RFC 6298.
    mean8: u32,
    var4: u32,
    recent: [u32; 8],
    seen: u32,
    kept: u32,
    random: u32,
    /// For the message that waits.
    wait: u32,
    last: u32,
    once: u32,
}

impl Timer {
    fn new(rule: Rule, seed: u32) -> Self {
        Timer { rule, core: Timing::new(seed), mean8: 0, var4: 0, recent: [0; 8], seen: 0, kept: 0, random: seed | 1, wait: 0, last: 0, once: 0 }
    }

    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        // The low bits of the first numbers after a small seed are poor.
        self.random >> 16
    }

    /// `ms` times a random part of 1.
    fn part(&mut self, ms: u32) -> u32 {
        let r = self.random();
        (ms as u64 * r as u64 >> 16) as u32
    }

    fn learn(&mut self, ms: u32, clear: bool) {
        if self.rule.core {
            if clear {
                self.core.measured(ms);
            }
            return;
        }
        if !clear && self.rule.unclear != Unclear::First {
            if self.rule.unclear == Unclear::Keep {
                self.kept = self.wait;
            }
            return;
        }
        if clear {
            self.kept = 0;
        }
        self.recent[self.seen as usize & 7] = ms;
        if self.seen == 0 {
            (self.mean8, self.var4) = (ms << 3, ms << 1);
        } else {
            let off = ms.abs_diff(self.mean8 >> 3);
            self.var4 = self.var4 - (self.var4 >> 2) + off;
            self.mean8 = self.mean8 - (self.mean8 >> 3) + ms;
        }
        self.seen += 1;
    }

    fn base(&self) -> u32 {
        let r = &self.rule;
        if self.seen == 0 {
            return r.first.max(self.kept);
        }
        let v = match r.estimate {
            Estimate::Fixed => return r.first,
            Estimate::Smooth { extra } => (self.mean8 >> 3) + self.var4 + extra,
            Estimate::Largest => self.recent.iter().max().unwrap() << 1,
        };
        v.max(r.floor).max(self.kept).min(r.cap.max(r.floor))
    }

    /// The wait after copy `n`, where the first is 0. It includes the jitter.
    fn next(&mut self, n: u32) -> u32 {
        let r = self.rule;
        if r.core {
            return if n == 0 { self.core.first() } else { self.core.again() };
        }
        let base = self.base();
        if n == 0 {
            self.once = if r.jitter == Jitter::Once { self.part(base >> 1) } else { 0 };
            self.wait = base + self.once;
            self.last = base;
        } else {
            let w = self.wait;
            self.wait = match r.backoff {
                Backoff::None => w,
                Backoff::Half => w + (w >> 1),
                Backoff::Triple => w * 3,
                // A packet takes 5 ms here, as the quick coordinator below needs.
                Backoff::Log => w + (w as f64 / (w as f64 / 5.0).log2().max(1.0)) as u32,
                Backoff::LogLog => w + (w as f64 / (w as f64 / 5.0).log2().max(2.0).log2()) as u32,
                Backoff::NLogN => (base as f64 * (n + 1) as f64 * ((n + 1) as f64).log2()) as u32,
                Backoff::TwiceThenDouble if n == 1 => w,
                Backoff::Burst => return if n < 4 { 40 } else { (40 << (n - 3).min(5)).min(1000) },
                _ => w * 2,
            }
            .min(r.cap);
        }
        let w = self.wait;
        match r.jitter {
            Jitter::None | Jitter::Once => w,
            Jitter::Quarter => w + self.part(w >> 2),
            Jitter::Each => w + self.part(w >> 1),
            Jitter::Window => {
                // `last` is what was left of the window before.
                let left = if n == 0 { 0 } else { self.last };
                let at = self.part(w);
                self.last = w - at;
                (left + at).max(base)
            }
            Jitter::Full => self.part(w).max(1),
            Jitter::Decorrelated => {
                self.last = (base + self.part((self.last * 3).saturating_sub(base))).min(r.cap);
                self.last
            }
        }
    }
}

// ---- One connection

/// How long the other traffic in the access point's queue delays a packet, for each ms, and whether it is full.
/// A download in each direction fills the queue, slows down when it overflows, and grows again (CUBIC).
fn queues(limit: u32, ms: usize, rng: &mut Rng) -> [Vec<(f32, bool)>; 2] {
    // One packet takes 0.6 ms. `net.rs` gives the queue a few more places than its length in ms.
    let packets = (limit * 20_000 / 8 / 1500).max(1) + limit / 25;
    let limit = packets as f64 * 0.6;
    let mut out = [vec![], vec![]];
    let mut wmax = [0.0f64; 2].map(|_| limit * 2.0 + 6.0);
    let mut since = [0, 1].map(|_| -rng.range(0.0, 5000.0));
    let mut full = [0.0f64; 2];
    let mut q = [0.0f64; 2];
    for t in 0..ms {
        for d in 0..2 {
            let k = (wmax[d] / 0.6 * 0.3 / 0.4).cbrt();
            let x = (t as f64 - since[d]) / 1000.0 - k;
            let w = wmax[d] + 0.4 * x * x * x * 0.6;
            q[d] = (w - 5.0 - q[1 - d]).clamp(0.0, limit);
            let is_full = full[d] > 0.0;
            if is_full {
                full[d] -= 1.0;
                if full[d] <= 0.0 {
                    // The sender has noticed the loss, one round trip later.
                    wmax[d] = w.max(4.0);
                    since[d] = t as f64;
                }
            } else if q[d] >= limit {
                full[d] = 5.0 + q[0] + q[1];
            }
            out[d].push((q[d] as f32, is_full));
        }
    }
    out
}

struct Net {
    tracks: [Track; 2],
    queues: Option<[Vec<(f32, bool)>; 2]>,
    /// The internet beyond the access point, in each direction, before and after `change` (us).
    far: [u64; 2],
    change: u64,
}

struct Way {
    rng: Rng,
    last: u64,
    queued: u64,
}

impl Net {
    /// When a packet arrives, or `None` if it is lost. As in `net.rs`: first the queue, then the radio, in order.
    fn send(&self, w: &mut Way, d: usize, now: u64) -> Option<u64> {
        let mut t = now;
        if let Some(q) = &self.queues {
            let (ms, full) = q[d][(t / 1000) as usize % q[d].len()];
            if full && w.rng.unit() < 0.5 {
                return None;
            }
            w.queued = w.queued.max(t + (ms * 1000.0) as u64);
            t = w.queued;
        }
        let s = self.tracks[d].slots[(t / self.tracks[d].slot_us) as usize % self.tracks[d].slots.len()];
        let Loss::Chance(p) = s.loss else { unreachable!("only made-up networks") };
        if w.rng.unit() < p as f64 {
            return None;
        }
        w.last = w.last.max(t + s.delay_us as u64 + self.far[(now >= self.change) as usize]);
        Some(w.last)
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    Message,
    Timer { message: usize, n: u32 },
    AtReceiver { message: usize, n: u32 },
    Confirm { message: usize, n: u32 },
    AtSender { message: usize, n: u32 },
    Audio,
    AudioAnswer { sent: u64 },
}

#[derive(Default)]
struct Totals {
    delays: Vec<Option<u32>>,
    messages: u64,
    resent: u64,
    /// Copies after the one whose answer arrived first.
    needless: u64,
    /// The most time between the first copy and the last (ms).
    span: u32,
}

const SECONDS: u64 = 400;

struct Load {
    /// The time between messages (ms).
    gap: (f64, f64),
    /// Audio goes the same way, at 50 a second. Every 32nd asks for an answer (rule X21), which shows the round trip.
    audio: bool,
    /// Length of a run (s), and how long to wait for late messages at the end.
    seconds: u64,
    drain: u64,
}

fn link(net: &Net, rule: Rule, load: &Load, seed: u64, out: &mut Totals) {
    let mut app = Rng::new(seed);
    let mut ways = [1, 2].map(|i| Way { rng: Rng::new(seed ^ i << 40), last: 0, queued: 0 });
    let mut timer = Timer::new(rule, app.next() as u32);
    let mut q = BinaryHeap::new();
    q.push(Reverse((300_000, Event::Message)));
    if load.audio {
        q.push(Reverse((300_000, Event::Audio)));
    }
    let (mut created, mut arrived, mut confirm_at) = (vec![], vec![], vec![]);
    let mut waiting = VecDeque::new();
    // The open message, the time of its first copy, and the copies after it.
    let mut open: Option<(usize, u64, u32)> = None;
    let mut audio = 0u32;
    let end = load.seconds * 1_000_000;
    let ms = |us: u64| (us / 1000) as u32;
    while let Some(Reverse((now, e))) = q.pop() {
        if now > end + load.drain * 1_000_000 {
            break;
        }
        match e {
            Event::Message => {
                if now < end {
                    waiting.push_back(created.len());
                    created.push(now);
                    arrived.push(None::<u64>);
                    confirm_at.push(u64::MAX);
                    q.push(Reverse((now + (app.range(load.gap.0, load.gap.1) * 1000.0) as u64, Event::Message)));
                }
            }
            Event::Timer { message, n } => {
                if let Some((m, first, copies)) = open.filter(|o| o.0 == message && o.2 + 1 == n) {
                    if n > rule.copies || ms(now - first) >= rule.limit {
                        open = None;
                    } else {
                        open = Some((m, first, copies + 1));
                        out.resent += 1;
                        out.span = out.span.max(ms(now - first));
                        if let Some(t) = net.send(&mut ways[0], 0, now) {
                            q.push(Reverse((t, Event::AtReceiver { message, n })));
                        }
                        let w = timer.next(n) as u64 * 1000;
                        q.push(Reverse((now + w, Event::Timer { message, n: n + 1 })));
                    }
                }
            }
            Event::AtReceiver { message, n } => {
                let new = arrived[message].is_none();
                if new {
                    arrived[message] = Some(now);
                    // The application is sometimes slow. Then the message is confirmed after 100 ms.
                    confirm_at[message] = now + if app.unit() < 0.1 { 100_000 } else { 200 };
                }
                if new || now >= confirm_at[message] {
                    q.push(Reverse((now.max(confirm_at[message]), Event::Confirm { message, n })));
                }
            }
            Event::Confirm { message, n } => {
                if let Some(t) = net.send(&mut ways[1], 1, now) {
                    q.push(Reverse((t, Event::AtSender { message, n })));
                }
            }
            Event::AtSender { message, n } => {
                if let Some((_, first, copies)) = open.filter(|o| o.0 == message) {
                    out.needless += (copies - n) as u64;
                    timer.learn(ms(now - first), copies == 0);
                    open = None;
                }
            }
            Event::Audio => {
                if now < end {
                    q.push(Reverse((now + 20_000, Event::Audio)));
                }
                audio += 1;
                if let Some(t) = net.send(&mut ways[0], 0, now) {
                    if audio.is_multiple_of(32) {
                        if let Some(back) = net.send(&mut ways[1], 1, t + 200) {
                            q.push(Reverse((back, Event::AudioAnswer { sent: now })));
                        }
                    }
                }
            }
            Event::AudioAnswer { sent } => timer.learn(ms(now - sent), true),
        }
        if open.is_none() {
            if let Some(message) = waiting.pop_front() {
                open = Some((message, now, 0));
                if let Some(t) = net.send(&mut ways[0], 0, now) {
                    q.push(Reverse((t, Event::AtReceiver { message, n: 0 })));
                }
                let w = timer.next(0) as u64 * 1000;
                q.push(Reverse((now + w, Event::Timer { message, n: 1 })));
            }
        }
    }
    out.messages += created.len() as u64;
    out.delays.extend(created.iter().zip(&arrived).map(|(c, a)| a.map(|a| ms(a - c))));
}

fn percentile(v: &[Option<u32>], p: f64) -> String {
    let i = ((p / 100.0 * v.len() as f64).ceil() as usize).max(1) - 1;
    v[i].map_or("never".into(), |x| x.to_string())
}

fn links(path: &str) {
    let text = std::fs::read_to_string(path).expect("the list of networks");
    let nets: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once('\t')).collect();
    // `check` is the load of `run.rs`, to compare with the measurements there. Those had no answers for audio the other way.
    let loads = [
        ("check", Load { gap: (300.0, 1000.0), audio: false, seconds: 40, drain: 3 }),
        ("idle", Load { gap: (1000.0, 5000.0), audio: false, seconds: SECONDS, drain: 600 }),
        ("audio", Load { gap: (1000.0, 5000.0), audio: true, seconds: SECONDS, drain: 600 }),
    ];
    let rules = rules();
    // The home, and then links over the internet: near, far, and one that becomes much slower halfway.
    let fars: [(&str, [u64; 2]); 4] = [("home", [0, 0]), ("internet-40", [20, 20]), ("internet-300", [150, 150]), ("jump", [10, 400])];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(HashMap::<(usize, usize, usize, String), Totals>::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((group, name)) = nets.get(i) else { break };
                for (f, (_, far)) in fars.iter().enumerate() {
                    let p = Profile::load(name, SECONDS as f64 + 60.0, 7).expect("a network");
                    let n = p.tracks[0].slots.len();
                    let queues = p.queue_ms.map(|l| queues(l, n, &mut Rng::new(i as u64)));
                    let net = Net { tracks: p.tracks, queues, far: far.map(|ms| ms * 1000), change: SECONDS * 500_000 };
                    for (l, (_, load)) in loads.iter().enumerate() {
                        for (r, (_, rule)) in rules.iter().enumerate() {
                            let mut t = Totals::default();
                            for repeat in 0..if load.seconds < SECONDS { 30 } else { 3 } {
                                link(&net, *rule, load, (i as u64) << 8 | repeat, &mut t);
                            }
                            let mut done = done.lock().unwrap();
                            for g in ["all", group, name] {
                                let all = done.entry((f, l, r, g.to_string())).or_default();
                                all.delays.extend(&t.delays);
                                all.messages += t.messages;
                                all.resent += t.resent;
                                all.needless += t.needless;
                                all.span = all.span.max(t.span);
                            }
                        }
                    }
                }
            });
        }
    });
    println!("far\tload\trule\tgroup\tmessages\tp50\tp95\tp99\tp999\tnever\tresent\tneedless\tspan");
    for ((f, l, r, g), mut t) in done.into_inner().unwrap() {
        t.delays.sort_by_key(|d| d.unwrap_or(u32::MAX));
        let never = t.delays.iter().filter(|d| d.is_none()).count();
        let p = [50.0, 95.0, 99.0, 99.9].map(|p| percentile(&t.delays, p)).join("\t");
        let each = |n: u64| n as f64 / t.messages as f64;
        println!(
            "{}\t{}\t{}\t{g}\t{}\t{p}\t{never}\t{:.5}\t{:.5}\t{}",
            fars[f].0, loads[l].0, rules[r].0, t.messages, each(t.resent), each(t.needless), t.span
        );
    }
}

// ---- Many devices and one coordinator

struct Crowd {
    name: &'static str,
    /// The time to work on one new message, and on a copy of an old one (us).
    work: u64,
    copy: u64,
    /// The packets that the coordinator can hold. The rest is lost.
    room: usize,
    /// All start within this time (us).
    within: u64,
}

/// Each device sends three messages, one after the other: a key exchange and `Connect`.
/// Returns when each device was ready, or gave up, and the number of packets.
fn crowd(c: &Crowd, devices: usize, rule: Rule, same_seed: bool, seed: u64) -> (Vec<Option<u32>>, u64, u64) {
    const STEPS: u32 = 3;
    let mut rng = Rng::new(seed);
    // Kind 0: a timer. 1: a packet reaches the coordinator. 2: it has finished one. 3: an answer reaches the device.
    let mut q = BinaryHeap::new();
    let mut timers: Vec<_> = (0..devices).map(|_| Timer::new(rule, if same_seed { 77 } else { rng.next() as u32 })).collect();
    // For each device: the step, the copies, and the time of the first copy.
    let mut state = vec![(0u32, 0u32, 0u64); devices];
    let mut ready = vec![None; devices];
    let mut out = vec![false; devices];
    let mut known = vec![0u32; devices];
    let mut room = VecDeque::<(usize, u32)>::new();
    let (mut packets, mut dropped) = (0, 0);
    for d in 0..devices {
        q.push(Reverse(((rng.unit() * c.within as f64) as u64, 0, d, 0, 0)));
    }
    while let Some(Reverse((now, kind, d, step, n))) = q.pop() {
        match kind {
            0 => {
                let (s, copies, first) = &mut state[d];
                if *s != step || out[d] || ready[d].is_some() || (n > 0 && *copies + 1 != n) {
                    continue;
                }
                if n == 0 {
                    *first = now;
                } else if n > rule.copies || (now - *first) / 1000 >= rule.limit as u64 {
                    out[d] = true;
                    continue;
                }
                *copies = n;
                packets += 1;
                q.push(Reverse((now + 1500 + rng.exp(1000.0) as u64, 1, d, step, n)));
                q.push(Reverse((now + timers[d].next(n) as u64 * 1000, 0, d, step, n + 1)));
            }
            1 => {
                if room.len() >= c.room {
                    dropped += 1;
                    continue;
                }
                room.push_back((d, step));
                if room.len() == 1 {
                    let w = if known[d] > step { c.copy } else { c.work };
                    q.push(Reverse((now + w, 2, d, step, 0)));
                }
            }
            2 => {
                room.pop_front();
                known[d] = known[d].max(step + 1);
                q.push(Reverse((now + 1500 + rng.exp(1000.0) as u64, 3, d, step, 0)));
                if let Some(&(d, step)) = room.front() {
                    let w = if known[d] > step { c.copy } else { c.work };
                    q.push(Reverse((now + w, 2, d, step, 0)));
                }
            }
            _ => {
                let (s, copies, first) = &mut state[d];
                if *s != step || out[d] {
                    continue;
                }
                timers[d].learn(((now - *first) / 1000) as u32, *copies == 0);
                (*s, *copies) = (*s + 1, 0);
                if *s == STEPS {
                    ready[d] = Some((now / 1000) as u32);
                } else {
                    q.push(Reverse((now, 0, d, *s, 0)));
                }
            }
        }
    }
    (ready, packets, dropped)
}

fn crowds() {
    let kinds = [
        // Every packet of a crowd arrives together. 5 ms of work for each, and little memory for packets.
        Crowd { name: "quick", work: 5_000, copy: 500, room: 8, within: 1 },
        Crowd { name: "quick-spread", work: 5_000, copy: 500, room: 8, within: 2_000_000 },
        // A microcontroller that needs 100 ms for each step of a key exchange.
        Crowd { name: "slow", work: 100_000, copy: 500, room: 8, within: 1 },
        Crowd { name: "slow-spread", work: 100_000, copy: 500, room: 8, within: 2_000_000 },
    ];
    println!("crowd\tdevices\tseeds\trule\tp50\tp95\tlast\tfailed\tpackets\tdropped");
    for c in &kinds {
        for devices in [5, 20, 50, 200] {
            for (same, limited) in [(false, false), (true, false), (false, true)] {
                for (name, mut rule) in rules() {
                    // The limit would hide the differences: 50 devices need 15 s of work from a slow coordinator.
                    if rule.limit == BASE.limit && !limited {
                        rule.limit = 120_000;
                    }
                    let runs = if devices > 50 { 60 } else { 300u64 };
                    let (mut all, mut last, mut packets, mut dropped, mut failed) = (vec![], vec![], 0, 0, 0);
                    for seed in 0..runs {
                        let (ready, p, d) = crowd(c, devices, rule, same, seed);
                        failed += ready.iter().filter(|r| r.is_none()).count();
                        last.push(ready.iter().flatten().max().copied());
                        all.extend(ready);
                        (packets, dropped) = (packets + p, dropped + d);
                    }
                    all.sort_by_key(|d| d.unwrap_or(u32::MAX));
                    last.sort_by_key(|d| d.unwrap_or(u32::MAX));
                    let each = |n: u64| n as f64 / (runs * devices as u64) as f64;
                    println!(
                        "{}\t{devices}\t{}\t{name}\t{}\t{}\t{}\t{:.4}\t{:.2}\t{:.2}",
                        c.name,
                        if limited { "own, 10 s limit" } else if same { "same" } else { "own" },
                        percentile(&all, 50.0),
                        percentile(&all, 95.0),
                        percentile(&last, 50.0),
                        each(failed as u64),
                        each(packets),
                        each(dropped)
                    );
                }
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        ["links", path] => links(path),
        ["crowd"] => crowds(),
        _ => panic!("use `timing links FILE` or `timing crowd`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coap_waits_as_in_rfc_7252() {
        for seed in 1..200 {
            let mut t = Timer::new(COAP, seed);
            let w: Vec<_> = (0..5).map(|n| t.next(n)).collect();
            assert!((2000..=3000).contains(&w[0]));
            assert!((1..5).all(|i| w[i] == w[0] << i));
        }
    }

    #[test]
    fn a_steady_round_trip_gives_that_time_plus_the_extra() {
        let mut t = Timer::new(Rule { floor: 0, ..BASE }, 1);
        assert_eq!(t.base(), 1000);
        (0..100).for_each(|_| t.learn(300, true));
        assert!((400..=412).contains(&t.base()), "{}", t.base());
    }

    #[test]
    fn without_loss_every_message_arrives_once() {
        let p = Profile::load("sim:every=1000/lasts=0/loss=0", 460.0, 0).unwrap();
        let net = Net { tracks: p.tracks, queues: None, far: [0, 0], change: 0 };
        let mut t = Totals::default();
        link(&net, BASE, &Load { gap: (300.0, 1000.0), audio: false, seconds: SECONDS, drain: 3 }, 1, &mut t);
        assert!(t.resent == 0 && t.delays.iter().all(|d| d.is_some_and(|d| d < 20)));
    }
}
