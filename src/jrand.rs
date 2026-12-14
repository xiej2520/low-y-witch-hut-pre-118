//! java.util.Random, bit for bit.

const MULT: i64 = 0x5DEECE66D;
const MASK: i64 = (1 << 48) - 1;

#[derive(Clone)]
pub struct JRand {
    seed: i64,
}

impl JRand {
    pub fn new(seed: i64) -> Self {
        JRand {
            seed: (seed ^ MULT) & MASK,
        }
    }

    /// The raw 48-bit state, and a generator resuming from one.
    pub fn state(&self) -> u64 {
        self.seed as u64
    }

    pub fn from_state(state: u64) -> Self {
        JRand { seed: state as i64 }
    }

    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULT) & MASK;
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULT).wrapping_add(0xB) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        debug_assert!(bound > 0);
        #[allow(clippy::manual_isolate_lowest_one)] // mirrors java.util.Random
        if bound & -bound == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    pub fn next_long(&mut self) -> i64 {
        ((self.next(32) as i64) << 32).wrapping_add(self.next(32) as i64)
    }

    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    /// `RandomSource.consumeCount`: n calls of `nextInt()`.
    pub fn consume_count(&mut self, n: usize) {
        for _ in 0..n {
            self.next(32);
        }
    }

    pub fn next_double(&mut self) -> f64 {
        let hi = (self.next(26) as i64) << 27;
        (hi + self.next(27) as i64) as f64 * (1.0 / (1i64 << 53) as f64)
    }
}
