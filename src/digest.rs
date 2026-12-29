//! SHA-256 as lowercase hex: the one encoder for every digest matra
//! reports or checks.
//!
//! Three callers need it: the composition root, which records the
//! analysed text's digest in each document's provenance, and the two
//! model adapters, which verify their pinned artifacts and report a
//! model's digest. It lives in neither adapter because adapters do not import
//! each other, and in no port because it is not a contract.

use sha2::{Digest, Sha256};

/// SHA-256 of `bytes`, lowercase hex.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Whether bytes fed in pieces are a pinned artifact: its size, then its
/// digest. Pieces, so a build that cannot hold a whole model beside its
/// loader's copy can still check it.
#[cfg_attr(not(any(feature = "udpipe", feature = "wasm")), allow(dead_code))]
pub(crate) struct Check<'a> {
    size: u64,
    sha256: &'a str,
    seen: u64,
    hasher: Sha256,
}

#[cfg_attr(not(any(feature = "udpipe", feature = "wasm")), allow(dead_code))]
impl<'a> Check<'a> {
    /// A check against a size in bytes and a SHA-256 in hex.
    pub(crate) fn new(size: u64, sha256: &'a str) -> Self {
        Self {
            size,
            sha256,
            seen: 0,
            hasher: Sha256::new(),
        }
    }

    /// Take the next piece. Bytes past the pinned size are counted and
    /// not hashed, since the check has already failed.
    pub(crate) fn update(&mut self, piece: &[u8]) {
        self.seen += piece.len() as u64;
        if self.seen <= self.size {
            self.hasher.update(piece);
        }
    }

    /// Whether everything fed is the pinned artifact.
    pub(crate) fn passes(self) -> bool {
        self.seen == self.size && hex(&self.hasher.finalize()).eq_ignore_ascii_case(self.sha256)
    }
}

/// Lowercase hex of a digest, two characters per byte, leading zeros
/// kept, so a pin written from `sha256sum` output compares equal.
///
/// sha2 0.11 no longer formats its output with `{:x}`.
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However the bytes are cut, the answer is about the whole.
    #[test]
    fn a_check_reads_pieces_as_the_whole() {
        let passes = |size, pieces: &[&[u8]]| {
            let sha256 = sha256_hex(b"abc");
            let mut check = Check::new(size, &sha256);
            for piece in pieces {
                check.update(piece);
            }
            check.passes()
        };
        assert!(passes(3, &[b"abc"]));
        assert!(passes(3, &[b"a", b"", b"bc"]));
        assert!(!passes(3, &[b"ab"]), "short");
        assert!(!passes(3, &[b"abc", b"d"]), "long");
        assert!(!passes(3, &[b"abd"]), "same size, other bytes");
        assert!(!passes(4, &[b"abc"]), "right digest, wrong size");
    }

    /// The vector is the FIPS 180-2 SHA-256 of "abc".
    #[test]
    fn hex_renders_a_digest_as_sha256sum_does() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hex(&[0x00, 0x0f, 0xf0, 0xff]), "000ff0ff");
    }
}
