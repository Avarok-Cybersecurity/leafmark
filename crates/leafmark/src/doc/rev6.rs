//! Password checks for the AES-256 handler, revisions 5 and 6 (ISO 32000-2 Algorithms 2.A
//! and 2.B): which of the user and owner passwords a candidate is. The syntax layer accepts
//! either without saying which.

use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use alloc::vec::Vec;
use sha2::{Digest, Sha256, Sha384, Sha512};

/// Algorithm 2.B (revision 6; revision 5 is the plain SHA-256): the 32-byte hash of
/// `password ‖ salt ‖ u`.
fn hash(revision: u8, password: &[u8], salt: &[u8], u: &[u8]) -> Vec<u8> {
    let mut k: Vec<u8> = Sha256::new()
        .chain_update(password)
        .chain_update(salt)
        .chain_update(u)
        .finalize()
        .to_vec();
    if revision < 6 {
        return k;
    }
    let mut round = 0u32;
    loop {
        let unit: Vec<u8> = [password, &k, u].concat();
        let mut e = unit.repeat(64);
        let cipher = Aes128::new_from_slice(&k[..16]).expect("16-byte key");
        let mut prev: [u8; 16] = k[16..32].try_into().expect("16-byte iv");
        for block in e.as_chunks_mut::<16>().0 {
            for (b, p) in block.iter_mut().zip(prev) {
                *b ^= p;
            }
            cipher.encrypt_block(block.into());
            prev = *block;
        }
        let sum: u32 = e[..16].iter().map(|&b| b as u32).sum();
        k = match sum % 3 {
            0 => Sha256::digest(&e).to_vec(),
            1 => Sha384::digest(&e).to_vec(),
            _ => Sha512::digest(&e).to_vec(),
        };
        round += 1;
        let last = *e.last().expect("non-empty");
        if round >= 64 && (last as u32) + 32 <= round {
            break;
        }
    }
    k.truncate(32);
    k
}

/// `(is_user, is_owner)` for a candidate password, given the `/O` and `/U` strings (48 bytes:
/// hash, validation salt, key salt). Malformed strings match nothing.
pub fn check(revision: u8, o: &[u8], u: &[u8], password: &str) -> (bool, bool) {
    let (Some(o), Some(u)) = (o.get(..48), u.get(..48)) else {
        return (false, false);
    };
    let pw = &password.as_bytes()[..password.len().min(127)];
    let user = hash(revision, pw, &u[32..40], &[]) == u[..32];
    let owner = hash(revision, pw, &o[32..40], u) == o[..32];
    (user, owner)
}
