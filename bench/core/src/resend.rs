//! Selective resend: numbered chunks one way, reports the other way.
//!
//! Times are milliseconds on any clock that does not go backwards.

/// A report covers this many chunks. Older ones are given up.
pub const WINDOW: u32 = 64;
/// How often to report when nothing is missing.
const REPORT_MS: u32 = 160;
/// How often to report while something is missing.
const REPORT_MISSING_MS: u32 = 40;
/// Do not send the same chunk again sooner than this.
const RESEND_MS: u32 = 40;
/// Without a report for this long, stop sending everything except probes.
const SILENT_MS: u32 = 500;
const PROBE_MS: u32 = 160;
const PROBE_MAX_MS: u32 = 1000;
/// Most chunks to send in answer to one report.
const BURST: usize = 16;

pub const REPORT_LEN: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// The next chunk number expected: one more than the highest received.
    pub next: u32,
    /// Bit `i` is set if chunk `next - 1 - i` is missing.
    pub missing: u64,
}

impl Report {
    pub fn encode(&self) -> [u8; REPORT_LEN] {
        let mut b = [0; REPORT_LEN];
        b[..4].copy_from_slice(&self.next.to_be_bytes());
        b[4..].copy_from_slice(&self.missing.to_be_bytes());
        b
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        Some(Report {
            next: u32::from_be_bytes(b.get(..4)?.try_into().ok()?),
            missing: u64::from_be_bytes(b.get(4..REPORT_LEN)?.try_into().ok()?),
        })
    }
}

#[derive(Default)]
pub struct Receiver {
    next: u32,
    missing: u64,
    last_chunk: Option<u32>,
    last_report: Option<u32>,
    urgent: bool,
}

impl Receiver {
    /// Returns false if the chunk was already received or given up.
    pub fn chunk(&mut self, now: u32, seq: u32) -> bool {
        self.last_chunk = Some(now);
        if seq >= self.next {
            let k = seq - self.next + 1;
            // Everything between the old and the new highest chunk is missing.
            let skipped = if k >= 64 { !1 } else { ((1u64 << k) - 1) & !1 };
            self.missing = if k >= 64 { 0 } else { self.missing << k } | skipped;
            if self.next == 0 && k < 64 {
                self.missing &= (1u64 << k) - 1;
            }
            self.next = seq + 1;
            self.urgent |= skipped != 0;
            return true;
        }
        let bit = self.next - 1 - seq;
        let new = bit < WINDOW && self.missing >> bit & 1 == 1;
        if new {
            self.missing &= !(1 << bit);
        } else {
            // The other side repeats itself, so it may have missed our report.
            self.urgent = true;
        }
        new
    }

    /// Call often. Returns a report when one should be sent.
    pub fn report(&mut self, now: u32) -> Option<Report> {
        let last_chunk = self.last_chunk?;
        let since = self.last_report.map_or(u32::MAX, |t| now - t);
        let wait = if self.missing != 0 { REPORT_MISSING_MS } else { REPORT_MS };
        let fresh = self.last_report.is_none_or(|t| last_chunk >= t) || self.missing != 0;
        let due = (since >= wait && fresh) || (self.urgent && since >= REPORT_MISSING_MS / 2);
        if !due || now - last_chunk > 2000 {
            return None;
        }
        self.last_report = Some(now);
        self.urgent = false;
        Some(Report { next: self.next, missing: self.missing })
    }
}

#[derive(Clone, Copy)]
struct Slot<const S: usize> {
    seq: Option<u32>,
    sent: Option<u32>,
    len: u16,
    data: [u8; S],
}

/// Keeps the last `N` chunks of up to `S` bytes. This is the satellite's microphone buffer.
pub struct Sender<const N: usize, const S: usize> {
    slots: [Slot<S>; N],
    next: u32,
    heard: u32,
    last_sent: u32,
    reported: u32,
    pub resent: u32,
}

impl<const N: usize, const S: usize> Sender<N, S> {
    pub fn new(now: u32) -> Self {
        Sender {
            slots: [Slot { seq: None, sent: None, len: 0, data: [0; S] }; N],
            next: 0,
            heard: now,
            last_sent: now,
            reported: 0,
            resent: 0,
        }
    }

    fn silent(&self, now: u32) -> bool {
        now - self.heard > SILENT_MS
    }

    fn send(&mut self, now: u32, seq: u32, f: &mut impl FnMut(u32, &[u8])) {
        let slot = &mut self.slots[seq as usize % N];
        if slot.seq == Some(seq) {
            self.resent += slot.sent.is_some() as u32;
            slot.sent = Some(now);
            self.last_sent = now;
            f(seq, &slot.data[..slot.len as usize]);
        }
    }

    /// Stores a chunk, and sends it unless the other side has gone silent.
    /// Panics if the chunk is longer than `S`.
    pub fn push(&mut self, now: u32, data: &[u8], f: &mut impl FnMut(u32, &[u8])) -> u32 {
        if self.reported == self.next {
            // Nothing was waiting for a report, so silence so far means nothing.
            self.heard = now;
        }
        let seq = self.next;
        self.next += 1;
        let slot = &mut self.slots[seq as usize % N];
        slot.data[..data.len()].copy_from_slice(data);
        (slot.seq, slot.sent, slot.len) = (Some(seq), None, data.len() as u16);
        if !self.silent(now) {
            self.send(now, seq, f);
        }
        seq
    }

    pub fn report(&mut self, now: u32, r: Report, f: &mut impl FnMut(u32, &[u8])) {
        if r.next > self.next {
            return;
        }
        self.heard = now;
        self.reported = self.reported.max(r.next);
        let mut left = BURST;
        for seq in r.next.saturating_sub(WINDOW).max(self.next.saturating_sub(N as u32))..self.next {
            let wanted = if seq < r.next { r.missing >> (r.next - 1 - seq) & 1 == 1 } else { true };
            let due = match self.slots[seq as usize % N].sent {
                // Sent, and newer than the report: it is probably still on its way.
                Some(_) if seq >= r.next => false,
                Some(t) => now - t >= RESEND_MS,
                None => true,
            };
            if wanted && due {
                self.send(now, seq, f);
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
    }

    /// Call often. Sends the newest chunk again if the other side may have missed it.
    /// The longer the silence, the longer it waits between attempts.
    pub fn tick(&mut self, now: u32, f: &mut impl FnMut(u32, &[u8])) {
        if self.reported < self.next && now - self.last_sent >= ((now - self.heard) / 4).clamp(PROBE_MS, PROBE_MAX_MS) {
            self.send(now, self.next - 1, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs both sides over a link that drops what `lost` says. Returns the chunks received.
    fn run(chunks: u32, delay: u32, mut lost: impl FnMut(u32, bool) -> bool) -> (Vec<bool>, u32, usize) {
        let mut tx = Sender::<64, 4>::new(0);
        let mut rx = Receiver::default();
        let mut got = vec![false; chunks as usize];
        let (mut up, mut down): (Vec<(u32, u32)>, Vec<(u32, Report)>) = Default::default();
        let mut sent = 0;
        for now in 0..chunks * 32 + 5000 {
            let mut out = vec![];
            let mut f = |s: u32, d: &[u8]| {
                assert_eq!(d, s.to_be_bytes());
                out.push(s)
            };
            if now % 32 == 0 && now / 32 < chunks {
                tx.push(now, &(now / 32).to_be_bytes(), &mut f);
            }
            for (_, r) in down.extract_if(.., |x| x.0 <= now) {
                tx.report(now, Report::decode(&r.encode()).unwrap(), &mut f);
            }
            tx.tick(now, &mut f);
            sent += out.len();
            up.extend(out.into_iter().filter(|_| !lost(now, true)).map(|s| (now + delay, s)));
            for (_, s) in up.extract_if(.., |x| x.0 <= now) {
                if rx.chunk(now, s) {
                    assert!(!got[s as usize], "chunk {s} delivered twice");
                    got[s as usize] = true;
                }
            }
            down.extend(rx.report(now).filter(|_| !lost(now, false)).map(|r| (now + delay, r)));
        }
        (got, tx.resent, sent)
    }

    #[test]
    fn no_loss_no_resend() {
        let (got, resent, sent) = run(300, 5, |_, _| false);
        assert!(got.iter().all(|g| *g));
        assert_eq!((resent, sent), (0, 300));
    }

    #[test]
    fn recovers_from_random_loss() {
        let mut x = 1u32;
        let (got, resent, _) = run(3000, 5, |_, _| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            x >> 16 < 65536 / 10
        });
        assert!(got.iter().all(|g| *g));
        assert!((200..800).contains(&resent), "{resent}");
    }

    #[test]
    fn recovers_from_a_one_second_outage() {
        for start in [3000, 3010, 3100] {
            let (got, ..) = run(300, 5, |t, _| (start..start + 1000).contains(&t));
            assert!(got.iter().all(|g| *g), "{start}");
        }
    }

    #[test]
    fn recovers_the_first_and_last_chunks() {
        let (got, ..) = run(100, 5, |t, _| t < 100 || (99 * 32..99 * 32 + 50).contains(&t));
        assert!(got.iter().all(|g| *g));
    }

    #[test]
    fn stops_when_nobody_answers() {
        // 60 s of audio with no answer: about 16 chunks before it notices, then probes.
        let (_, _, sent) = run(1875, 5, |_, up| !up);
        assert!(sent < 100, "{sent}");
    }

    #[test]
    fn continues_after_a_very_long_outage() {
        let (got, ..) = run(1200, 5, |t, _| (3000..23000).contains(&t));
        assert!(got[900..].iter().all(|g| *g));
    }

    #[test]
    fn a_long_outage_loses_only_what_left_the_buffer() {
        let (got, ..) = run(400, 5, |t, _| (3000..7000).contains(&t));
        let lost = got.iter().filter(|g| !**g).count();
        assert!((50..80).contains(&lost), "{lost}");
        assert!(got[230..].iter().all(|g| *g));
    }
}
