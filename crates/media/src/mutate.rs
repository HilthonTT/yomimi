//! Damaged copies of valid inputs, for checking that parsers fail cleanly instead of panicking.
//! Deterministic, so a failure always reproduces.

/// A small xorshift generator: no dependency, same sequence every run.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const INTERESTING: &[u8] = &[
    0x00, 0x01, 0x7F, 0x80, 0xFE, 0xFF, b'<', b'>', b'"', b'/', b'#', b'%', b'&',
];

/// Every truncation (or a spread of them for long inputs), then `random` copies with a few
/// bytes overwritten, inserted or removed.
pub fn variants(valid: &[u8], random: usize) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let step = (valid.len() / 512).max(1);
    for len in (0..valid.len()).step_by(step) {
        out.push(valid[..len].to_vec());
    }
    let mut rng = Rng::new(0x5eed ^ valid.len() as u64);
    for _ in 0..random {
        let mut v = valid.to_vec();
        for _ in 0..1 + rng.below(4) {
            if v.is_empty() {
                break;
            }
            let i = rng.below(v.len());
            match rng.below(4) {
                0 => v[i] = INTERESTING[rng.below(INTERESTING.len())],
                1 => v[i] ^= 1 << rng.below(8),
                2 => v.insert(i, INTERESTING[rng.below(INTERESTING.len())]),
                _ => {
                    v.remove(i);
                }
            }
        }
        out.push(v);
    }
    out
}

/// The same for text, keeping the result valid UTF-8.
pub fn text_variants(valid: &str, random: usize) -> Vec<String> {
    variants(valid.as_bytes(), random)
        .into_iter()
        .map(|v| String::from_utf8_lossy(&v).into_owned())
        .collect()
}
