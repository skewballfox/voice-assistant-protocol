//! Two private networks joined by a relay that delays and drops packets.
//!
//! Side A holds the satellites, side B the registry. Neither can reach the real network.

use crate::profile::{Loss, Profile, Rng, Track};
use anyhow::{bail, ensure, Context, Result};
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::Ipv4Addr;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SATELLITE: Ipv4Addr = Ipv4Addr::new(10, 77, 0, 1);
pub const REGISTRY: Ipv4Addr = Ipv4Addr::new(10, 77, 0, 2);
/// Other people's traffic, which is not counted.
pub const BULK_PORT: u16 = 9;
/// The speed of the access point when a queue is wanted. One packet of 1,500 bytes takes 0.6 ms.
const QUEUE_MBIT: u32 = 20;

#[derive(Default)]
pub struct Counters {
    pub bytes: [AtomicU64; 2],
    pub packets: [AtomicU64; 2],
    pub dropped: [AtomicU64; 2],
    /// Largest time by which the relay itself was late.
    pub relay_late_us: AtomicU64,
}

/// Starts this program again as root of a private user and network namespace.
pub fn enter() -> Result<()> {
    if std::env::var_os("VAP_BENCH_NS").is_some() {
        return Ok(());
    }
    let status = Command::new("unshare")
        .arg("-rn")
        .arg(std::env::current_exe()?)
        .args(std::env::args_os().skip(1))
        .env("VAP_BENCH_NS", "1")
        .status()
        .context("cannot run unshare")?;
    std::process::exit(status.code().unwrap_or(1))
}

fn run(cmd: &str) -> Result<()> {
    let mut w = cmd.split_whitespace();
    let out = Command::new(w.next().unwrap()).args(w).output().with_context(|| format!("cannot run {cmd}"))?;
    ensure!(out.status.success(), "{cmd}: {}", String::from_utf8_lossy(&out.stderr).trim());
    Ok(())
}

/// Creates the network device for the calling thread's namespace.
fn device(addr: Ipv4Addr, queue_ms: Option<u32>) -> Result<File> {
    let tun = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/net/tun")
        .context("cannot open /dev/net/tun")?;
    #[repr(C)]
    struct IfReq {
        name: [u8; 16],
        flags: libc::c_short,
        pad: [u8; 22],
    }
    let mut req = IfReq { name: [0; 16], flags: (libc::IFF_TUN | libc::IFF_NO_PI) as _, pad: [0; 22] };
    req.name[..4].copy_from_slice(b"vap0");
    // SAFETY: `req` is a valid `ifreq` that outlives the call, and the descriptor is open.
    if unsafe { libc::ioctl(tun.as_raw_fd(), libc::TUNSETIFF as _, &mut req) } < 0 {
        bail!("cannot create network device: {}", std::io::Error::last_os_error());
    }
    run("ip link set lo up")?;
    run(&format!("ip addr add {addr}/24 dev vap0"))?;
    run("ip link set vap0 mtu 1500 up")?;
    if let Some(ms) = queue_ms {
        let packets = (ms * QUEUE_MBIT * 1000 / 8 / 1500).max(1) + ms / 25;
        run(&format!("tc qdisc replace dev vap0 root netem rate {QUEUE_MBIT}mbit limit {packets}"))?;
    }
    Ok(tun)
}

/// Runs `a` and `b` on their own threads and networks, and returns both results.
pub fn between<A: Send, B: Send>(
    profile: Profile,
    seed: u64,
    a: impl FnOnce(Instant) -> A + Send,
    b: impl FnOnce(Instant) -> B + Send,
) -> Result<(A, B, Arc<Counters>)> {
    let counters = Arc::new(Counters::default());
    let queue = profile.queue_ms;
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<File>)>();
    std::thread::scope(|s| {
        let (go_a, wait_a) = std::sync::mpsc::channel::<Instant>();
        let (go_b, wait_b) = std::sync::mpsc::channel::<Instant>();
        let txa = tx.clone();
        let ha = s.spawn(move || {
            let _ = txa.send((0, device(SATELLITE, queue)));
            wait_a.recv().ok().map(|t| {
                if queue.is_some() {
                    bulk(SATELLITE, REGISTRY);
                }
                a(t)
            })
        });
        let hb = s.spawn(move || {
            // SAFETY: no pointers. It moves only this thread to a new network.
            let r = if unsafe { libc::unshare(libc::CLONE_NEWNET) } < 0 {
                Err(std::io::Error::last_os_error()).context("unshare")
            } else {
                device(REGISTRY, queue)
            };
            let _ = tx.send((1, r));
            wait_b.recv().ok().map(|t| {
                if queue.is_some() {
                    bulk(REGISTRY, SATELLITE);
                }
                b(t)
            })
        });
        let mut dev = [None, None];
        for _ in 0..2 {
            let (i, d) = rx.recv()?;
            dev[i] = Some(d?);
        }
        let dev = dev.map(Option::unwrap);
        let start = Instant::now();
        let c = counters.clone();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop2 = stop.clone();
        let relay = s.spawn(move || relay(dev, profile, seed, start, &c, &stop2));
        go_a.send(start)?;
        go_b.send(start)?;
        let (ra, rb) = (ha.join(), hb.join());
        stop.store(true, Relaxed);
        relay.join().expect("relay thread")?;
        let (Ok(Some(ra)), Ok(Some(rb))) = (ra, rb) else { bail!("a side of the test failed") };
        Ok((ra, rb, counters.clone()))
    })
}

/// One endless download in each direction, using the kernel's own TCP. Ends with the process.
fn bulk(own: Ipv4Addr, other: Ipv4Addr) {
    use std::net::{TcpListener, TcpStream};
    // New threads stay on the network of the thread that starts them.
    let l = TcpListener::bind((own, BULK_PORT)).expect("bulk listener");
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().expect("bulk accept");
        let mut b = vec![0; 1 << 16];
        while matches!(s.read(&mut b), Ok(n) if n > 0) {}
    });
    std::thread::spawn(move || {
        let mut s = loop {
            match TcpStream::connect((other, BULK_PORT)) {
                Ok(s) => break s,
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let b = vec![0; 1 << 16];
        while s.write_all(&b).is_ok() {}
    });
}

struct Direction {
    track: Track,
    rng: Rng,
    slot: u64,
    in_slot: u32,
    queue: VecDeque<(Instant, Vec<u8>)>,
    last: Instant,
}

impl Direction {
    /// When to deliver a packet that arrives now, or `None` to lose it.
    /// Other people's traffic is delayed but never lost at random. Their own Wi-Fi would resend it, and the sender
    /// would otherwise take each loss for a full queue, slow down, and leave the queue empty.
    fn decide(&mut self, start: Instant, now: Instant, bulk: bool) -> Option<Instant> {
        let slot = (now - start).as_micros() as u64 / self.track.slot_us;
        if slot != self.slot {
            (self.slot, self.in_slot) = (slot, 0);
        }
        self.in_slot += 1;
        let s = self.track.slots[slot as usize % self.track.slots.len()];
        let lost = !bulk && match s.loss {
            Loss::First => self.in_slot == 1,
            Loss::Chance(p) => self.rng.unit() < p as f64,
        };
        if lost {
            return None;
        }
        // Wi-Fi delivers in order, so a delayed packet also holds back the ones behind it.
        self.last = self.last.max(now + Duration::from_micros(s.delay_us as u64));
        Some(self.last)
    }
}

fn is_bulk(p: &[u8]) -> bool {
    let h = (p[0] as usize & 15) * 4;
    p[0] >> 4 == 4
        && p.get(9) == Some(&6)
        && p.len() >= h + 4
        && [h, h + 2].iter().any(|i| u16::from_be_bytes([p[*i], p[i + 1]]) == BULK_PORT)
}

fn relay(
    mut dev: [File; 2],
    profile: Profile,
    seed: u64,
    start: Instant,
    c: &Counters,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<()> {
    let mut i = 0;
    let mut dir = profile.tracks.map(|track| {
        i += 1;
        Direction { track, rng: Rng::new(seed ^ i << 40), slot: u64::MAX, in_slot: 0, queue: VecDeque::new(), last: start }
    });
    let mut buf = [0; 2048];
    while !stop.load(Relaxed) {
        for (d, dir) in dir.iter_mut().enumerate() {
            loop {
                match dev[d].read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        // The kernel also sends IPv6 discovery packets. Leave them out.
                        if buf[0] >> 4 != 4 {
                            continue;
                        }
                        let count = !is_bulk(&buf[..n]);
                        if count {
                            c.bytes[d].fetch_add(n as u64, Relaxed);
                            c.packets[d].fetch_add(1, Relaxed);
                        }
                        match dir.decide(start, Instant::now(), !count) {
                            Some(at) => dir.queue.push_back((at, buf[..n].to_vec())),
                            None if count => {
                                c.dropped[d].fetch_add(1, Relaxed);
                            }
                            None => {}
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e).context("relay read"),
                }
            }
            while dir.queue.front().is_some_and(|p| p.0 <= Instant::now()) {
                let (at, p) = dir.queue.pop_front().unwrap();
                c.relay_late_us.fetch_max(at.elapsed().as_micros() as u64, Relaxed);
                let _ = dev[1 - d].write(&p);
            }
        }
        let next = dir.iter().filter_map(|d| d.queue.front()).map(|p| p.0).min();
        let wait = next.map_or(Duration::from_millis(50), |t| t.saturating_duration_since(Instant::now()));
        let ts = libc::timespec { tv_sec: 0, tv_nsec: wait.min(Duration::from_millis(50)).subsec_nanos() as _ };
        let mut fds = [0, 1].map(|i: usize| libc::pollfd { fd: dev[i].as_raw_fd(), events: libc::POLLIN, revents: 0 });
        // SAFETY: `fds` and `ts` are valid for the call, and the length matches.
        unsafe { libc::ppoll(fds.as_mut_ptr(), 2, &ts, std::ptr::null()) };
    }
    Ok(())
}
