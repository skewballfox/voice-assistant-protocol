//! Selective resend: numbered chunks one way, reports the other way.
//!
//! The receiver can also limit the sender, for example to the audio that it has room for.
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

/// A report without a limit is 4 bytes shorter.
pub const REPORT_MAX: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// The next chunk number expected: one more than the highest received.
    pub next: u32,
    /// Bit `i` is set if chunk `next - 1 - i` is missing.
    pub missing: u64,
    /// The highest chunk that the sender may send. `None` means any.
    pub limit: Option<u32>,
}

impl Report {
    pub fn encode<'a>(&self, b: &'a mut [u8; REPORT_MAX]) -> &'a [u8] {
        b[..4].copy_from_slice(&self.next.to_be_bytes());
        b[4..12].copy_from_slice(&self.missing.to_be_bytes());
        match self.limit {
            Some(l) => {
                b[12..].copy_from_slice(&l.to_be_bytes());
                b
            }
            None => &b[..12],
        }
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        Some(Report {
            next: u32::from_be_bytes(b.get(..4)?.try_into().ok()?),
            missing: u64::from_be_bytes(b.get(4..12)?.try_into().ok()?),
            limit: match b.get(12..) {
                Some([]) => None,
                l => Some(u32::from_be_bytes(l?.try_into().ok()?)),
            },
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
    limit: Option<u32>,
}

impl Receiver {
    /// Lets the sender send chunks up to and including `seq`. Raise it as audio is played.
    /// To pause the sender, stop raising it. It never goes down.
    pub fn allow(&mut self, seq: u32) {
        if self.limit.is_none_or(|l| seq > l) {
            // The sender had reached the limit, so it may be waiting for this.
            self.urgent |= self.limit.is_some_and(|l| self.next > l);
            self.limit = Some(seq);
        }
    }

    /// Returns false if the chunk was already received or given up, or is above the limit.
    pub fn chunk(&mut self, now: u32, seq: u32) -> bool {
        self.last_chunk = Some(now);
        if self.limit.is_some_and(|l| seq > l) {
            self.urgent = true;
            return false;
        }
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
        Some(Report { next: self.next, missing: self.missing, limit: self.limit })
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
    /// Every chunk below this one was received or given up.
    settled: u32,
    limit: Option<u32>,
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
            settled: 0,
            limit: None,
            resent: 0,
        }
    }

    /// Allows chunks up to and including `seq`, as a report does.
    /// Use it before the first chunk, if the other side said how much it can hold.
    pub fn allow(&mut self, seq: u32) {
        self.limit = Some(self.limit.map_or(seq, |l| l.max(seq)));
    }

    fn allowed(&self, seq: u32) -> bool {
        self.limit.is_none_or(|l| seq <= l)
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

    /// Stores a chunk, and sends it unless the other side has gone silent or its limit is reached.
    /// If there is a limit, returns `None` instead of discarding a chunk that is still needed.
    /// Try again after the next report. Without a limit, live audio replaces the oldest chunk.
    /// Panics if the chunk is longer than `S`.
    pub fn push(&mut self, now: u32, data: &[u8], f: &mut impl FnMut(u32, &[u8])) -> Option<u32> {
        // The chunk at the limit is needed too, because `tick` sends it again to ask for a report.
        let oldest = self.next.checked_sub(N as u32);
        if self.limit.zip(oldest).is_some_and(|(l, o)| o >= self.settled.min(l)) {
            return None;
        }
        if self.reported == self.next {
            // Nothing was waiting for a report, so silence so far means nothing.
            self.heard = now;
        }
        let seq = self.next;
        self.next += 1;
        let slot = &mut self.slots[seq as usize % N];
        slot.data[..data.len()].copy_from_slice(data);
        (slot.seq, slot.sent, slot.len) = (Some(seq), None, data.len() as u16);
        if !self.silent(now) && self.allowed(seq) {
            self.send(now, seq, f);
        }
        Some(seq)
    }

    pub fn report(&mut self, now: u32, r: Report, f: &mut impl FnMut(u32, &[u8])) {
        if r.next > self.next {
            return;
        }
        self.heard = now;
        self.reported = self.reported.max(r.next);
        self.settled = self.settled.max(r.next.saturating_sub(u64::BITS - r.missing.leading_zeros()));
        if let Some(l) = r.limit {
            self.allow(l);
        }
        let mut left = BURST;
        for seq in r.next.saturating_sub(WINDOW).max(self.next.saturating_sub(N as u32))..self.next {
            let wanted = if seq < r.next { r.missing >> (r.next - 1 - seq) & 1 == 1 } else { true };
            let due = match self.slots[seq as usize % N].sent {
                // Sent, and newer than the report: it is probably still on its way.
                Some(_) if seq >= r.next => false,
                Some(t) => now - t >= RESEND_MS,
                None => true,
            };
            if wanted && due && self.allowed(seq) {
                self.send(now, seq, f);
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
    }

    /// Call often. Sends the newest allowed chunk again if the other side may have missed it,
    /// or if more chunks are waiting for a higher limit. The answer is a report.
    /// The longer the silence, the longer it waits between attempts.
    pub fn tick(&mut self, now: u32, f: &mut impl FnMut(u32, &[u8])) {
        if self.reported < self.next && now - self.last_sent >= ((now - self.heard) / 4).clamp(PROBE_MS, PROBE_MAX_MS) {
            self.send(now, self.limit.map_or(self.next - 1, |l| l.min(self.next - 1)), f);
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
                tx.report(now, Report::decode(r.encode(&mut [0; REPORT_MAX])).unwrap(), &mut f);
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

    /// A reply that is ready at once, to a device that holds 16 chunks and plays one every 32 ms.
    /// Returns the number of times that the device had nothing to play, and the time it took.
    fn play(chunks: u32, paused: core::ops::Range<u32>, mut lost: impl FnMut(u32, bool) -> bool) -> (u32, u32) {
        const HOLDS: u32 = 16;
        let mut tx = Sender::<64, 4>::new(0);
        let mut rx = Receiver::default();
        tx.allow(HOLDS - 1);
        rx.allow(HOLDS - 1);
        let mut got = vec![false; chunks as usize];
        let (mut up, mut down): (Vec<(u32, u32)>, Vec<(u32, Report)>) = Default::default();
        let (mut pushed, mut played, mut gaps) = (0, 0, 0);
        for now in 0..chunks * 32 * 4 + 20000 {
            let mut out = vec![];
            let mut f = |s: u32, _: &[u8]| out.push(s);
            while pushed < chunks && tx.push(now, &[0; 4], &mut f).is_some() {
                pushed += 1;
            }
            for (_, r) in down.extract_if(.., |x| x.0 <= now) {
                tx.report(now, Report::decode(r.encode(&mut [0; REPORT_MAX])).unwrap(), &mut f);
            }
            tx.tick(now, &mut f);
            up.extend(out.into_iter().filter(|_| !lost(now, true)).map(|s| (now + 5, s)));
            for (_, s) in up.extract_if(.., |x| x.0 <= now) {
                assert!(s < played + HOLDS, "chunk {s} does not fit: {played} played");
                if rx.chunk(now, s) {
                    got[s as usize] = true;
                }
            }
            if now >= 100 && now % 32 == 0 && !paused.contains(&now) {
                if got[played as usize] {
                    played += 1;
                    rx.allow(played + HOLDS - 1);
                    if played == chunks {
                        return (gaps, now);
                    }
                } else {
                    gaps += 1;
                }
            }
            down.extend(rx.report(now).filter(|_| !lost(now, false)).map(|r| (now + 5, r)));
        }
        panic!("stopped after {played} of {chunks} chunks");
    }

    #[test]
    fn a_limit_keeps_to_playback_speed_without_gaps() {
        let (gaps, took) = play(600, 0..0, |_, _| false);
        assert_eq!(gaps, 0);
        assert!((600 * 32..600 * 32 + 200).contains(&took), "{took}");
    }

    #[test]
    fn a_paused_reply_continues() {
        // Longer than every timeout here.
        assert_eq!(play(600, 3000..13000, |_, _| false).0, 0);
    }

    #[test]
    fn a_paused_reply_continues_after_lost_reports() {
        // Every report is lost for a while after playback continues.
        for lost_for in [100, 1000, 5000] {
            play(600, 3000..6000, |t, up| !up && (5900..6000 + lost_for).contains(&t));
        }
    }

    #[test]
    fn a_limit_works_with_random_loss() {
        let mut x = 1u32;
        play(3000, 3000..6000, |_, _| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            x >> 16 < 65536 / 10
        });
    }

    #[test]
    fn a_higher_limit_is_reported_at_once() {
        let mut rx = Receiver::default();
        rx.allow(1);
        assert!(rx.chunk(0, 0) && rx.chunk(0, 1));
        assert_eq!(rx.report(0).unwrap().limit, Some(1));
        assert_eq!(rx.report(30), None);
        rx.allow(2);
        assert_eq!(rx.report(30).unwrap().limit, Some(2));
    }

    #[test]
    fn an_old_report_does_not_lower_the_limit() {
        let mut tx = Sender::<64, 4>::new(0);
        let mut sent = vec![];
        tx.report(0, Report { next: 0, missing: 0, limit: Some(3) }, &mut |_, _| ());
        tx.report(1, Report { next: 0, missing: 0, limit: Some(1) }, &mut |_, _| ());
        for _ in 0..6 {
            tx.push(2, &[0; 4], &mut |s, _| sent.push(s));
        }
        assert_eq!(sent, [0, 1, 2, 3]);
    }

    #[test]
    fn reports_have_two_lengths() {
        for (limit, len) in [(None, 12), (Some(7), 16)] {
            let r = Report { next: 9, missing: 5, limit };
            let mut b = [0; REPORT_MAX];
            let b = r.encode(&mut b);
            assert_eq!((b.len(), Report::decode(b)), (len, Some(r)));
        }
        assert_eq!(Report::decode(&[0; 14]), None);
    }
}
