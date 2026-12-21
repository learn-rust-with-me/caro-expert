// CPython's integer-seeded MT19937 and getrandbits rejection sampling.
// Archived bootstrap intervals depend on this exact sequence of picks.
pub struct PythonRandom {
    words: [u32; 624],
    next: usize,
}

impl PythonRandom {
    pub fn new(seed: u32) -> Self {
        let mut words = [0u32; 624];
        words[0] = 19_650_218;
        for i in 1..624 {
            words[i] = 1_812_433_253u32
                .wrapping_mul(words[i - 1] ^ (words[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        let mut i = 1;
        for _ in 0..624 {
            words[i] = (words[i] ^ 1_664_525u32.wrapping_mul(words[i - 1] ^ (words[i - 1] >> 30)))
                .wrapping_add(seed);
            i += 1;
            if i == 624 {
                words[0] = words[623];
                i = 1;
            }
        }
        for _ in 0..623 {
            words[i] = (words[i]
                ^ 1_566_083_941u32.wrapping_mul(words[i - 1] ^ (words[i - 1] >> 30)))
            .wrapping_sub(i as u32);
            i += 1;
            if i == 624 {
                words[0] = words[623];
                i = 1;
            }
        }
        words[0] = 0x8000_0000;
        Self { words, next: 624 }
    }

    fn next_word(&mut self) -> u32 {
        if self.next == 624 {
            for i in 0..624 {
                let mixed =
                    (self.words[i] & 0x8000_0000) | (self.words[(i + 1) % 624] & 0x7fff_ffff);
                self.words[i] = self.words[(i + 397) % 624]
                    ^ (mixed >> 1)
                    ^ if mixed & 1 == 0 { 0 } else { 0x9908_b0df };
            }
            self.next = 0;
        }
        let mut word = self.words[self.next];
        self.next += 1;
        word ^= word >> 11;
        word ^= (word << 7) & 0x9d2c_5680;
        word ^= (word << 15) & 0xefc6_0000;
        word ^ (word >> 18)
    }

    pub fn random(&mut self) -> f64 {
        let hi = u64::from(self.next_word() >> 5);
        let lo = u64::from(self.next_word() >> 6);
        ((hi << 26) | lo) as f64 / (1u64 << 53) as f64
    }

    pub fn choice<T: Copy>(&mut self, values: &[T]) -> T {
        let n = u32::try_from(values.len()).expect("population fits in u32");
        assert!(n > 0, "population is empty");
        loop {
            let index = self.next_word() >> n.leading_zeros();
            if index < n {
                return values[index as usize];
            }
        }
    }
}
