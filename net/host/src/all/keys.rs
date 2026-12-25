//! Numbers that nobody can guess who doesn't know the server's secret.

use super::gate::HOMES;

/// SipHash-2-4 with a secret key.
#[derive(Clone, Copy)]
pub(super) struct Keys {
    secret: [u64; 2],
    /// How many connections have got a number.
    given: u64,
}

/// Which use a number is for, so that one never shows what another is.
const PROOF: u64 = 1;
const CONNECTION: u64 = 2;
const RACE: u64 = 3;
const HOME: u64 = 4;

impl Keys {
    pub(super) fn new(secret: [u64; 2]) -> Keys {
        Keys { secret, given: 0 }
    }

    /// For the address and a stretch of time.
    pub(super) fn proof(&self, address: &[u64; 3], window: u64) -> u64 {
        siphash(self.secret, &[PROOF, address[0], address[1], address[2], window])
    }

    /// Which of the shared limits a household has. Nobody can tell who shares theirs.
    pub(super) fn home(&self, home: &[u8; 16]) -> usize {
        let home = u128::from_be_bytes(*home);
        siphash(self.secret, &[HOME, (home >> 64) as u64, home as u64]) as usize % HOMES
    }

    /// Never 0, which stands for none.
    pub(super) fn connection(&mut self) -> u64 {
        self.given += 1;
        siphash(self.secret, &[CONNECTION, self.given]).max(1)
    }

    /// For the lights of a race that begins at this tick.
    pub(super) fn seed(&self, tick: u64) -> u64 {
        siphash(self.secret, &[RACE, tick])
    }
}

/// Of the words' bytes, the lowest of each first.
fn siphash(key: [u64; 2], words: &[u64]) -> u64 {
    let mut v = [
        key[0] ^ 0x736f_6d65_7073_6575,
        key[1] ^ 0x646f_7261_6e64_6f6d,
        key[0] ^ 0x6c79_6765_6e65_7261,
        key[1] ^ 0x7465_6462_7974_6573,
    ];
    let length = (words.len() as u64 * 8) << 56;
    for &word in words.iter().chain([&length]) {
        v[3] ^= word;
        mix(&mut v);
        mix(&mut v);
        v[0] ^= word;
    }
    v[2] ^= 0xff;
    for _ in 0..4 {
        mix(&mut v);
    }
    v[0] ^ v[1] ^ v[2] ^ v[3]
}

fn mix(v: &mut [u64; 4]) {
    v[0] = v[0].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(13) ^ v[0];
    v[0] = v[0].rotate_left(32);
    v[2] = v[2].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(16) ^ v[2];
    v[0] = v[0].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(21) ^ v[0];
    v[2] = v[2].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(17) ^ v[2];
    v[2] = v[2].rotate_left(32);
}

/// From the paper on SipHash, whose key and message are the bytes 0, 1, 2 and so on.
#[cfg(test)]
#[test]
fn it_is_siphash() {
    let key = [0x0706_0504_0302_0100, 0x0f0e_0d0c_0b0a_0908];
    assert!(siphash(key, &[]) == 0x726f_db47_dd0e_0e31);
    assert!(siphash(key, &[0x0706_0504_0302_0100]) == 0x93f5_f579_9a93_2462);
}
