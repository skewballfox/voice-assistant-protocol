//! The candidates. Each one carries numbered audio chunks and control messages, both ways.

use anyhow::{bail, Context as _, Result};
use bytes::{Buf, Bytes, BytesMut};
use clap::ValueEnum;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use vap_bench_core::coap::{self, Body, Message, ACK, CON, NON, POST};
use vap_bench_core::oscore::{Context, RequestId};
use vap_bench_core::resend::{Receiver, Report, Sender, REPORT_MAX};
use vap_bench_core::timing::{self, Timing};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize, Deserialize, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Candidate {
    /// TLS 1.3 over TCP, everything on one connection
    Tcp,
    /// QUIC, audio on its own stream
    QuicStream,
    /// QUIC, audio in datagrams with selective resend
    QuicDatagram,
    /// CoAP and OSCORE, every message acknowledged, one at a time
    CoapCon,
    /// CoAP and OSCORE, audio unacknowledged with selective resend
    CoapResend,
    /// As coap-resend, but control messages are repeated after 200 ms instead of 2 s
    CoapResendFast,
    /// As coap-resend, but control messages are unacknowledged requests, sent again until a response arrives (rule X33)
    CoapRepeat,
    /// As coap-resend, but the wait follows the measured round trip
    CoapTimed,
}

impl Candidate {
    pub fn name(self) -> String {
        self.to_possible_value().unwrap().get_name().to_string()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum In {
    Audio(u32, Bytes),
    Control(Bytes),
}

/// Chunks must be sent in order, numbered from 0.
pub struct Link {
    pub audio: UnboundedSender<Bytes>,
    pub control: UnboundedSender<Bytes>,
    pub rx: UnboundedReceiver<In>,
}

/// The transport's end of a `Link`.
struct Inner {
    audio: UnboundedReceiver<Bytes>,
    control: UnboundedReceiver<Bytes>,
    tx: UnboundedSender<In>,
}

fn pair() -> (Link, Inner) {
    let ((audio, a), (control, c), (tx, rx)) = (unbounded_channel(), unbounded_channel(), unbounded_channel());
    (Link { audio, control, rx }, Inner { audio: a, control: c, tx })
}

/// Chunks a device keeps for resending: 2 s at 32 ms.
type Buffer = Sender<64, 1100>;

const ALPN: &[u8] = b"vap-bench";
const AUDIO: u8 = 1;
const CONTROL: u8 = 2;
const REPORT: u8 = 3;

fn tls() -> &'static (Arc<rustls::ServerConfig>, Arc<rustls::ClientConfig>) {
    static T: OnceLock<(Arc<rustls::ServerConfig>, Arc<rustls::ClientConfig>)> = OnceLock::new();
    T.get_or_init(|| {
        // Deprecated only because it has no post-quantum key exchange. Its small first packets suit this test.
        #[allow(deprecated)]
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let k = rcgen::generate_simple_self_signed(vec!["registry".into()]).expect("certificate");
        let cert = CertificateDer::from(k.cert.der().to_vec());
        let key = PrivateKeyDer::Pkcs8(k.key_pair.serialize_der().into());
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.clone()).expect("certificate");
        let v = &[&rustls::version::TLS13];
        let mut s = rustls::ServerConfig::builder_with_provider(ring.clone())
            .with_protocol_versions(v)
            .expect("TLS 1.3")
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)
            .expect("server TLS");
        let mut c =
            rustls::ClientConfig::builder_with_provider(ring).with_protocol_versions(v).expect("TLS 1.3").with_root_certificates(roots).with_no_client_auth();
        s.alpn_protocols = vec![ALPN.into()];
        c.alpn_protocols = vec![ALPN.into()];
        // Every connection starts from nothing, for a fair comparison.
        c.resumption = rustls::client::Resumption::disabled();
        (Arc::new(s), Arc::new(c))
    })
}

pub enum Listening {
    Tcp(TcpListener),
    Quic(quinn::Endpoint, Candidate),
    Coap(UdpSocket, Candidate),
}

/// Opens the registry's socket. Clients may connect as soon as this returns.
pub async fn listen(c: Candidate, addr: SocketAddr) -> Result<Listening> {
    Ok(match c {
        Candidate::Tcp => Listening::Tcp(TcpListener::bind(addr).await?),
        Candidate::QuicStream | Candidate::QuicDatagram => {
            let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls().0.clone())?;
            Listening::Quic(quinn::Endpoint::server(quinn::ServerConfig::with_crypto(Arc::new(crypto)), addr)?, c)
        }
        _ => Listening::Coap(UdpSocket::bind(addr).await?, c),
    })
}

impl Listening {
    /// Waits for one satellite.
    pub async fn accept(self) -> Result<Link> {
        let (link, inner) = pair();
        match self {
            Listening::Tcp(l) => {
                let (s, _) = l.accept().await?;
                s.set_nodelay(true)?;
                let s = tokio_rustls::TlsAcceptor::from(tls().0.clone()).accept(s).await?;
                spawn_tcp(s, inner);
            }
            Listening::Quic(e, c) => {
                let conn = e.accept().await.context("closed")?.await?;
                let bi = conn.accept_bi().await?;
                spawn_quic(e, conn, bi, c, inner);
            }
            Listening::Coap(s, c) => {
                let mut b = [0; 1];
                let (_, peer) = s.peek_from(&mut b).await?;
                s.connect(peer).await?;
                spawn_coap(s, c, false, inner);
            }
        }
        Ok(link)
    }
}

/// Connects a satellite. `hello` is its first control message.
pub async fn connect(c: Candidate, addr: SocketAddr, hello: Bytes) -> Result<Link> {
    let (link, inner) = pair();
    link.control.send(hello)?;
    match c {
        Candidate::Tcp => {
            let s = TcpStream::connect(addr).await?;
            s.set_nodelay(true)?;
            let name = ServerName::try_from("registry")?;
            let s = tokio_rustls::TlsConnector::from(tls().1.clone()).connect(name, s).await?;
            spawn_tcp(s, inner);
        }
        Candidate::QuicStream | Candidate::QuicDatagram => {
            let mut e = quinn::Endpoint::client((Ipv4Addr::UNSPECIFIED, 0).into())?;
            let crypto = quinn::crypto::rustls::QuicClientConfig::try_from(tls().1.clone())?;
            e.set_default_client_config(quinn::ClientConfig::new(Arc::new(crypto)));
            let conn = e.connect(addr, "registry")?.await?;
            let bi = conn.open_bi().await?;
            spawn_quic(e, conn, bi, c, inner);
        }
        _ => {
            let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
            s.connect(addr).await?;
            spawn_coap(s, c, true, inner);
        }
    }
    Ok(link)
}

/// Prepares certificates, so that this is not counted as connection time.
pub fn prepare() {
    tls();
}

fn quiet(r: Result<()>) {
    // A closed connection is normal at the end of a run.
    if let Err(e) = r {
        if std::env::var_os("VAP_BENCH_DEBUG").is_some() {
            eprintln!("link: {e:#}");
        }
    }
}

// Streams: [kind, length (2 bytes), body]. Chunks need no number, because a stream keeps the order.

fn frame(kind: u8, body: &[u8]) -> Bytes {
    let mut b = BytesMut::with_capacity(3 + body.len());
    b.extend_from_slice(&[kind]);
    b.extend_from_slice(&(body.len() as u16).to_be_bytes());
    b.extend_from_slice(body);
    b.freeze()
}

async fn read_frames(mut r: impl AsyncRead + Unpin, tx: UnboundedSender<In>) -> Result<()> {
    let (mut b, mut seq) = (BytesMut::with_capacity(8192), 0);
    loop {
        while b.len() >= 3 {
            let n = u16::from_be_bytes([b[1], b[2]]) as usize;
            if b.len() < 3 + n {
                break;
            }
            let kind = b[0];
            b.advance(3);
            let body = b.split_to(n).freeze();
            match kind {
                AUDIO => {
                    tx.send(In::Audio(seq, body))?;
                    seq += 1;
                }
                CONTROL => tx.send(In::Control(body))?,
                k => bail!("unknown frame {k}"),
            }
        }
        if r.read_buf(&mut b).await? == 0 {
            return Ok(());
        }
    }
}

fn spawn_tcp(s: impl AsyncRead + AsyncWrite + Send + 'static, mut i: Inner) {
    let (r, mut w) = tokio::io::split(s);
    let tx = i.tx.clone();
    tokio::spawn(async move { quiet(read_frames(Box::pin(r), tx).await) });
    tokio::spawn(async move {
        quiet(
            async {
                loop {
                    let f = tokio::select! {
                        biased;
                        Some(c) = i.control.recv() => frame(CONTROL, &c),
                        Some(a) = i.audio.recv() => frame(AUDIO, &a),
                        else => return Ok(()),
                    };
                    w.write_all(&f).await?;
                    w.flush().await?;
                }
            }
            .await,
        )
    });
}

type Bi = (quinn::SendStream, quinn::RecvStream);

fn spawn_quic(e: quinn::Endpoint, conn: quinn::Connection, (mut cs, cr): Bi, c: Candidate, i: Inner) {
    let Inner { mut audio, mut control, tx } = i;
    let _ = cs.set_priority(1);
    let ctx = tx.clone();
    tokio::spawn(async move { quiet(read_frames(cr, ctx).await) });
    tokio::spawn(async move {
        let _keep = e;
        while let Some(m) = control.recv().await {
            if cs.write_all(&frame(CONTROL, &m)).await.is_err() {
                return;
            }
        }
        std::future::pending::<()>().await
    });
    if c == Candidate::QuicStream {
        let (conn2, atx) = (conn.clone(), tx);
        tokio::spawn(async move {
            quiet(async { read_frames(conn2.accept_uni().await?, atx).await }.await);
        });
        tokio::spawn(async move {
            quiet(
                async {
                    let mut s = conn.open_uni().await?;
                    while let Some(a) = audio.recv().await {
                        s.write_all(&frame(AUDIO, &a)).await?;
                    }
                    std::future::pending().await
                }
                .await,
            )
        });
    } else {
        tokio::spawn(async move {
            quiet(
                async {
                    let mut r = Resend::new();
                    let mut tick = tokio::time::interval(Duration::from_millis(10));
                    loop {
                        tokio::select! {
                            Some(a) = audio.recv() => r.push(&a),
                            d = conn.read_datagram() => {
                                let d = d?;
                                if let Some(&k) = d.first() {
                                    if let Some(m) = r.received(k, d.slice(1..)) {
                                        tx.send(m)?;
                                    }
                                }
                            }
                            _ = tick.tick() => r.tick(),
                        }
                        for (k, body) in r.out.drain(..) {
                            let mut b = BytesMut::with_capacity(1 + body.len());
                            b.extend_from_slice(&[k]);
                            b.extend_from_slice(&body);
                            conn.send_datagram(b.freeze())?;
                        }
                    }
                }
                .await,
            )
        });
    }
}

/// Both halves of selective resend. Fills `out` with messages to send.
struct Resend {
    start: Instant,
    tx: Box<Buffer>,
    rx: Receiver,
    out: Vec<(u8, Vec<u8>)>,
}

impl Resend {
    fn new() -> Self {
        Resend { start: Instant::now(), tx: Box::new(Buffer::new(0)), rx: Receiver::default(), out: vec![] }
    }
    fn with(&mut self, f: impl FnOnce(&mut Buffer, u32, &mut dyn FnMut(u32, &[u8]))) {
        let (now, out) = (self.start.elapsed().as_millis() as u32, &mut self.out);
        f(&mut self.tx, now, &mut |seq, d| out.push((AUDIO, [&seq.to_be_bytes(), d].concat())));
    }
    fn push(&mut self, a: &[u8]) {
        self.with(|tx, now, mut f| {
            tx.push(now, a, &mut f);
        })
    }
    fn received(&mut self, kind: u8, b: Bytes) -> Option<In> {
        let now = self.start.elapsed().as_millis() as u32;
        match kind {
            AUDIO => {
                let seq = u32::from_be_bytes(b.get(..4)?.try_into().ok()?);
                let new = self.rx.chunk(now, seq);
                self.reports(now);
                new.then(|| In::Audio(seq, b.slice(4..)))
            }
            REPORT => {
                let r = Report::decode(&b)?;
                self.with(|tx, now, mut f| tx.report(now, r, &mut f));
                None
            }
            _ => None,
        }
    }
    fn reports(&mut self, now: u32) {
        if let Some(r) = self.rx.report(now) {
            self.out.push((REPORT, r.encode(&mut [0; REPORT_MAX]).to_vec()));
        }
    }
    fn tick(&mut self) {
        self.with(|tx, now, mut f| tx.tick(now, &mut f));
        self.reports(self.start.elapsed().as_millis() as u32);
    }
}

// CoAP. Both ends can send requests: POST a (audio), c (control), r (report).

pub struct Coap {
    osc: Context,
    mid: u16,
    token: u16,
    /// Every 32nd audio chunk asks for a response, as RFC 7967 requires of fast senders.
    sent_audio: u32,
}

/// An outgoing request, ready to send.
pub struct Request {
    pub bytes: Vec<u8>,
    pub mid: u16,
    token: [u8; 2],
    id: RequestId,
}

const NO_RESPONSE: [u8; 1] = [26];

impl Coap {
    pub fn new(client: bool) -> Self {
        // Fixed keys: the devices are already paired.
        let ids = if client { (Some(1), Some(2)) } else { (Some(2), Some(1)) };
        Coap { osc: Context::new(b"benchmark secret", b"salt", ids.0, ids.1), mid: 0, token: 0, sent_audio: 0 }
    }

    pub fn request(&mut self, typ: u8, kind: u8, body: &[u8]) -> Result<Request> {
        self.mid = self.mid.wrapping_add(1);
        self.token = self.token.wrapping_add(1);
        self.sent_audio += (kind == AUDIO) as u32;
        let silent = typ == NON && kind != CONTROL && (kind != AUDIO || !self.sent_audio.is_multiple_of(32));
        let path = match kind {
            AUDIO => b"a",
            CONTROL => b"c",
            _ => b"r",
        };
        let token = self.token.to_be_bytes();
        let mut b = vec![0; body.len() + 64];
        let (n, id) = self
            .osc
            .request(&mut b, (typ, self.mid, &token), |_| Ok(()), |w| {
                w.bytes(&[POST])?;
                w.option(coap::OPT_URI_PATH, path)?;
                if silent {
                    w.option(coap::OPT_NO_RESPONSE, &NO_RESPONSE)?;
                }
                w.payload(body)
            })
            .map_err(|e| anyhow::anyhow!("OSCORE: {e:?}"))?;
        b.truncate(n);
        Ok(Request { bytes: b, mid: self.mid, token, id })
    }

    fn reply(&mut self, m: &Message, id: RequestId) -> Vec<u8> {
        let mut b = vec![0; 64];
        let (typ, mid) = if m.typ == CON {
            (ACK, m.mid)
        } else {
            self.mid = self.mid.wrapping_add(1);
            (NON, self.mid)
        };
        let n = self.osc.response(&mut b, (typ, mid, m.token), id, |w| w.bytes(&[coap::CHANGED])).expect("fits");
        b.truncate(n);
        b
    }

    /// Returns the kind and body of a request, and the reply to send if there is one.
    fn open(&mut self, m: &Message) -> Option<(u8, Bytes, Option<Vec<u8>>)> {
        let mut p = vec![0; m.body.payload.len()];
        let (n, id) = self.osc.open_request(m, &mut p).ok()?;
        let body = Body::parse(p.get(1..n)?).ok()?;
        let kind = match body.option(coap::OPT_URI_PATH)? {
            b"a" => AUDIO,
            b"c" => CONTROL,
            b"r" => REPORT,
            _ => return None,
        };
        let quiet = m.typ == NON && body.option(coap::OPT_NO_RESPONSE).is_some();
        let data = Bytes::copy_from_slice(body.payload);
        let reply = (!quiet).then(|| self.reply(m, id));
        Some((kind, data, reply))
    }
}

struct Waiting {
    req: Request,
    timeout: Duration,
    started: Instant,
    deadline: Instant,
    retries: u8,
}

/// A control message of rule X33. Every copy is a new request, and the response to any of them is enough.
struct Repeated {
    body: Bytes,
    copies: Vec<([u8; 2], RequestId)>,
    started: Instant,
    next: Instant,
}

/// The wait after each copy: four times 40 ms, then doubling, up to 1 s.
fn repeat_wait(copies: usize) -> Duration {
    Duration::from_millis(if copies <= 4 { 40 } else { (40u64 << (copies - 4).min(5)).min(1000) })
}
const REPEAT_LIMIT: Duration = Duration::from_secs(10);

fn spawn_coap(s: UdpSocket, c: Candidate, client: bool, i: Inner) {
    tokio::spawn(async move { quiet(run_coap(s, c, client, i).await) });
}

async fn run_coap(sock: UdpSocket, c: Candidate, client: bool, i: Inner) -> Result<()> {
    let Inner { mut audio, mut control, tx } = i;
    let ack_timeout = if c == Candidate::CoapResendFast { 0.2 } else { 2.0 };
    let mut rng = crate::profile::Rng::new(client as u64);
    let mut timing = Timing::new(rng.next() as u32);
    let mut coap = Coap::new(client);
    let mut resend = Resend::new();
    // Confirmable messages, one at a time (NSTART is 1). Control goes first.
    let (mut urgent, mut normal) = (VecDeque::<Bytes>::new(), VecDeque::<(u32, Bytes)>::new());
    let mut waiting: Option<Waiting> = None;
    let mut repeated = Vec::<Repeated>::new();
    let mut answered = VecDeque::<(u16, Vec<u8>)>::new();
    let mut next_seq = 0;
    let mut tick = tokio::time::interval(Duration::from_millis(10));
    let mut buf = vec![0; 2048];
    // `try_send` would fail on a new socket. To the other side, a failed send looks like a lost packet.
    loop {
        let deadline = waiting.as_ref().map(|w| w.deadline.into());
        tokio::select! {
            Some(m) = control.recv() => if c == Candidate::CoapRepeat {
                repeated.push(Repeated { body: m, copies: vec![], started: Instant::now(), next: Instant::now() });
            } else {
                urgent.push_back(m)
            },
            Some(a) = audio.recv() => {
                if c == Candidate::CoapCon {
                    normal.push_back((next_seq, a));
                    next_seq += 1;
                } else {
                    resend.push(&a);
                }
            }
            n = sock.recv(&mut buf) => {
                let Ok(n) = n else { continue };
                let Ok(m) = Message::parse(&buf[..n]) else { continue };
                if m.code != POST {
                    let mut p = [0; 64];
                    let ok = |w: &Waiting| m.typ == ACK && m.mid == w.req.mid && coap.osc.open_response(&m, w.req.id, &mut p).is_ok();
                    if waiting.as_ref().is_some_and(ok) {
                        if let Some(w) = waiting.as_ref().filter(|w| w.retries == 0) {
                            timing.measured(w.started.elapsed().as_millis() as u32);
                        }
                        waiting = None;
                    }
                    repeated.retain(|r| !r.copies.iter().any(|(t, id)| m.token == t && coap.osc.open_response(&m, *id, &mut p).is_ok()));
                } else if let Some((_, a)) = answered.iter().find(|(mid, _)| m.typ == CON && *mid == m.mid) {
                    // Our acknowledgement was lost. Send the same one again.
                    let _ = sock.send(a).await;
                } else if let Some((kind, data, reply)) = coap.open(&m) {
                    if let Some(r) = reply {
                        let _ = sock.send(&r).await;
                        if m.typ == CON {
                            answered.push_back((m.mid, r));
                            if answered.len() > 64 {
                                answered.pop_front();
                            }
                        }
                    }
                    let got = match kind {
                        CONTROL => Some(In::Control(data)),
                        AUDIO if m.typ == CON && data.len() >= 4 => {
                            Some(In::Audio(u32::from_be_bytes(data[..4].try_into()?), data.slice(4..)))
                        }
                        k => resend.received(k, data),
                    };
                    if let Some(g) = got {
                        tx.send(g)?;
                    }
                }
            }
            _ = tick.tick() => resend.tick(),
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                let w = waiting.as_mut().unwrap();
                w.retries += 1;
                let timed = c == Candidate::CoapTimed;
                // Otherwise MAX_RETRANSMIT.
                if if timed { w.started.elapsed().as_millis() as u32 >= timing::LIMIT_MS } else { w.retries > 4 } {
                    waiting = None; // give up on this message
                } else {
                    let _ = sock.send(&w.req.bytes).await;
                    w.timeout = if timed { Duration::from_millis(timing.again() as u64) } else { w.timeout * 2 };
                    w.deadline = Instant::now() + w.timeout;
                }
            }
        }
        for (k, body) in resend.out.drain(..) {
            let _ = sock.send(&coap.request(NON, k, &body)?.bytes).await;
        }
        repeated.retain(|r| r.started.elapsed() < REPEAT_LIMIT);
        for r in repeated.iter_mut().filter(|r| r.next <= Instant::now()) {
            let q = coap.request(NON, CONTROL, &r.body)?;
            r.copies.push((q.token, q.id));
            r.next = Instant::now() + repeat_wait(r.copies.len());
            let _ = sock.send(&q.bytes).await;
        }
        if waiting.is_none() {
            let next = match urgent.pop_front() {
                Some(m) => Some((CONTROL, m.to_vec())),
                None => normal.pop_front().map(|(s, a)| (AUDIO, [&s.to_be_bytes(), &a[..]].concat())),
            };
            if let Some((k, body)) = next {
                let req = coap.request(CON, k, &body)?;
                let _ = sock.send(&req.bytes).await;
                let timeout = if c == Candidate::CoapTimed {
                    Duration::from_millis(timing.first() as u64)
                } else {
                    Duration::from_secs_f64(ack_timeout * rng.range(1.0, 1.5))
                };
                waiting = Some(Waiting { req, timeout, started: Instant::now(), deadline: Instant::now() + timeout, retries: 0 });
            }
        }
    }
}

/// Bytes that each layer adds to one audio chunk, for `vap-bench sizes`.
pub fn coap_audio_size(audio: usize) -> usize {
    let mut c = Coap::new(true);
    // A sequence number of two bytes, which lasts 43 minutes at 40 ms.
    for _ in 0..300 {
        let _ = c.request(NON, AUDIO, &[]);
    }
    c.request(NON, AUDIO, &vec![0; audio + 4]).expect("size").bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_wait_as_in_rule_x33() {
        let waits: Vec<_> = (1..=11).map(|n| repeat_wait(n).as_millis()).collect();
        assert_eq!(waits, [40, 40, 40, 40, 80, 160, 320, 640, 1000, 1000, 1000]);
    }

    /// A response to any copy is enough, and a response to something else is not.
    #[test]
    fn a_control_message_asks_for_a_response() {
        let (mut a, mut b) = (Coap::new(true), Coap::new(false));
        let (first, second) = (a.request(NON, CONTROL, b"stop").unwrap(), a.request(NON, CONTROL, b"stop").unwrap());
        let (kind, body, reply) = b.open(&Message::parse(&second.bytes).unwrap()).unwrap();
        assert_eq!((kind, &body[..]), (CONTROL, &b"stop"[..]));
        let reply = reply.expect("a response");
        let m = Message::parse(&reply).unwrap();
        assert!(m.token == second.token && a.osc.open_response(&m, second.id, &mut [0; 64]).is_ok());
        assert!(m.token != first.token && a.osc.open_response(&m, first.id, &mut [0; 64]).is_err());
    }
}
