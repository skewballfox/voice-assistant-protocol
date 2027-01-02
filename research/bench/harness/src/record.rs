//! Records how a real network behaves, as a pattern for `--net file:PATH`.
//!
//! Both computers send a numbered packet every 32 ms. Their clocks need not agree: the offset
//! and drift are removed afterwards. That assumes the shortest delay is the same both ways.

use anyhow::{ensure, Context, Result};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const EVERY: Duration = Duration::from_millis(32);
const SIZE: usize = 1024;
const MAX_SECONDS: u64 = 3600;

/// A clock for one computer. The offset and drift are only for testing.
#[derive(Clone, Copy)]
pub struct Clock {
    base: Instant,
    start_us: i64,
    drift: f64,
}

impl Clock {
    pub fn new(offset_us: i64, drift: f64) -> Self {
        let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros() as i64;
        Clock { base: Instant::now(), start_us: start + offset_us, drift }
    }
    fn us(&self) -> i64 {
        self.start_us + (self.base.elapsed().as_micros() as f64 * (1.0 + self.drift)) as i64
    }
}

/// Sequence number, time sent and time received, each time on the clock of that computer.
type Arrival = (u32, i64, i64);

/// Sends and receives at the same time, then waits a moment for late packets.
fn exchange(s: &UdpSocket, key: u64, count: u32, clock: Clock) -> Result<Vec<Arrival>> {
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let start = Instant::now();
            let mut p = [0u8; SIZE];
            p[..8].copy_from_slice(&key.to_be_bytes());
            for i in 0..count {
                std::thread::sleep((EVERY * i).saturating_sub(start.elapsed()));
                p[8..12].copy_from_slice(&i.to_be_bytes());
                p[12..20].copy_from_slice(&clock.us().to_be_bytes());
                let _ = s.send(&p);
            }
        });
        let end = Instant::now() + EVERY * count + Duration::from_secs(3);
        s.set_read_timeout(Some(Duration::from_millis(200)))?;
        let (mut got, mut b) = (vec![], [0u8; 2048]);
        while Instant::now() < end {
            let Ok(n) = s.recv(&mut b) else { continue };
            let now = clock.us();
            if n == SIZE && b[..8] == key.to_be_bytes() {
                let seq = u32::from_be_bytes(b[8..12].try_into()?);
                if seq < count {
                    got.push((seq, i64::from_be_bytes(b[12..20].try_into()?), now));
                }
            }
        }
        Ok(got)
    })
}

pub fn serve(addr: SocketAddr, clock: Clock, once: bool) -> Result<()> {
    let l = TcpListener::bind(addr).with_context(|| format!("cannot listen on {addr}"))?;
    println!("Waiting for `vap-bench record` on {}. Press Ctrl+C to stop.", l.local_addr()?);
    loop {
        let (s, peer) = l.accept()?;
        println!("Recording with {}", peer.ip());
        match serve_one(s, peer.ip(), l.local_addr()?, clock) {
            Ok(n) => println!("Done: received {n} packets"),
            Err(e) => eprintln!("Recording failed: {e:#}"),
        }
        if once {
            return Ok(());
        }
    }
}

fn serve_one(mut s: TcpStream, peer: IpAddr, local: SocketAddr, clock: Clock) -> Result<usize> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    std::io::Read::take(&s, 64).read_to_string_line(&mut line)?;
    let mut f = line.split_whitespace();
    ensure!(f.next() == Some("vap-record-1"), "not a vap-bench client");
    let key: u64 = f.next().context("no key")?.parse()?;
    let count: u32 = f.next().context("no count")?.parse()?;
    ensure!(count as u64 <= MAX_SECONDS * 1000 / 32, "recording is too long");
    let u = UdpSocket::bind((local.ip(), 0))?;
    writeln!(s, "{}", u.local_addr()?.port())?;
    // Send only to the computer that asked, once it has shown that it receives there.
    u.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut b = [0; 2048];
    loop {
        let (n, from) = u.recv_from(&mut b).context("no packets from the client: is UDP blocked by a firewall?")?;
        if from.ip() == peer && n == 9 && b[..8] == key.to_be_bytes() {
            u.connect(from)?;
            break;
        }
    }
    writeln!(s, "go")?;
    let got = exchange(&u, key, count, clock)?;
    let mut out = String::new();
    for (seq, a, b) in &got {
        out += &format!("{seq} {a} {b}\n");
    }
    s.write_all(out.as_bytes())?;
    s.write_all(b"end\n")?;
    Ok(got.len())
}

trait ReadLine {
    fn read_to_string_line(self, out: &mut String) -> Result<()>;
}
impl<R: std::io::Read> ReadLine for R {
    fn read_to_string_line(self, out: &mut String) -> Result<()> {
        BufReader::new(self).read_line(out)?;
        Ok(())
    }
}

pub fn record(server: SocketAddr, seconds: u64, out: &Path, note: &str, clock: Clock) -> Result<String> {
    ensure!((10..=MAX_SECONDS).contains(&seconds), "record between 10 and {MAX_SECONDS} seconds");
    ensure!(!out.exists(), "{} already exists", out.display());
    let count = (seconds * 1000 / 32) as u32;
    let key = crate::profile::Rng::new(clock.us() as u64 ^ (std::process::id() as u64) << 40).next();
    let mut s = TcpStream::connect_timeout(&server, Duration::from_secs(10)).with_context(|| format!("cannot reach {server}"))?;
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    writeln!(s, "vap-record-1 {key} {count}")?;
    let mut r = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let port: u16 = line.trim().parse().context("the other side did not answer")?;
    let u = UdpSocket::bind(if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" })?;
    u.connect((server.ip(), port))?;
    // The start packet can be lost too, so repeat it.
    let mut go = false;
    s.set_read_timeout(Some(Duration::from_millis(300)))?;
    line.clear();
    for _ in 0..25 {
        u.send(&[&key.to_be_bytes()[..], &[0]].concat())?;
        if r.read_line(&mut line).is_ok() && line.trim() == "go" {
            go = true;
            break;
        }
    }
    ensure!(go, "the other side did not start: is UDP blocked by a firewall?");
    let down = exchange(&u, key, count, clock)?;
    s.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut up = vec![];
    loop {
        line.clear();
        ensure!(r.read_line(&mut line)? > 0, "the connection closed before the results arrived");
        if line == "end\n" {
            break;
        }
        let v: Vec<i64> = line.split_whitespace().map(str::parse).collect::<Result<_, _>>()?;
        ensure!(v.len() == 3, "bad result line");
        up.push((v[0] as u32, v[1], v[2]));
    }
    let tracks = delays(&up, &down, count)?;
    let mut text = format!("# vap-bench trace 1 slot_us={}\n# {}\n", EVERY.as_micros(), note.replace('\n', " "));
    for (d, t) in tracks.iter().enumerate() {
        for v in t {
            text += &v.map_or(format!("{d},lost\n"), |v| format!("{d},{v}\n"));
        }
    }
    if let Some(p) = out.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(out, text)?;
    Ok(summary(&tracks))
}

type Tracks = [Vec<Option<u32>>; 2];

/// Turns times on two clocks into delays in microseconds.
fn delays(up: &[Arrival], down: &[Arrival], count: u32) -> Result<Tracks> {
    ensure!(!up.is_empty() && !down.is_empty(), "nothing arrived in one direction");
    let slot = |a: &Arrival| a.0 as f64;
    // Half the difference between the shortest delays each way is the clock offset.
    // Take it at several moments, and the median slope between them is the drift.
    let parts = (count / 300).clamp(1, 60) as usize;
    let shortest = |v: &[Arrival]| {
        let mut m = vec![None::<(i64, f64)>; parts];
        for a in v {
            let e = &mut m[a.0 as usize * parts / count as usize];
            if e.is_none_or(|e| a.2 - a.1 < e.0) {
                *e = Some((a.2 - a.1, slot(a)));
            }
        }
        m
    };
    let points: Vec<(f64, f64)> = shortest(up)
        .iter()
        .zip(shortest(down))
        .filter_map(|(u, d)| u.zip(d))
        .map(|(u, d)| ((u.1 + d.1) / 2.0, (u.0 - d.0) as f64 / 2.0))
        .collect();
    let mut slopes: Vec<f64> = (0..points.len())
        .flat_map(|i| (i + 1..points.len()).map(move |j| (i, j)))
        .filter(|(i, j)| points[*j].0 != points[*i].0)
        .map(|(i, j)| (points[j].1 - points[i].1) / (points[j].0 - points[i].0))
        .collect();
    slopes.sort_by(f64::total_cmp);
    let slope = slopes.get(slopes.len() / 2).copied().unwrap_or(0.0);
    let fix = |v: &[Arrival], sign: f64| -> Vec<(u32, f64)> {
        v.iter().map(|a| (a.0, (a.2 - a.1) as f64 - sign * slope * slot(a))).collect()
    };
    let (up, down) = (fix(up, 1.0), fix(down, -1.0));
    let min = |v: &[(u32, f64)]| v.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
    let (mu, md) = (min(&up), min(&down));
    let one_way = ((mu + md) / 2.0).max(0.0);
    let track = |v: &[(u32, f64)], m: f64| {
        let mut t = vec![None; count as usize];
        for (seq, d) in v {
            t[*seq as usize].get_or_insert((d - m + one_way) as u32);
        }
        t
    };
    Ok([track(&up, mu), track(&down, md)])
}

pub fn summary(t: &Tracks) -> String {
    let mut o = String::from("| Direction | Packets | Lost | Median (ms) | p99 (ms) | Largest (ms) | Longest gap (ms) |\n|---|---|---|---|---|---|---|\n");
    for (name, t) in ["To the server", "From the server"].iter().zip(t) {
        let mut v: Vec<u32> = t.iter().flatten().copied().collect();
        v.sort();
        let at = |p: usize| v.get((v.len() * p / 100).min(v.len().saturating_sub(1))).map_or(0.0, |v| *v as f64 / 1e3);
        let gap = t.split(|x| x.is_some()).map(|g| g.len()).max().unwrap_or(0) as u128 * EVERY.as_millis();
        let lost = 100.0 * (t.len() - v.len()) as f64 / t.len() as f64;
        o += &format!("| {name} | {} | {lost:.2}% | {:.1} | {:.1} | {:.1} | {gap} |\n", t.len(), at(50), at(99), at(100));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_clock_offset_and_drift() {
        // True delays: 2 ms at best, sometimes 30 ms. The server clock is 5 s ahead and 50 ppm fast.
        let n = 9000;
        let server = |t: i64| t + 5_000_000 + t / 20_000;
        let delay = |i: u32| if i % 7 == 0 { 30_000 } else { 2_000 + (i % 5) as i64 * 100 };
        let (mut up, mut down) = (vec![], vec![]);
        for i in 0..n {
            let t = i as i64 * 32_000;
            up.push((i, t, server(t + delay(i))));
            down.push((i, server(t), t + delay(i + 3)));
        }
        up.remove(100);
        let [u, d] = delays(&up, &down, n).unwrap();
        assert_eq!(u[100], None);
        for i in (0..n).filter(|i| *i != 100) {
            assert!((u[i as usize].unwrap() as i64 - delay(i)).abs() < 300, "{i}: {:?}", u[i as usize]);
            assert!((d[i as usize].unwrap() as i64 - delay(i + 3)).abs() < 300, "{i}: {:?}", d[i as usize]);
        }
    }
}
