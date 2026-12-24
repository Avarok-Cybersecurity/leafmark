//! Encryption metadata (spec 03 §3 `encryption`) and the owner-password path the syntax layer
//! lacks for revisions 2–4 (Algorithm 7, spec 07 §13).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Dict, FromBytes, Name};

use super::md5::{md5, rc4};
use super::trailer::{find, rfind, trailers};

const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

/// The standard security handler's parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionInfo {
    /// `V`.
    pub version: u8,
    /// `R`.
    pub revision: u8,
    /// Key length in bits.
    pub bits: u16,
    /// `RC4` or `AES`.
    pub algorithm: &'static str,
    /// The empty user password opens the document.
    pub empty_user: bool,
    owner: Vec<u8>,
    user: Vec<u8>,
}

impl EncryptionInfo {
    /// The `/O` string.
    pub(crate) fn owner(&self) -> &[u8] {
        &self.owner
    }

    /// The `/U` string.
    pub(crate) fn user(&self) -> &[u8] {
        &self.user
    }

    /// PyMuPDF's `metadata['encryption']` string.
    pub fn describe(&self) -> String {
        format!(
            "Standard V{} R{} {}-bit {}",
            self.version, self.revision, self.bits, self.algorithm
        )
    }

    /// Reads `/Encrypt` from the trailer; `None` when the document is not encrypted.
    pub fn read(data: &[u8]) -> Option<Self> {
        let ts = trailers(data);
        let t = ts.iter().find(|t| t.contains_key(b"Encrypt"))?;
        let d = match t.get_ref(b"Encrypt") {
            Some(r) => object_dict(data, r.into())?,
            None => t.get::<Dict<'_>>(b"Encrypt")?,
        };
        let version = d.get::<i64>(b"V").unwrap_or(0).clamp(0, 255) as u8;
        let revision = d.get::<i64>(b"R").unwrap_or(0).clamp(0, 255) as u8;
        let length = d.get::<i64>(b"Length").map(|l| l.clamp(40, 256) as u16);
        let cfm = d
            .get::<Dict<'_>>(b"CF")
            .and_then(|cf| {
                let stmf = d
                    .get::<Name<'_>>(b"StmF")
                    .map(|n| String::from(n.as_str()))
                    .unwrap_or_else(|| String::from("StdCF"));
                cf.get::<Dict<'_>>(stmf.as_bytes())
            })
            .and_then(|f| f.get::<Name<'_>>(b"CFM").map(|n| String::from(n.as_str())));
        let (bits, algorithm) = match version {
            1 => (40, "RC4"),
            2 | 3 => (length.unwrap_or(40), "RC4"),
            4 => (
                128,
                if cfm.as_deref() == Some("V2") {
                    "RC4"
                } else {
                    "AES"
                },
            ),
            _ => (256, "AES"),
        };
        let string = |k: &[u8]| {
            d.get::<hayro_syntax::object::String<'_>>(k)
                .map(|s| s.as_bytes().to_vec())
                .unwrap_or_default()
        };
        let (owner, user) = (string(b"O"), string(b"U"));
        Some(Self {
            version,
            revision,
            bits,
            algorithm,
            empty_user: false,
            owner,
            user,
        })
    }
}

/// Parses `n g obj << … >>` by scanning from the end, so the last definition (the one an
/// incremental update made) wins. The Encrypt dictionary is never itself encrypted.
fn object_dict(data: &[u8], id: hayro_syntax::object::ObjectIdentifier) -> Option<Dict<'_>> {
    let pat = format!("{} {} obj", id.obj_number, id.gen_number);
    let mut end = data.len();
    while let Some(at) = rfind(&data[..end], pat.as_bytes()) {
        let boundary = at == 0 || !data[at - 1].is_ascii_digit();
        if boundary {
            let rest = &data[at + pat.len()..];
            let open = find(&rest[..rest.len().min(66)], b"<<")?;
            return Dict::from_bytes(&rest[open..]);
        }
        end = at;
    }
    None
}

/// Algorithm 7: derives the user password from a candidate owner password (R2–R4). `None` for
/// other revisions or when the result is not representable as a password string.
pub fn owner_to_user(data: &[u8], enc: &EncryptionInfo, owner_pw: &str) -> Option<String> {
    if !(2..=4).contains(&enc.revision) || enc.owner.len() < 32 {
        return None;
    }
    let n = if enc.revision == 2 {
        5
    } else {
        (enc.bits / 8) as usize
    };
    let pw = owner_pw.as_bytes();
    let mut padded = [0u8; 32];
    let k = pw.len().min(32);
    padded[..k].copy_from_slice(&pw[..k]);
    padded[k..].copy_from_slice(&PAD[..32 - k]);
    let mut h = md5(&padded);
    if enc.revision >= 3 {
        for _ in 0..50 {
            h = md5(&h[..n.min(16)]);
        }
    }
    let key = &h[..n.min(16)];
    let mut buf = enc.owner[..32].to_vec();
    if enc.revision == 2 {
        rc4(key, &mut buf);
    } else {
        for i in (0..20u8).rev() {
            let k2: Vec<u8> = key.iter().map(|b| b ^ i).collect();
            rc4(&k2, &mut buf);
        }
    }
    let _ = data;
    let len = (0..=32).find(|&l| buf[l..] == PAD[..32 - l])?;
    String::from_utf8(buf[..len].to_vec()).ok()
}

/// Counts page objects by scanning, for `page_count` on a locked document.
pub fn count_page_objects(data: &[u8]) -> usize {
    let mut n = 0;
    for pat in [&b"/Type/Page"[..], b"/Type /Page"] {
        let mut i = 0;
        while let Some(p) = find(&data[i..], pat) {
            let end = i + p + pat.len();
            if data.get(end) != Some(&b's') {
                n += 1;
            }
            i = end;
        }
    }
    n
}
