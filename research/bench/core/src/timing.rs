//! When to send an unanswered reliable message again. Whole numbers only, no division, and 20 bytes for each connection.
//!
//! `harness/examples/timing.rs` compares this with other rules, and `sweep/timing.md` has the results.

/// The wait before anything was measured, and the longest wait after that, unless the round trip itself is longer.
const FIRST_MS: u32 = 1000;
const LONGEST_MS: u32 = 1000;
/// The shortest wait.
const SHORTEST_MS: u32 = 200;
/// The other side may confirm a message this late.
const ANSWER_MS: u32 = 100;
/// Longer round trips count as this, so that nothing overflows.
const MAX_MS: u32 = 60_000;
/// Send no more copies after this time.
pub const LIMIT_MS: u32 = 10_000;

/// Keep one for each connection.
#[derive(Clone, Debug)]
pub struct Timing {
    /// 8 times the mean round trip, and 4 times its variation, as in RFC 6298. 0 means that nothing was measured.
    mean8: u32,
    var4: u32,
    /// The wait now, without the random part.
    wait: u32,
    /// Nothing was measured since the last extra copy. Then the next message starts with the wait of this one.
    unclear: bool,
    random: u32,
}

impl Timing {
    /// The seed must differ between devices, or a crowd stays in step. It need not be secret.
    pub fn new(seed: u32) -> Self {
        Timing { mean8: 0, var4: 0, wait: 0, unclear: false, random: seed | 1 }
    }

    /// Call this for every round trip that was measured, also those of live messages that ask for a response.
    /// Leave out messages that were sent more than once, because nobody knows which copy was answered.
    pub fn measured(&mut self, ms: u32) {
        let ms = ms.clamp(1, MAX_MS);
        if self.mean8 == 0 {
            (self.mean8, self.var4) = (ms << 3, ms << 1);
        } else {
            self.var4 = self.var4 - (self.var4 >> 2) + ms.abs_diff(self.mean8 >> 3);
            self.mean8 = self.mean8 - (self.mean8 >> 3) + ms;
        }
        // Not the wait: this can come while a message is still open.
        self.unclear = false;
    }

    fn estimate(&self) -> u32 {
        if self.mean8 == 0 { FIRST_MS } else { ((self.mean8 >> 3) + self.var4 + ANSWER_MS).max(SHORTEST_MS) }
    }

    /// How long to wait after the first copy.
    pub fn first(&mut self) -> u32 {
        let kept = if self.unclear { self.wait } else { 0 };
        self.wait = self.estimate().max(kept);
        self.spread()
    }

    /// How long to wait after each other copy.
    pub fn again(&mut self) -> u32 {
        self.unclear = true;
        self.wait = (self.wait << 1).min(self.estimate().max(LONGEST_MS));
        self.spread()
    }

    /// Up to a quarter longer.
    fn spread(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        // `wait` is at most 5 minutes, so its quarter times 12 bits fits.
        self.wait + (((self.wait >> 2) * (self.random >> 20)) >> 12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(t: u32, ms: u32) {
        assert!((ms..=ms + ms / 4).contains(&t), "{t} is not {ms} and up to a quarter more");
    }

    #[test]
    fn waits_double_up_to_a_second() {
        let mut t = Timing::new(1);
        near(t.first(), 1000);
        (0..50).for_each(|_| t.measured(5));
        near(t.first(), 200);
        for ms in [400, 800, 1000, 1000] {
            near(t.again(), ms);
        }
        // The answer was unclear, so the next message starts there. The next clear one ends that.
        near(t.first(), 1000);
        t.measured(5);
        near(t.first(), 200);
    }

    /// Live messages go on beside a message that is sent again, and their round trips are measured.
    #[test]
    fn measuring_during_a_message_keeps_the_waits() {
        let mut t = Timing::new(1);
        (0..50).for_each(|_| t.measured(5));
        near(t.first(), 200);
        for ms in [400, 800, 1000] {
            t.measured(5);
            near(t.again(), ms);
        }
    }

    #[test]
    fn a_slow_link_waits_for_its_round_trip() {
        let mut t = Timing::new(1);
        (0..50).for_each(|_| t.measured(3000));
        assert!(t.first() >= 3100 && t.again() >= 3100 && t.again() < 4200);
        (0..50).for_each(|i| t.measured(if i % 2 == 0 { u32::MAX } else { 0 }));
        for _ in 0..5 {
            assert!(t.first() < 400_000 && t.again() < 400_000);
        }
    }
}
