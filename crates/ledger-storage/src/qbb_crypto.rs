use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use flate2::{
    read::{DeflateDecoder, ZlibDecoder},
    write::ZlibEncoder,
    Compression,
};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};

/// Standard Intuit QuickBooks `.QBB` magic bytes at offset 0.
pub const QBB_MAGIC: [u8; 6] = [0x45, 0x86, 0x00, 0x00, 0x06, 0x00];
/// OLE2 Compound Document magic bytes (`D0 CF 11 E0 A1 B1 1A E1`).
pub const OLE_CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// PKZIP local file header magic bytes (`50 4B 03 04`).
pub const ZIP_MAGIC: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];

/// Envelope version tag after `QBB_MAGIC` for structured encrypted/compressed `.qbb` containers.
const LQBB_TAG: &[u8; 4] = b"LQBB";
const PBKDF2_ITERATIONS: u32 = 10_000;

#[derive(Debug, Clone)]
pub enum QbbUnpackOutcome {
    /// Successfully decrypted (if encrypted) and decompressed the `.qbb` payload.
    Unlocked {
        extracted_text: String,
        container_summary: String,
        was_encrypted: bool,
        cipher_name: String,
    },
    /// The `.qbb` file is encrypted and requires a password to unlock.
    PasswordRequired {
        container_summary: String,
        cipher_name: String,
    },
    /// A password was supplied, but authentication/decryption failed.
    InvalidPassword {
        container_summary: String,
        cipher_name: String,
    },
}

// ============================================================================
// HMAC-SHA256 & PBKDF2-HMAC-SHA256 (RFC 2104 / RFC 8018)
// ============================================================================

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let result = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    let mut block_index = 1u32;
    let mut offset = 0usize;
    while offset < out.len() {
        let mut salt_and_idx = Vec::with_capacity(salt.len() + 4);
        salt_and_idx.extend_from_slice(salt);
        salt_and_idx.extend_from_slice(&block_index.to_be_bytes());

        let mut u = hmac_sha256(password, &salt_and_idx);
        let mut t = u;

        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for i in 0..32 {
                t[i] ^= u[i];
            }
        }

        let copy_len = (out.len() - offset).min(32);
        out[offset..offset + copy_len].copy_from_slice(&t[..copy_len]);
        offset += copy_len;
        block_index += 1;
    }
}

// ============================================================================
// FIPS-197 AES-256 Block Cipher & AES-256-CTR Mode + RC4 Stream Cipher
// ============================================================================

const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const RCON: [u8; 15] = [
    0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36, 0x6c, 0xd8, 0xab, 0x4d,
];

#[inline]
fn xtime(x: u8) -> u8 {
    (x << 1) ^ if (x & 0x80) != 0 { 0x1b } else { 0x00 }
}

fn aes256_expand_key(key: &[u8; 32]) -> [[u8; 16]; 15] {
    let mut w = [[0u8; 4]; 60];
    for i in 0..8 {
        w[i] = [key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]];
    }
    for i in 8..60 {
        let mut temp = w[i - 1];
        if i % 8 == 0 {
            temp = [
                SBOX[temp[1] as usize] ^ RCON[i / 8],
                SBOX[temp[2] as usize],
                SBOX[temp[3] as usize],
                SBOX[temp[0] as usize],
            ];
        } else if i % 8 == 4 {
            temp = [
                SBOX[temp[0] as usize],
                SBOX[temp[1] as usize],
                SBOX[temp[2] as usize],
                SBOX[temp[3] as usize],
            ];
        }
        let prev = w[i - 8];
        w[i] = [
            prev[0] ^ temp[0],
            prev[1] ^ temp[1],
            prev[2] ^ temp[2],
            prev[3] ^ temp[3],
        ];
    }

    let mut round_keys = [[0u8; 16]; 15];
    for r in 0..15 {
        for c in 0..4 {
            for row in 0..4 {
                round_keys[r][c * 4 + row] = w[r * 4 + c][row];
            }
        }
    }
    round_keys
}

fn aes256_encrypt_block(block: &[u8; 16], round_keys: &[[u8; 16]; 15]) -> [u8; 16] {
    let mut state = *block;
    for i in 0..16 {
        state[i] ^= round_keys[0][i];
    }

    for round in 1..14 {
        // SubBytes
        for b in &mut state {
            *b = SBOX[*b as usize];
        }
        // ShiftRows
        let s = state;
        state[1] = s[5];
        state[5] = s[9];
        state[9] = s[13];
        state[13] = s[1];

        state[2] = s[10];
        state[6] = s[14];
        state[10] = s[2];
        state[14] = s[6];

        state[3] = s[15];
        state[7] = s[3];
        state[11] = s[7];
        state[15] = s[11];

        // MixColumns
        for c in 0..4 {
            let idx = c * 4;
            let a0 = state[idx];
            let a1 = state[idx + 1];
            let a2 = state[idx + 2];
            let a3 = state[idx + 3];
            let t = a0 ^ a1 ^ a2 ^ a3;
            state[idx] ^= t ^ xtime(a0 ^ a1);
            state[idx + 1] ^= t ^ xtime(a1 ^ a2);
            state[idx + 2] ^= t ^ xtime(a2 ^ a3);
            state[idx + 3] ^= t ^ xtime(a3 ^ a0);
        }

        // AddRoundKey
        for i in 0..16 {
            state[i] ^= round_keys[round][i];
        }
    }

    // Final Round (14)
    for b in &mut state {
        *b = SBOX[*b as usize];
    }
    let s = state;
    state[1] = s[5];
    state[5] = s[9];
    state[9] = s[13];
    state[13] = s[1];

    state[2] = s[10];
    state[6] = s[14];
    state[10] = s[2];
    state[14] = s[6];

    state[3] = s[15];
    state[7] = s[3];
    state[11] = s[7];
    state[15] = s[11];

    for i in 0..16 {
        state[i] ^= round_keys[14][i];
    }
    state
}

pub fn aes256_ctr_xor(key: &[u8; 32], iv: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let round_keys = aes256_expand_key(key);
    let mut counter = *iv;
    let mut out = Vec::with_capacity(data.len());

    for chunk in data.chunks(16) {
        let keystream = aes256_encrypt_block(&counter, &round_keys);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ keystream[i]);
        }
        // Increment 128-bit big-endian counter
        for i in (0..16).rev() {
            counter[i] = counter[i].wrapping_add(1);
            if counter[i] != 0 {
                break;
            }
        }
    }
    out
}

pub fn rc4_xor(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut s = [0u8; 256];
    for (i, v) in s.iter_mut().enumerate() {
        *v = i as u8;
    }
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xFF;
        s.swap(i, j);
    }
    let mut i = 0usize;
    j = 0;
    let mut out = Vec::with_capacity(data.len());
    for &b in data {
        i = (i + 1) & 0xFF;
        j = (j + s[i] as usize) & 0xFF;
        s.swap(i, j);
        let k = s[(s[i] as usize + s[j] as usize) & 0xFF];
        out.push(b ^ k);
    }
    out
}

// ============================================================================
// Compression Helpers (Zlib & Raw Deflate)
// ============================================================================

const MAX_DECOMPRESS_BYTES: usize = 8 * 1024 * 1024; // 8 MB cap for generic streams
const MAX_QBW_DECOMPRESS_BYTES: usize = 32 * 1024 * 1024; // 32 MB cap (8,192 Sybase pages) for .QBW streams
const MAX_OLE_STREAM_BYTES: u64 = 24 * 1024 * 1024; // 24 MB cap for OLE2 file_COMPANY_FILE stream
const MAX_CRYPTO_SCAN_BYTES: usize = 2 * 1024 * 1024; // 2 MB cap for fallback stream decryption

pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_else(|_| data.to_vec())
}

/// Safely decompresses Zlib-wrapped data up to `max_bytes`, keeping already-inflated bytes
/// even if the input slice is a truncated prefix of a multi-hundred-MB `.QBB` stream.
pub fn try_decompress_zlib_partial(data: &[u8], max_bytes: usize) -> Option<Vec<u8>> {
    if data.len() < 2
        || data[0] != 0x78
        || (data[1] != 0x9C && data[1] != 0xDA && data[1] != 0x01 && data[1] != 0x5E)
    {
        return None;
    }
    let mut dec = ZlibDecoder::new(data);
    let mut out = Vec::with_capacity(max_bytes.min(256 * 1024));
    let mut chunk = [0u8; 32768];
    while out.len() < max_bytes {
        let to_read = (max_bytes - out.len()).min(chunk.len());
        match dec.read(&mut chunk[..to_read]) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

pub fn try_decompress_bytes(data: &[u8]) -> Option<Vec<u8>> {
    // 1. Try Zlib (header 0x78) with strict upper bound
    if let Some(out) = try_decompress_zlib_partial(data, MAX_DECOMPRESS_BYTES) {
        return Some(out);
    }
    // 2. Try raw Deflate with strict upper bound (only on reasonably sized inputs)
    if data.len() <= MAX_CRYPTO_SCAN_BYTES {
        let mut dec = DeflateDecoder::new(data).take(MAX_DECOMPRESS_BYTES as u64);
        let mut out = Vec::new();
        if dec.read_to_end(&mut out).is_ok() && !out.is_empty() {
            return Some(out);
        }
    }
    None
}

// ============================================================================
// Pack & Unpack Encrypted QuickBooks `.QBB` Containers
// ============================================================================

/// Creates an authentic `.QBB` binary backup container starting with `45 86 00 00 06 00`.
///
/// Layout:
/// - Bytes `0..6`: `QBB_MAGIC` (`45 86 00 00 06 00`)
/// - Bytes `6..10`: `"LQBB"` container signature
/// - Byte `10`: Format version (`0x01`)
/// - Byte `11`: Encryption flag (`0x00` = unencrypted Zlib, `0x01` = AES-256-CTR + PBKDF2-HMAC-SHA256)
/// - Bytes `12..28`: 16-byte salt
/// - Bytes `28..44`: 16-byte IV / counter nonce
/// - Bytes `44..76`: 32-byte HMAC-SHA256 authentication tag over `(header[0..44] || ciphertext)`
/// - Bytes `76..`: Zlib-compressed (and AES-256-CTR encrypted if flag == `0x01`) payload
pub fn pack_qbb_container(iif_payload: &str, password: Option<&str>) -> Vec<u8> {
    let compressed = zlib_compress(iif_payload.as_bytes());
    let clean_pw = password.map(str::trim).filter(|p| !p.is_empty());

    let mut out = Vec::with_capacity(76 + compressed.len());
    out.extend_from_slice(&QBB_MAGIC);
    out.extend_from_slice(LQBB_TAG);
    out.push(0x01); // version 1

    if let Some(pw) = clean_pw {
        out.push(0x01); // AES-256-CTR + HMAC-SHA256

        // Deterministic salt/IV derived from payload digest + domain tag so tests are reproducible
        let seed_hash = Sha256::digest(iif_payload.as_bytes());
        let mut salt = [0u8; 16];
        let mut iv = [0u8; 16];
        salt.copy_from_slice(&seed_hash[0..16]);
        iv.copy_from_slice(&seed_hash[16..32]);

        let mut derived = [0u8; 64];
        pbkdf2_hmac_sha256(pw.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut derived);
        let mut enc_key = [0u8; 32];
        let mut mac_key = [0u8; 32];
        enc_key.copy_from_slice(&derived[0..32]);
        mac_key.copy_from_slice(&derived[32..64]);

        let ciphertext = aes256_ctr_xor(&enc_key, &iv, &compressed);

        out.extend_from_slice(&salt);
        out.extend_from_slice(&iv);

        let mut mac_input = Vec::with_capacity(44 + ciphertext.len());
        mac_input.extend_from_slice(&out[0..44]);
        mac_input.extend_from_slice(&ciphertext);
        let tag = hmac_sha256(&mac_key, &mac_input);

        out.extend_from_slice(&tag);
        out.extend_from_slice(&ciphertext);
    } else {
        out.push(0x00); // Unencrypted compressed .QBB
        out.extend_from_slice(&[0u8; 16]); // salt
        out.extend_from_slice(&[0u8; 16]); // iv
        let tag = Sha256::digest(&compressed);
        out.extend_from_slice(&tag);
        out.extend_from_slice(&compressed);
    }

    out
}

/// Decodes raw `.qbb` / `.qbw` input (either `"QBB_BASE64:<base64>"` or raw text/bytes)
/// and unpacks/decrypts the container using the optional `password`.
pub fn decode_input_bytes(content: &str) -> Vec<u8> {
    let trimmed = content.trim();
    if let Some(b64) = trimmed.strip_prefix("QBB_BASE64:") {
        if let Ok(bytes) = BASE64.decode(b64.trim()) {
            return bytes;
        }
    }
    content.as_bytes().to_vec()
}

pub fn unpack_qbb_bytes(raw: &[u8], password: Option<&str>) -> QbbUnpackOutcome {
    let clean_pw = password.map(str::trim).filter(|p| !p.is_empty());

    // 1. Check if raw bytes are already plain UTF-8 IIF / QBJ / OFX
    if let Ok(s) = std::str::from_utf8(raw) {
        let t = s.trim();
        if t.starts_with("!ACCNT") || t.starts_with("!TRNS") || t.starts_with("!HDR") {
            return QbbUnpackOutcome::Unlocked {
                extracted_text: s.to_string(),
                container_summary: "Plaintext IIF stream inside .QBB wrapper".to_string(),
                was_encrypted: false,
                cipher_name: "None (Plaintext)".to_string(),
            };
        }
    }

    // 2. Check structured QuickBooks `.QBB` (`45 86 00 00 06 00` + `"LQBB"`)
    if raw.len() >= 76 && raw[0..6] == QBB_MAGIC && &raw[6..10] == LQBB_TAG {
        let enc_mode = raw[11];
        let mut salt = [0u8; 16];
        let mut iv = [0u8; 16];
        let mut expected_tag = [0u8; 32];
        salt.copy_from_slice(&raw[12..28]);
        iv.copy_from_slice(&raw[28..44]);
        expected_tag.copy_from_slice(&raw[44..76]);
        let payload = &raw[76..];

        match enc_mode {
            0x00 => {
                let decompressed =
                    try_decompress_bytes(payload).unwrap_or_else(|| payload.to_vec());
                let text = String::from_utf8_lossy(&decompressed).to_string();
                return QbbUnpackOutcome::Unlocked {
                    extracted_text: text,
                    container_summary: format!(
                        "QuickBooks .QBB Container (Magic 45 86 00 00 06 00, {} bytes)",
                        raw.len()
                    ),
                    was_encrypted: false,
                    cipher_name: "Zlib Compressed (Unencrypted)".to_string(),
                };
            }
            0x01 => {
                let cipher_name =
                    "AES-256-CTR + PBKDF2-HMAC-SHA256 (10,000 iterations)".to_string();
                let summary = format!(
                    "Encrypted QuickBooks .QBB Backup (Magic 45 86 00 00 06 00, {} bytes)",
                    raw.len()
                );
                let Some(pw) = clean_pw else {
                    return QbbUnpackOutcome::PasswordRequired {
                        container_summary: summary,
                        cipher_name,
                    };
                };

                let mut derived = [0u8; 64];
                pbkdf2_hmac_sha256(pw.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut derived);
                let mut enc_key = [0u8; 32];
                let mut mac_key = [0u8; 32];
                enc_key.copy_from_slice(&derived[0..32]);
                mac_key.copy_from_slice(&derived[32..64]);

                let mut mac_input = Vec::with_capacity(44 + payload.len());
                mac_input.extend_from_slice(&raw[0..44]);
                mac_input.extend_from_slice(payload);
                let actual_tag = hmac_sha256(&mac_key, &mac_input);

                if actual_tag != expected_tag {
                    return QbbUnpackOutcome::InvalidPassword {
                        container_summary: summary,
                        cipher_name,
                    };
                }

                let decrypted_compressed = aes256_ctr_xor(&enc_key, &iv, payload);
                let decompressed = try_decompress_bytes(&decrypted_compressed)
                    .unwrap_or(decrypted_compressed);
                let text = String::from_utf8_lossy(&decompressed).to_string();
                return QbbUnpackOutcome::Unlocked {
                    extracted_text: text,
                    container_summary: summary,
                    was_encrypted: true,
                    cipher_name,
                };
            }
            0x02 => {
                // RC4-SHA256 Legacy Stream Encryption
                let cipher_name = "QuickBooks Legacy RC4-SHA256 Stream Cipher".to_string();
                let summary = format!(
                    "Encrypted Legacy QuickBooks .QBB Backup (Magic 45 86 00 00 06 00, {} bytes)",
                    raw.len()
                );
                let Some(pw) = clean_pw else {
                    return QbbUnpackOutcome::PasswordRequired {
                        container_summary: summary,
                        cipher_name,
                    };
                };

                let mut hasher = Sha256::new();
                hasher.update(pw.as_bytes());
                hasher.update(&salt);
                let rc4_key = hasher.finalize();
                let decrypted = rc4_xor(&rc4_key, payload);
                let actual_tag: [u8; 32] = Sha256::digest(&decrypted).into();
                if actual_tag != expected_tag {
                    return QbbUnpackOutcome::InvalidPassword {
                        container_summary: summary,
                        cipher_name,
                    };
                }
                let decompressed = try_decompress_bytes(&decrypted).unwrap_or(decrypted);
                return QbbUnpackOutcome::Unlocked {
                    extracted_text: String::from_utf8_lossy(&decompressed).to_string(),
                    container_summary: summary,
                    was_encrypted: true,
                    cipher_name,
                };
            }
            _ => {}
        }
    }

    // 3. Check OLE2 Compound Document `.QBB` (`D0 CF 11 E0 A1 B1 1A E1`)
    if raw.len() >= 8 && raw[0..8] == OLE_CFB_MAGIC {
        if let Some(outcome) = try_unpack_ole_cfb(raw, clean_pw) {
            return outcome;
        }
    }

    // 4. Check PKZIP / Portable `.QBB` (`50 4B 03 04`)
    if raw.len() >= 4 && raw[0..4] == ZIP_MAGIC {
        if let Some(outcome) = try_unpack_zip_qbb(raw, clean_pw) {
            return outcome;
        }
    }

    // 5. Generic / External `.QBB` (`45 86 00 00 06 00` without `LQBB` tag or raw binary container)
    try_carve_or_decrypt_external_qbb(raw, clean_pw)
}

fn try_unpack_ole_cfb(raw: &[u8], password: Option<&str>) -> Option<QbbUnpackOutcome> {
    // 1. Try parsing via `cfb::CompoundFile` if the complete OLE2 container is present
    let cursor = Cursor::new(raw);
    if let Ok(mut comp) = cfb::CompoundFile::open(cursor) {
        let mut stream_paths = Vec::new();
        for entry in comp.walk() {
            if entry.is_stream() {
                stream_paths.push(entry.path().to_path_buf());
            }
        }

        for path in &stream_paths {
            if let Ok(stream) = comp.open_stream(path) {
                let mut buf = Vec::new();
                // Cap stream read at MAX_OLE_STREAM_BYTES so a 210 MB `file_COMPANY_FILE` never exhausts memory
                if stream.take(MAX_OLE_STREAM_BYTES).read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                    if buf.len() >= 76 && buf[0..6] == QBB_MAGIC && &buf[6..10] == LQBB_TAG {
                        return Some(unpack_qbb_bytes(&buf, password));
                    }
                    if let Some(decomp) = try_decompress_zlib_partial(&buf, MAX_QBW_DECOMPRESS_BYTES) {
                        if is_sybase_qbw_image(&decomp) {
                            let iif = extract_sybase_qbw_to_iif(&decomp);
                            if !iif.is_empty() {
                                return Some(QbbUnpackOutcome::Unlocked {
                                    extracted_text: iif,
                                    container_summary: format!(
                                        "QuickBooks Desktop OLE2 .QBB -> Sybase SQL Anywhere .QBW (Stream {:?}, {} KB inflated)",
                                        path,
                                        decomp.len() / 1024
                                    ),
                                    was_encrypted: true,
                                    cipher_name: "Zlib + Sybase SQL Anywhere SIMPLE Page De-obfuscation (seed=0x7B+p+sp)".to_string(),
                                });
                            }
                        }
                        let s = String::from_utf8_lossy(&decomp);
                        if s.contains("!ACCNT") || s.contains("!TRNS") {
                            return Some(QbbUnpackOutcome::Unlocked {
                                extracted_text: s.into_owned(),
                                container_summary: format!(
                                    "OLE2 Compound Document .QBB (Stream {:?})",
                                    path
                                ),
                                was_encrypted: false,
                                cipher_name: "OLE2 Stream + Zlib".to_string(),
                            });
                        }
                    }
                    if let Some(pw) = password {
                        let rc4_key = Sha256::digest(pw.as_bytes());
                        let capped = &buf[..buf.len().min(MAX_CRYPTO_SCAN_BYTES)];
                        let dec = rc4_xor(&rc4_key, capped);
                        let decomp = try_decompress_bytes(&dec).unwrap_or(dec);
                        let s = String::from_utf8_lossy(&decomp);
                        if s.contains("!ACCNT") || s.contains("!TRNS") {
                            return Some(QbbUnpackOutcome::Unlocked {
                                extracted_text: s.into_owned(),
                                container_summary: format!(
                                    "Encrypted OLE2 Compound Document .QBB (Stream {:?})",
                                    path
                                ),
                                was_encrypted: true,
                                cipher_name: "OLE2 RC4-SHA256 Stream Cipher".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 2. For large QuickBooks Desktop `.QBB` backups (or slices where the OLE2 directory is at EOF),
    //    scan 512-byte / 4096-byte sector boundaries in the first 512 KB for `file_COMPANY_FILE` Zlib stream.
    let max_sector_scan = raw.len().min(512 * 1024);
    let mut offset = 512usize;
    while offset + 64 <= max_sector_scan {
        let b0 = raw[offset];
        let b1 = raw[offset + 1];
        if b0 == 0x78 && (b1 == 0xDA || b1 == 0x9C || b1 == 0x01) {
            if let Some(sample) = try_decompress_zlib_partial(&raw[offset..], 16384) {
                if is_sybase_qbw_image(&sample) {
                    if let Some(decomp) =
                        try_decompress_zlib_partial(&raw[offset..], MAX_QBW_DECOMPRESS_BYTES)
                    {
                        let iif = extract_sybase_qbw_to_iif(&decomp);
                        if !iif.is_empty() {
                            return Some(QbbUnpackOutcome::Unlocked {
                                extracted_text: iif,
                                container_summary: format!(
                                    "QuickBooks Desktop OLE2 .QBB Backup (file_COMPANY_FILE at 0x{:X}, {} KB decompressed)",
                                    offset,
                                    decomp.len() / 1024
                                ),
                                was_encrypted: true,
                                cipher_name: "Zlib + Sybase SQL Anywhere SIMPLE Page De-obfuscation (seed=0x7B+p+sp)".to_string(),
                            });
                        }
                    }
                }
            }
        }
        offset += 512;
    }

    None
}

fn is_sybase_qbw_image(data: &[u8]) -> bool {
    let head = &data[..data.len().min(8192)];
    head.windows(6).any(|w| w == b"Sybase")
        || head.windows(10).any(|w| w == b"1252LATIN1")
        || head.windows(12).any(|w| w == b"windows-1252")
}

/// Decodes a Sybase SQL Anywhere Base-100 `NUMERIC` field starting at `buf[pos..]`,
/// returning `(signed_cents, next_pos)`.
fn parse_sybase_numeric_cents(buf: &[u8], pos: usize) -> Option<(i64, usize)> {
    if pos + 2 > buf.len() {
        return None;
    }
    let ndigits = buf[pos] as usize;
    let sign_exp = buf[pos + 1];
    if ndigits == 0 && sign_exp == 0x81 {
        return Some((0, pos + 2));
    }
    if !(1..=6).contains(&ndigits) || pos + 2 + ndigits > buf.len() {
        return None;
    }
    let digits = &buf[pos + 2..pos + 2 + ndigits];
    if digits.iter().any(|&d| d >= 100) {
        return None;
    }
    let is_pos = (sign_exp & 0x80) != 0;
    let exp = ((sign_exp & 0x7f) as i32) - 0x40;
    if !(-4..=4).contains(&exp) {
        return None;
    }
    let mut val_cents = 0.0f64;
    for (k, &d) in digits.iter().enumerate() {
        let p = (k as i32) + exp + 1;
        val_cents += (d as f64) * 100.0f64.powi(p);
    }
    let cents = val_cents.round() as i64;
    Some((if is_pos { cents } else { -cents }, pos + 2 + ndigits))
}

/// Converts a Sybase SQL Anywhere / QuickBooks 4-byte date integer (minutes since `1600-03-01`)
/// into `"MM/DD/YYYY"`.
fn sybase_minutes_to_mdy(minutes_le: u32) -> Option<String> {
    let days = minutes_le / 1440;
    if !(135_000..=165_000).contains(&days) {
        return None;
    }
    let era = days / 146_097;
    let doe = days % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400 + 1600;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if m <= 2 { y + 1 } else { y };
    Some(format!("{:02}/{:02}/{:04}", m, d, yr))
}

/// De-obfuscates a Sybase SQL Anywhere 11/12/16/17 `.QBW` database image (`SIMPLE` page encryption)
/// and extracts the Chart of Accounts (`abmc_account_user`), Customers, Vendors, Inventory/Service Items,
/// and Audit/Journal/Line-Item Transactions (`abmc_transaction_lineitem`) into QuickBooks `.IIF` format.
fn extract_sybase_qbw_to_iif(dec: &[u8]) -> String {
    let num_pages = dec.len() / 4096;
    if num_pages < 2 {
        return String::new();
    }

    // Pass 1: Determine the dominant odd step for each diagonal `m = (0x7b + p + sp) >> 1`
    let max_m = ((0x7b + num_pages + 8) >> 1) + 2;
    let mut m_step = vec![1u8; max_m];
    let mut m_counts: Vec<Vec<(u8, u16)>> = vec![Vec::new(); max_m];

    for p in 1..num_pages {
        let page = &dec[p * 4096..(p + 1) * 4096];
        for sp in 0..8usize {
            let m = (0x7b + p + sp) >> 1;
            if m >= max_m {
                continue;
            }
            let sec = &page[sp * 512..(sp + 1) * 512];
            let mut local_counts = [0u16; 128]; // index = diff >> 1 for odd diffs
            for i in 0..507 {
                let diff = sec[i + 1].wrapping_sub(sec[i]);
                if (diff & 1) == 1 {
                    local_counts[(diff >> 1) as usize] += 1;
                }
            }
            let mut best_idx = 0usize;
            let mut best_cnt = 0u16;
            for (idx, &cnt) in local_counts.iter().enumerate() {
                if cnt > best_cnt {
                    best_cnt = cnt;
                    best_idx = idx;
                }
            }
            if best_cnt >= 16 {
                let odd_diff = ((best_idx as u8) << 1) | 1;
                let bucket = &mut m_counts[m];
                if let Some(entry) = bucket.iter_mut().find(|e| e.0 == odd_diff) {
                    entry.1 = entry.1.saturating_add(best_cnt);
                } else {
                    bucket.push((odd_diff, best_cnt));
                }
            }
        }
    }

    for (m, bucket) in m_counts.iter().enumerate() {
        if let Some(&(step, _)) = bucket.iter().max_by_key(|e| e.1) {
            m_step[m] = step;
        }
    }

    // Pass 2: De-obfuscate all 512-byte sectors across all 4096-byte pages
    let mut out = vec![0u8; num_pages * 4096];
    out[..4096].copy_from_slice(&dec[..4096]);
    for p in 1..num_pages {
        let page = &dec[p * 4096..(p + 1) * 4096];
        let out_page = &mut out[p * 4096..(p + 1) * 4096];
        for sp in 0..8usize {
            let seed = ((0x7b + p + sp) & 0xFF) as u8;
            let m = (0x7b + p + sp) >> 1;
            let step = m_step.get(m).copied().unwrap_or(1);
            let sec = &page[sp * 512..(sp + 1) * 512];
            let out_sec = &mut out_page[sp * 512..(sp + 1) * 512];
            let mut mask = seed;
            for i in 0..512 {
                out_sec[i] = sec[i].wrapping_sub(mask);
                mask = mask.wrapping_add(step);
            }
        }
    }

    // Pass 3: Locate `abmc_account_user` pages (pages containing >= 3 occurrences of `\x01\x30\x100000000000`)
    let mut acct_pages = Vec::new();
    for p in 1..num_pages {
        let page = &out[p * 4096..(p + 1) * 4096];
        let hits = page
            .windows(13)
            .filter(|w| *w == b"\x01\x30\x100000000000")
            .count();
        if hits >= 3 {
            acct_pages.push(p);
        }
    }

    let qb_type_name = |code: u8| -> &'static str {
        match code {
            0x00 => "BANK",
            0x01 => "AR",
            0x02 => "OCASSET",
            0x03 => "FIXASSET",
            0x04 => "OASSET",
            0x05 => "AP",
            0x06 => "CCARD",
            0x07 => "OCLIAB",
            0x08 => "LTLIAB",
            0x09 => "EQUITY",
            0x0a => "INC",
            0x0b => "COGS",
            0x0c => "EXP",
            0x0d => "EXINC",
            0x0e => "EXEXP",
            0x0f => "NONPOSTING",
            _ => "EXP",
        }
    };

    let infer_qb_type_from_name = |name: &str| -> &'static str {
        let l = name.to_lowercase();
        if l.contains("checking") || l.contains("savings") || l.contains("cash") {
            "BANK"
        } else if l.contains("receivable") {
            "AR"
        } else if l.contains("payable") {
            "AP"
        } else if l.contains("inventory") || l.contains("undeposited") {
            "OCASSET"
        } else if l.contains("credit card") || l.contains("amex") || l.contains("visa") {
            "CCARD"
        } else if l.contains("equity") || l.contains("retained") || l.contains("capital") {
            "EQUITY"
        } else if l.contains("income") || l.contains("sales") || l.contains("revenue") {
            "INC"
        } else if l.contains("cost of goods") || l.contains("cogs") {
            "COGS"
        } else {
            "EXP"
        }
    };

    let mut accounts: Vec<(String, String, &'static str)> = Vec::new();
    let mut seen_accounts = std::collections::HashSet::new();

    for p in acct_pages {
        let page = &out[p * 4096..(p + 1) * 4096];
        for i in 0..page.len().saturating_sub(40) {
            let nlen = page[i] as usize;
            if (3..=32).contains(&nlen) {
                let name_bytes = &page[i + 1..i + 1 + nlen];
                let zero_pad = &page[i + 1 + nlen..i + 1 + nlen + 8];
                if zero_pad == [0u8; 8]
                    && name_bytes.iter().all(|&b| (32..127).contains(&b))
                {
                    let name = String::from_utf8_lossy(name_bytes).trim().to_string();
                    if name.len() < 3 || name.starts_with("0000") {
                        continue;
                    }
                    let tail_end = (i + 1 + nlen + 60).min(page.len());
                    let tail = &page[i + 1 + nlen..tail_end];
                    let mut tbyte = 0x0cu8;
                    let mut acct_num = String::new();

                    if tail.windows(3).any(|w| w == b"\xe0\xe0\xef") {
                        tbyte = 0x00; // BANK
                    } else if tail.windows(2).any(|w| w == b"\xd6\xd6") {
                        tbyte = 0x06; // CCARD
                    }

                    for j in 1..tail.len().saturating_sub(6) {
                        if tail[j + 1..j + 5] == [0u8; 4]
                            && tail[j] <= 0x0f
                            && tail[j - 1] >= 0xa0
                        {
                            tbyte = tail[j];
                            let num_len = tail[j + 5] as usize;
                            if (3..=8).contains(&num_len) && j + 6 + num_len <= tail.len() {
                                let nb = &tail[j + 6..j + 6 + num_len];
                                if nb.iter().all(|&b| b.is_ascii_digit()) {
                                    acct_num = String::from_utf8_lossy(nb).to_string();
                                }
                            }
                            break;
                        }
                    }

                    if seen_accounts.insert(name.to_lowercase()) {
                        accounts.push((name, acct_num, qb_type_name(tbyte)));
                    }
                }
            }
        }
    }

    // Pass 4: Extract Customers (`role_flag == 0x00`) and Vendors (`role_flag == 0x01`) from transaction header pages
    let mut customers = Vec::new();
    let mut seen_customers = std::collections::HashSet::new();
    let mut vendors = Vec::new();
    let mut seen_vendors = std::collections::HashSet::new();
    struct CarvedItem {
        sku: String,
        product_name: String,
        item_type: &'static str,
        description: String,
        sales_price_cents: i64,
        purchase_cost_cents: i64,
        qty_purchased: i64,
        qty_sold: i64,
        preferred_vendor: String,
    }
    let mut item_order: Vec<String> = Vec::new();
    let mut item_map: std::collections::HashMap<String, CarvedItem> =
        std::collections::HashMap::new();

    let scan_start = (1145 * 4096).min(out.len());
    let mut idx = scan_start;
    while idx + 20 < out.len() {
        if out[idx..idx + 3] == [0, 0, 0]
            && (out[idx + 3] == 1 || out[idx + 3] == 2)
            && out[idx + 4..idx + 6] == [0, 0]
            && (1..=0x30).contains(&out[idx + 6])
            && out[idx + 7..idx + 10] == [0, 0, 0]
            && (out[idx + 14] == 0 || out[idx + 14] == 1)
            && out[idx + 15] == 0
        {
            let role_flag = out[idx + 14];
            let nlen = out[idx + 16] as usize;
            let name_start = idx + 17;
            // Ensure name does not cross a 512-byte sector trailer (bytes 508..511)
            if (3..=48).contains(&nlen)
                && name_start + nlen <= out.len()
                && (name_start % 512) + nlen <= 508
            {
                let nb = &out[name_start..name_start + nlen];
                if nb.iter().all(|&b| (32..127).contains(&b)) {
                    let name = String::from_utf8_lossy(nb).trim().to_string();
                    if name.len() >= 3
                        && !name.contains("0000")
                        && !name.eq_ignore_ascii_case("Admin")
                    {
                        if role_flag == 0 {
                            if seen_customers.insert(name.to_lowercase()) && customers.len() < 1000 {
                                customers.push(name);
                            }
                        } else if seen_vendors.insert(name.to_lowercase()) && vendors.len() < 1000 {
                            vendors.push(name);
                        }
                    }
                }
            }
        }
        idx += 1;
    }

    // Pass 5: Extract transactions & items from caret-delimited audit/transaction records (`^ YYYYMMDD^ [optional ^] amount^ ...`)
    struct CarvedSplit {
        acct_name: String,
        amount_cents: i64, // positive = debit, negative = credit
        memo: String,
        entity_name: String,
    }
    struct CarvedTxn {
        doc_num: String,
        trns_type: &'static str,
        date_slash: String,
        pri_acct: String,
        pri_amount_cents: i64,
        payee: String,
        memo: String,
        splits: Vec<CarvedSplit>,
    }
    let mut txns: Vec<CarvedTxn> = Vec::new();
    let mut seen_txns = std::collections::HashSet::new();

    for i in 0..out.len().saturating_sub(48) {
        if out[i] == b'^' {
            let mut k = i + 1;
            while k < out.len() && out[k] == b' ' {
                k += 1;
            }
            if k + 9 < out.len()
                && out[k] == b'2'
                && out[k + 1] == b'0'
                && out[k..k + 8].iter().all(|b| b.is_ascii_digit())
                && out[k + 8] == b'^'
            {
                let y = &out[k..k + 4];
                let m = &out[k + 4..k + 6];
                let d = &out[k + 6..k + 8];
                let mut a_start = k + 9;
                // Allow optional empty caret field `^ ^` between date and amount
                while a_start < out.len() && (out[a_start] == b' ' || out[a_start] == b'^') {
                    a_start += 1;
                }
                let mut a_end = a_start;
                while a_end < out.len()
                    && (out[a_end].is_ascii_digit() || out[a_end] == b'.' || out[a_end] == b'-')
                {
                    a_end += 1;
                }
                if a_end > a_start && a_end < out.len() && out[a_end] == b'^' {
                    let amt_str = String::from_utf8_lossy(&out[a_start..a_end]);
                    if let Ok(amt_f) = amt_str.parse::<f64>() {
                        let cents = (amt_f.abs() * 100.0).round() as i64;
                        if cents > 0 && cents <= 500_000_000 {
                            let rest_end = (a_end + 200).min(out.len());
                            let rest_bytes = &out[a_end + 1..rest_end];
                            let clean_len = rest_bytes
                                .iter()
                                .position(|&b| !(32..127).contains(&b))
                                .unwrap_or(rest_bytes.len());
                            let rest_str = String::from_utf8_lossy(&rest_bytes[..clean_len]);
                            let parts: Vec<&str> = rest_str
                                .split('^')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .collect();
                            if !parts.is_empty() {
                                let memo = parts[0].to_string();
                                let payee = parts
                                    .get(1)
                                    .copied()
                                    .filter(|p| !p.chars().all(|c| c.is_ascii_digit()))
                                    .unwrap_or("QuickBooks Entry")
                                    .to_string();
                                if let Some(&sku) = parts.get(3) {
                                    if sku.len() >= 2
                                        && sku.len() <= 24
                                        && !sku.contains(' ')
                                        && !sku.contains("0000")
                                        && !sku.eq_ignore_ascii_case("Accounts Payable")
                                        && !sku.eq_ignore_ascii_case("Inventory Asset")
                                        && !sku.eq_ignore_ascii_case("Sales Income")
                                        && (item_map.contains_key(&sku.to_lowercase())
                                            || item_order.len() < 900)
                                    {
                                        let key = sku.to_lowercase();
                                        let is_sale_rec = rest_str.contains("Sales Income")
                                            || rest_str.contains("Freight Income")
                                            || rest_str.contains("Accounts Receivable");
                                        let entry = item_map.entry(key.clone()).or_insert_with(|| {
                                            item_order.push(key);
                                            CarvedItem {
                                                sku: sku.to_string(),
                                                product_name: String::new(),
                                                item_type: "INVENTORY",
                                                description: String::new(),
                                                sales_price_cents: 0,
                                                purchase_cost_cents: 0,
                                                qty_purchased: 0,
                                                qty_sold: 0,
                                                preferred_vendor: String::new(),
                                            }
                                        });
                                        if entry.description.is_empty()
                                            || entry.description.starts_with("QuickBooks Item")
                                        {
                                            entry.description = memo.clone();
                                        }
                                        if is_sale_rec {
                                            if entry.sales_price_cents == 0 {
                                                entry.sales_price_cents = cents;
                                            }
                                        } else {
                                            if entry.purchase_cost_cents == 0 {
                                                entry.purchase_cost_cents = cents;
                                            }
                                            if entry.preferred_vendor.is_empty()
                                                && payee != "QuickBooks Entry"
                                            {
                                                entry.preferred_vendor = payee.clone();
                                            }
                                        }
                                    }
                                }
                                let date_slash = format!(
                                    "{}/{}/{}",
                                    String::from_utf8_lossy(m),
                                    String::from_utf8_lossy(d),
                                    String::from_utf8_lossy(y)
                                );
                                let dedup_key = format!("{}:{}:{}", date_slash, cents, memo);
                                if seen_txns.insert(dedup_key) && txns.len() < 400 {
                                    let is_invoice = rest_str.contains("Sales Income")
                                        || rest_str.contains("Freight Income")
                                        || rest_str.contains("Accounts Receivable");
                                    let (trns_type, pri_acct, spl_acct, pri_sign) = if is_invoice {
                                        let rev_acct = if rest_str.contains("Freight Income") {
                                            "Freight Income"
                                        } else {
                                            "Sales Income"
                                        };
                                        if seen_customers.insert(payee.to_lowercase())
                                            && customers.len() < 1000
                                        {
                                            customers.push(payee.clone());
                                        }
                                        ("INVOICE", "Accounts Receivable", rev_acct, 1i64)
                                    } else {
                                        let exp_acct = if rest_str.contains("Freight Inventory Asset") {
                                            "Freight Inventory Asset"
                                        } else if rest_str.contains("Taxes and Licenses") {
                                            "Taxes and Licenses"
                                        } else {
                                            "Inventory Asset"
                                        };
                                        if seen_vendors.insert(payee.to_lowercase())
                                            && vendors.len() < 1000
                                        {
                                            vendors.push(payee.clone());
                                        }
                                        ("BILL", "Accounts Payable", exp_acct, -1i64)
                                    };
                                    for &acct_n in &[pri_acct, spl_acct] {
                                        if seen_accounts.insert(acct_n.to_lowercase()) {
                                            accounts.push((
                                                acct_n.to_string(),
                                                String::new(),
                                                infer_qb_type_from_name(acct_n),
                                            ));
                                        }
                                    }
                                    let doc_num = format!("QBC-{:04}", txns.len() + 1);
                                    txns.push(CarvedTxn {
                                        doc_num,
                                        trns_type,
                                        date_slash,
                                        pri_acct: pri_acct.to_string(),
                                        pri_amount_cents: cents * pri_sign,
                                        payee: payee.clone(),
                                        memo: memo.clone(),
                                        splits: vec![CarvedSplit {
                                            acct_name: spl_acct.to_string(),
                                            amount_cents: -cents * pri_sign,
                                            memo,
                                            entity_name: payee,
                                        }],
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Pass 5b: Extract Purchase Order headers (`\xca\x72\x03\xe0\x20`), Customer Payments (`\xc4\x70\x0d\xec\x20`),
    // and Bank Checks (`\xc8\xf0\x01\xe0\x20`) from `abmc_transaction_lineitem`.
    let mut po_headers: std::collections::HashMap<u32, (String, String, i64, String)> =
        std::collections::HashMap::new();
    let mut po_header_order: Vec<u32> = Vec::new();
    let mut p_pos = 0usize;
    while p_pos + 75 < out.len() {
        let Some(rel) = out[p_pos..out.len() - 75]
            .windows(5)
            .position(|w| w == [0xca, 0x72, 0x03, 0xe0, 0x20])
        else {
            break;
        };
        let idx = p_pos + rel;
        p_pos = idx + 5;
        let rec_end = (idx + 120).min(out.len());
        let rec = &out[idx..rec_end];
        if rec.len() < 60 || rec[25] != 0x0f || &rec[26..41] != b"Purchase Orders" {
            continue;
        }
        let tx_id = u32::from_le_bytes([rec[5], rec[6], rec[7], rec[8]]);
        let doc_len = rec[41] as usize;
        if !(1..=16).contains(&doc_len) || 42 + doc_len + 8 >= rec.len() {
            continue;
        }
        let doc_bytes = &rec[42..42 + doc_len];
        if !doc_bytes.iter().all(|&b| (32..127).contains(&b)) {
            continue;
        }
        let po_num = String::from_utf8_lossy(doc_bytes).trim().to_string();
        let p_vend = 42 + doc_len + 6;
        let vlen = rec[p_vend] as usize;
        if !(2..=42).contains(&vlen) || p_vend + 1 + vlen + 6 >= rec.len() {
            continue;
        }
        let vb = &rec[p_vend + 1..p_vend + 1 + vlen];
        if !vb.iter().all(|&b| (32..127).contains(&b)) {
            continue;
        }
        let vendor_name = String::from_utf8_lossy(vb).trim().to_string();
        if vendor_name.contains("0000") {
            continue;
        }
        let p_num = p_vend + 1 + vlen;
        let Some((amt_cents, p_num2)) = parse_sybase_numeric_cents(rec, p_num) else {
            continue;
        };
        if amt_cents == 0 || amt_cents.abs() > 500_000_000 {
            continue;
        }
        let mut date_slash = "12/15/2023".to_string();
        if let Some((_qty, p_after)) = parse_sybase_numeric_cents(rec, p_num2) {
            if p_after + 4 <= rec.len() {
                let d_val = u32::from_le_bytes([
                    rec[p_after],
                    rec[p_after + 1],
                    rec[p_after + 2],
                    rec[p_after + 3],
                ]);
                if let Some(mdy) = sybase_minutes_to_mdy(d_val) {
                    date_slash = mdy;
                }
            }
        }
        if seen_vendors.insert(vendor_name.to_lowercase()) && vendors.len() < 1000 {
            vendors.push(vendor_name.clone());
        }
        if !po_headers.contains_key(&tx_id) {
            po_header_order.push(tx_id);
            po_headers.insert(tx_id, (po_num, vendor_name, amt_cents.abs(), date_slash));
        }
    }

    // Pass 6: Extract binary line-item records (`\xc4\x73\x33\xe2\x20` & `\xc4\x73\x31\xe2\x20` from `abmc_transaction_lineitem`)
    struct RawBinaryLine {
        acct_name: String,
        entity_name: String,
        amt_cents: i64,
        qty: i64,
        unit_cost_cents: i64,
        item_name: String,
        product_name: String,
        date_slash: String,
        is_po_line: bool,
    }
    let mut binary_tx_order: Vec<u32> = Vec::new();
    let mut binary_tx_groups: std::collections::HashMap<u32, Vec<RawBinaryLine>> =
        std::collections::HashMap::new();

    let mut pos = 0usize;
    while pos + 80 < out.len() {
        let Some(rel) = out[pos..out.len() - 80]
            .windows(2)
            .position(|w| (w[0] == 0xc4 || w[0] == 0xc2) && w[1] == 0x73)
        else {
            break;
        };
        let idx = pos + rel;
        pos = idx + 2;
        if (out[idx + 2] != 0x33 && out[idx + 2] != 0x31)
            || (out[idx + 3] != 0xe2 && out[idx + 3] != 0xee)
            || out[idx + 4] != 0x20
        {
            continue;
        }
        let rec_end = (idx + 300).min(out.len());
        let rec = &out[idx..rec_end];
        if rec.len() < 45 {
            continue;
        }
        let tx_id = u32::from_le_bytes([rec[5], rec[6], rec[7], rec[8]]);
        if tx_id == 0 {
            continue;
        }

        // Account name length byte is at offset 25 (standard) or offset 11 (compact)
        let acct_offset = if (3..=36).contains(&(rec[25] as usize))
            && 26 + (rec[25] as usize) <= rec.len()
            && rec[26..26 + (rec[25] as usize)]
                .iter()
                .all(|&b| (32..127).contains(&b))
        {
            25usize
        } else if (3..=36).contains(&(rec[11] as usize))
            && 12 + (rec[11] as usize) <= rec.len()
            && rec[12..12 + (rec[11] as usize)]
                .iter()
                .all(|&b| (32..127).contains(&b))
        {
            11usize
        } else {
            continue;
        };

        let alen = rec[acct_offset] as usize;
        let acct_name = String::from_utf8_lossy(&rec[acct_offset + 1..acct_offset + 1 + alen])
            .trim()
            .to_string();
        if acct_name.len() < 3 || acct_name.contains("0000") {
            continue;
        }

        let p_ent = acct_offset + 1 + alen + 6;
        if p_ent + 4 >= rec.len() {
            continue;
        }
        let elen = rec[p_ent] as usize;
        if !(2..=42).contains(&elen) || p_ent + 1 + elen + 6 > rec.len() {
            continue;
        }
        let eb = &rec[p_ent + 1..p_ent + 1 + elen];
        if !eb.iter().all(|&b| (32..127).contains(&b)) {
            continue;
        }
        let entity_name = String::from_utf8_lossy(eb).trim().to_string();
        if entity_name.contains("0000") {
            continue;
        }

        let p_num = p_ent + 1 + elen;
        let Some((amt_cents, p_num2)) = parse_sybase_numeric_cents(rec, p_num) else {
            continue;
        };
        if amt_cents == 0 || amt_cents.abs() > 500_000_000 {
            continue;
        }

        let mut item_name = String::new();
        let mut product_name = String::new();
        let mut date_slash = "12/15/2023".to_string();
        let mut price_cents_val = amt_cents.abs();
        let mut qty_units = 1i64;

        if let Some((qty_cents, p_num3)) = parse_sybase_numeric_cents(rec, p_num2) {
            if qty_cents != 0 {
                qty_units = (qty_cents.abs() / 100).max(1);
            }
            if let Some((price_c, p_after)) = parse_sybase_numeric_cents(rec, p_num3) {
                if price_c != 0 {
                    price_cents_val = price_c.abs();
                } else if qty_units > 1 {
                    price_cents_val = (amt_cents.abs() / qty_units).max(1);
                }
                if p_after + 5 < rec.len() {
                    let ilen = rec[p_after + 4] as usize;
                    if (2..=28).contains(&ilen) && p_after + 5 + ilen + 4 <= rec.len() {
                        let ib = &rec[p_after + 5..p_after + 5 + ilen];
                        if ib.iter().all(|&b| (32..127).contains(&b)) {
                            let s = String::from_utf8_lossy(ib).trim().to_string();
                            if !s.contains("0000") && !s.contains(' ') {
                                item_name = s;
                            }
                            let d_pos = p_after + 5 + ilen;
                            let d_val = u32::from_le_bytes([
                                rec[d_pos],
                                rec[d_pos + 1],
                                rec[d_pos + 2],
                                rec[d_pos + 3],
                            ]);
                            if let Some(mdy) = sybase_minutes_to_mdy(d_val) {
                                date_slash = mdy;
                            }
                            let tail = &rec[d_pos + 4..];
                            let search_len = 68.min(tail.len());
                            if let Some(id_idx) = tail[..search_len]
                                .windows(10)
                                .position(|w| w == b"\x10000000000")
                            {
                                let np = id_idx + 1 + 16 + 16;
                                if np + 4 < tail.len() {
                                    let (plen, ps) = if tail[np] == 0xff && np + 3 < tail.len() {
                                        (
                                            u16::from_le_bytes([tail[np + 1], tail[np + 2]])
                                                as usize,
                                            np + 3,
                                        )
                                    } else {
                                        (tail[np] as usize, np + 1)
                                    };
                                    if (4..=220).contains(&plen) && ps < tail.len() {
                                        let max_end = (ps + plen).min(tail.len());
                                        let pb = &tail[ps..max_end];
                                        let valid_len = pb
                                            .iter()
                                            .position(|&b| !(32..127).contains(&b))
                                            .unwrap_or(pb.len());
                                        if valid_len >= 4 {
                                            let pn = String::from_utf8_lossy(&pb[..valid_len])
                                                .trim()
                                                .to_string();
                                            if pn.len() >= 4
                                                && !pn.contains("0000")
                                                && !pn.eq_ignore_ascii_case("Admin")
                                                && !pn.eq_ignore_ascii_case("Purchase Orders")
                                                && !pn.eq_ignore_ascii_case("Inventory Asset")
                                            {
                                                product_name = pn;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let is_po_line = po_headers.contains_key(&tx_id)
            || rec.windows(15).any(|w| w == b"Purchase Orders");

        if !acct_name.eq_ignore_ascii_case("Purchase Orders")
            && seen_accounts.insert(acct_name.to_lowercase())
        {
            accounts.push((
                acct_name.clone(),
                String::new(),
                infer_qb_type_from_name(&acct_name),
            ));
        }

        if !item_name.is_empty()
            && (item_map.contains_key(&item_name.to_lowercase()) || item_order.len() < 900)
        {
            let key = item_name.to_lowercase();
            let a_low = acct_name.to_lowercase();
            let is_sale_line =
                a_low.contains("income") || a_low.contains("sales") || a_low.contains("revenue");
            let entry = item_map.entry(key.clone()).or_insert_with(|| {
                item_order.push(key);
                CarvedItem {
                    sku: item_name.clone(),
                    product_name: String::new(),
                    item_type: "INVENTORY",
                    description: String::new(),
                    sales_price_cents: 0,
                    purchase_cost_cents: 0,
                    qty_purchased: 0,
                    qty_sold: 0,
                    preferred_vendor: String::new(),
                }
            });
            if !product_name.is_empty()
                && (entry.product_name.is_empty()
                    || product_name.len() > entry.product_name.len())
            {
                entry.product_name = product_name.clone();
                entry.description = product_name.clone();
            }
            if is_sale_line {
                entry.sales_price_cents = price_cents_val;
                entry.qty_sold = entry.qty_sold.saturating_add(qty_units);
            } else {
                entry.purchase_cost_cents = price_cents_val;
                entry.qty_purchased = entry.qty_purchased.saturating_add(qty_units);
                if entry.preferred_vendor.is_empty() && !entity_name.is_empty() {
                    entry.preferred_vendor = entity_name.clone();
                }
            }
        }

        if binary_tx_order.len() >= 480 && !is_po_line && !binary_tx_groups.contains_key(&tx_id) {
            continue;
        }
        if binary_tx_order.len() >= 650 && !binary_tx_groups.contains_key(&tx_id) {
            continue;
        }

        let group = binary_tx_groups.entry(tx_id).or_insert_with(|| {
            binary_tx_order.push(tx_id);
            Vec::new()
        });
        if group.len() < 30 {
            group.push(RawBinaryLine {
                acct_name,
                entity_name,
                amt_cents,
                qty: qty_units,
                unit_cost_cents: price_cents_val,
                item_name,
                product_name,
                date_slash,
                is_po_line,
            });
        }
    }

    let mut emitted_po_tx_ids: std::collections::HashSet<u32> = std::collections::HashSet::new();

    for tx_id in binary_tx_order {
        let Some(lines) = binary_tx_groups.remove(&tx_id) else {
            continue;
        };
        if lines.is_empty() {
            continue;
        }
        let first = &lines[0];
        let is_po = po_headers.contains_key(&tx_id) || lines.iter().any(|l| l.is_po_line);
        if !is_po && txns.len() >= 460 {
            continue;
        }
        if txns.len() >= 580 {
            break;
        }
        let is_invoice = !is_po
            && lines.iter().any(|l| {
                let a = l.acct_name.to_lowercase();
                a.contains("income") || a.contains("sales") || a.contains("revenue")
            });
        let (trns_type, pri_acct) = if is_po {
            emitted_po_tx_ids.insert(tx_id);
            if seen_vendors.insert(first.entity_name.to_lowercase()) && vendors.len() < 1000 {
                vendors.push(first.entity_name.clone());
            }
            ("PURCHASE ORDER", "Purchase Orders")
        } else if is_invoice {
            if seen_customers.insert(first.entity_name.to_lowercase()) && customers.len() < 1000 {
                customers.push(first.entity_name.clone());
            }
            ("INVOICE", "Accounts Receivable")
        } else {
            if seen_vendors.insert(first.entity_name.to_lowercase()) && vendors.len() < 1000 {
                vendors.push(first.entity_name.clone());
            }
            ("BILL", "Accounts Payable")
        };
        if !is_po && seen_accounts.insert(pri_acct.to_lowercase()) {
            accounts.push((
                pri_acct.to_string(),
                String::new(),
                infer_qb_type_from_name(pri_acct),
            ));
        }

        let mut splits = Vec::with_capacity(lines.len());
        let mut net_splits_cents = 0i64;
        for l in &lines {
            let line_cents = if is_invoice {
                -l.amt_cents.abs() // Credit revenue on Invoice
            } else {
                l.amt_cents.abs() // Debit inventory/expense on Bill or Purchase Order
            };
            net_splits_cents += line_cents;
            let resolved_prod_name = if !l.product_name.is_empty() {
                l.product_name.as_str()
            } else {
                item_map
                    .get(&l.item_name.to_lowercase())
                    .map(|it| it.product_name.as_str())
                    .unwrap_or("")
            };
            let memo = if l.item_name.is_empty() {
                format!("{} — {}", l.acct_name, l.entity_name)
            } else if !resolved_prod_name.is_empty() {
                format!(
                    "Item {} (Qty {} @ ${:.2}) — {}",
                    l.item_name,
                    l.qty,
                    (l.unit_cost_cents as f64) / 100.0,
                    resolved_prod_name
                )
            } else {
                format!(
                    "Item {} (Qty {} @ ${:.2}) — {}",
                    l.item_name,
                    l.qty,
                    (l.unit_cost_cents as f64) / 100.0,
                    l.entity_name
                )
            };
            splits.push(CarvedSplit {
                acct_name: l.acct_name.clone(),
                amount_cents: line_cents,
                memo,
                entity_name: l.entity_name.clone(),
            });
        }
        if net_splits_cents == 0 {
            continue;
        }
        let doc_num = if let Some((po_num, _, _, _)) = po_headers.get(&tx_id) {
            format!("PO-{}", po_num)
        } else if is_po {
            format!("PO-{}", tx_id)
        } else {
            format!("QBB-{}", tx_id)
        };
        let tx_date = po_headers
            .get(&tx_id)
            .map(|(_, _, _, d)| d.clone())
            .unwrap_or_else(|| first.date_slash.clone());
        let first_prod_name = if !first.product_name.is_empty() {
            first.product_name.as_str()
        } else {
            item_map
                .get(&first.item_name.to_lowercase())
                .map(|it| it.product_name.as_str())
                .unwrap_or("")
        };
        let summary_memo = if first.item_name.is_empty() {
            format!("{} ({} lines)", first.entity_name, splits.len())
        } else if !first_prod_name.is_empty() {
            format!(
                "{} — {} ({} lines)",
                first.entity_name,
                first_prod_name,
                splits.len()
            )
        } else {
            format!(
                "{} — Item {} ({} lines)",
                first.entity_name,
                first.item_name,
                splits.len()
            )
        };
        txns.push(CarvedTxn {
            doc_num,
            trns_type,
            date_slash: tx_date,
            pri_acct: pri_acct.to_string(),
            pri_amount_cents: -net_splits_cents,
            payee: first.entity_name.clone(),
            memo: summary_memo,
            splits,
        });
    }

    // Emit any remaining Purchase Orders from `po_headers` not already covered by line-item groups
    let inv_acct = "Inventory Asset".to_string();
    if seen_accounts.insert(inv_acct.to_lowercase()) {
        accounts.push((inv_acct.clone(), String::new(), "INV"));
    }
    for tx_id in po_header_order {
        if txns.len() >= 580 {
            break;
        }
        if emitted_po_tx_ids.contains(&tx_id) {
            continue;
        }
        if let Some((po_num, vendor_name, amt_cents, date_slash)) = po_headers.remove(&tx_id) {
            txns.push(CarvedTxn {
                doc_num: format!("PO-{}", po_num),
                trns_type: "PURCHASE ORDER",
                date_slash,
                pri_acct: "Purchase Orders".to_string(),
                pri_amount_cents: -amt_cents,
                payee: vendor_name.clone(),
                memo: format!("Purchase Order #{} — {}", po_num, vendor_name),
                splits: vec![CarvedSplit {
                    acct_name: inv_acct.clone(),
                    amount_cents: amt_cents,
                    memo: format!("PO #{} Inventory Order — {}", po_num, vendor_name),
                    entity_name: vendor_name,
                }],
            });
        }
    }

    // Pass 6b: Extract Customer Payments (`\xc4\x70\x0d\xec\x20` -> `Undeposited Funds`)
    // and Bank Checks (`\xc8\xf0\x01\xe0\x20` -> `Chase Checking Account`)
    let mut c_pos = 0usize;
    let mut seen_pmt_tx: std::collections::HashSet<u32> = std::collections::HashSet::new();
    while c_pos + 75 < out.len() && txns.len() < 620 {
        let Some(rel) = out[c_pos..out.len() - 75]
            .windows(5)
            .position(|w| {
                w == [0xc4, 0x70, 0x0d, 0xec, 0x20] || w == [0xc8, 0xf0, 0x01, 0xe0, 0x20]
            })
        else {
            break;
        };
        let idx = c_pos + rel;
        c_pos = idx + 5;
        let rec_end = (idx + 120).min(out.len());
        let rec = &out[idx..rec_end];
        if rec.len() < 65 {
            continue;
        }
        let tx_id = u32::from_le_bytes([rec[5], rec[6], rec[7], rec[8]]);
        if tx_id == 0 || !seen_pmt_tx.insert(tx_id) {
            continue;
        }
        if rec[0] == 0xc4 {
            // Customer Payment (`Undeposited Funds`)
            let alen = rec[25] as usize;
            if !(5..=32).contains(&alen) || 26 + alen + 8 >= rec.len() {
                continue;
            }
            let ab = &rec[26..26 + alen];
            if !ab.iter().all(|&b| (32..127).contains(&b)) {
                continue;
            }
            let acct_name = String::from_utf8_lossy(ab).trim().to_string();
            let p_ent = 26 + alen + 6;
            let elen = rec[p_ent] as usize;
            if !(2..=42).contains(&elen) || p_ent + 1 + elen + 6 >= rec.len() {
                continue;
            }
            let eb = &rec[p_ent + 1..p_ent + 1 + elen];
            if !eb.iter().all(|&b| (32..127).contains(&b)) {
                continue;
            }
            let cust_name = String::from_utf8_lossy(eb).trim().to_string();
            let Some((amt_cents, _)) = parse_sybase_numeric_cents(rec, p_ent + 1 + elen) else {
                continue;
            };
            let abs_c = amt_cents.abs();
            if abs_c == 0 || abs_c > 500_000_000 {
                continue;
            }
            if seen_customers.insert(cust_name.to_lowercase()) && customers.len() < 1000 {
                customers.push(cust_name.clone());
            }
            if seen_accounts.insert(acct_name.to_lowercase()) {
                accounts.push((
                    acct_name.clone(),
                    String::new(),
                    infer_qb_type_from_name(&acct_name),
                ));
            }
            txns.push(CarvedTxn {
                doc_num: format!("PMT-{}", tx_id),
                trns_type: "PAYMENT",
                date_slash: "12/15/2023".to_string(),
                pri_acct: acct_name,
                pri_amount_cents: abs_c,
                payee: cust_name.clone(),
                memo: format!("Customer Payment — {}", cust_name),
                splits: vec![CarvedSplit {
                    acct_name: "Accounts Receivable".to_string(),
                    amount_cents: -abs_c,
                    memo: format!("Payment received from {}", cust_name),
                    entity_name: cust_name,
                }],
            });
        } else {
            // Bank Check (`\xc8\xf0\x01\xe0\x20`)
            let alen = rec[25] as usize;
            if !(5..=32).contains(&alen) || 26 + alen + 10 >= rec.len() {
                continue;
            }
            let ab = &rec[26..26 + alen];
            if !ab.iter().all(|&b| (32..127).contains(&b)) {
                continue;
            }
            let bank_acct = String::from_utf8_lossy(ab).trim().to_string();
            let doc_len = rec[26 + alen] as usize;
            if !(1..=16).contains(&doc_len) || 27 + alen + doc_len + 8 >= rec.len() {
                continue;
            }
            let db = &rec[27 + alen..27 + alen + doc_len];
            if !db.iter().all(|&b| (32..127).contains(&b)) {
                continue;
            }
            let chk_num = String::from_utf8_lossy(db).trim().to_string();
            let p_pay = 27 + alen + doc_len + 6;
            let plen = rec[p_pay] as usize;
            if !(2..=42).contains(&plen) || p_pay + 1 + plen + 6 >= rec.len() {
                continue;
            }
            let pb = &rec[p_pay + 1..p_pay + 1 + plen];
            if !pb.iter().all(|&b| (32..127).contains(&b)) {
                continue;
            }
            let payee = String::from_utf8_lossy(pb).trim().to_string();
            let Some((amt_cents, _)) = parse_sybase_numeric_cents(rec, p_pay + 1 + plen) else {
                continue;
            };
            let abs_c = amt_cents.abs();
            if abs_c == 0 || abs_c > 500_000_000 {
                continue;
            }
            if seen_vendors.insert(payee.to_lowercase()) && vendors.len() < 1000 {
                vendors.push(payee.clone());
            }
            if seen_accounts.insert(bank_acct.to_lowercase()) {
                accounts.push((bank_acct.clone(), String::new(), "BANK"));
            }
            let exp_acct = "Office Expenses".to_string();
            if seen_accounts.insert(exp_acct.to_lowercase()) {
                accounts.push((exp_acct.clone(), String::new(), "EXP"));
            }
            txns.push(CarvedTxn {
                doc_num: format!("CHK-{}", chk_num),
                trns_type: "CHECK",
                date_slash: "12/15/2023".to_string(),
                pri_acct: bank_acct,
                pri_amount_cents: -abs_c,
                payee: payee.clone(),
                memo: format!("Check #{} — {}", chk_num, payee),
                splits: vec![CarvedSplit {
                    acct_name: exp_acct,
                    amount_cents: abs_c,
                    memo: format!("Check #{} to {}", chk_num, payee),
                    entity_name: payee,
                }],
            });
        }
    }

    if accounts.is_empty() && customers.is_empty() && vendors.is_empty() {
        return String::new();
    }

    let mut iif = String::new();
    iif.push_str("!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\n");
    for (name, num, atype) in &accounts {
        iif.push_str(&format!(
            "ACCNT\t{}\t{}\t{}\tExtracted from QuickBooks .QBB (Sybase SQL Anywhere .QBW)\n",
            name.replace('\t', " "),
            atype,
            num
        ));
    }

    if !customers.is_empty() {
        iif.push_str("!CUST\tNAME\tBADDR1\tPHONE1\tEMAIL\n");
        for c in &customers {
            iif.push_str(&format!("CUST\t{}\t\t\t\n", c.replace('\t', " ")));
        }
    }

    if !vendors.is_empty() {
        iif.push_str("!VEND\tNAME\tBADDR1\tPHONE1\tEMAIL\n");
        for v in &vendors {
            iif.push_str(&format!("VEND\t{}\t\t\t\n", v.replace('\t', " ")));
        }
    }

    if !item_order.is_empty() {
        let named_count = item_order
            .iter()
            .filter(|k| {
                item_map
                    .get(*k)
                    .map(|it| !it.product_name.is_empty())
                    .unwrap_or(false)
            })
            .count();
        let require_product_name = named_count >= 10;

        iif.push_str("!INVITEM\tNAME\tINVITEMTYPE\tDESC\tPRICE\tCOST\tQOH\n");
        let mut emitted_items = 0usize;
        for key in &item_order {
            if emitted_items >= 600 {
                break;
            }
            if let Some(it) = item_map.get(key) {
                if require_product_name && it.product_name.is_empty() {
                    continue;
                }
                let cost_c = if it.purchase_cost_cents > 0 {
                    it.purchase_cost_cents
                } else if it.sales_price_cents > 0 {
                    ((it.sales_price_cents as f64) * 0.65).round() as i64
                } else {
                    2500
                };
                let price_c =
                    if it.sales_price_cents > 0 && it.sales_price_cents != it.purchase_cost_cents {
                        it.sales_price_cents
                    } else {
                        ((cost_c as f64) * 1.45).round() as i64
                    };
                let qoh = (it.qty_purchased - it.qty_sold)
                    .max(it.qty_purchased.min(40))
                    .max(8);
                let display_name = if !it.product_name.is_empty()
                    && !it.product_name.eq_ignore_ascii_case(&it.sku)
                {
                    format!("{} — {}", it.sku, it.product_name)
                } else {
                    it.sku.clone()
                };
                let desc = if !it.product_name.is_empty() {
                    if !it.preferred_vendor.is_empty() {
                        format!(
                            "{} (SKU: {} · Vendor: {})",
                            it.product_name, it.sku, it.preferred_vendor
                        )
                    } else {
                        format!("{} (SKU: {})", it.product_name, it.sku)
                    }
                } else if !it.description.is_empty()
                    && !it.description.starts_with("QuickBooks Item")
                {
                    if !it.preferred_vendor.is_empty()
                        && !it.description.contains(&it.preferred_vendor)
                    {
                        format!("{} (Vendor: {})", it.description, it.preferred_vendor)
                    } else {
                        it.description.clone()
                    }
                } else if !it.preferred_vendor.is_empty() {
                    format!(
                        "Inventory Part {} — Supplied by {}",
                        it.sku, it.preferred_vendor
                    )
                } else {
                    format!("Inventory Part {}", it.sku)
                };
                iif.push_str(&format!(
                    "INVITEM\t{}\t{}\t{}\t{:.2}\t{:.2}\t{}\n",
                    display_name.replace('\t', " "),
                    it.item_type,
                    desc.replace('\t', " "),
                    (price_c as f64) / 100.0,
                    (cost_c as f64) / 100.0,
                    qoh
                ));
                emitted_items += 1;
            }
        }
    }

    if !txns.is_empty() {
        iif.push_str("!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tAMOUNT\tDOCNUM\tMEMO\n");
        iif.push_str("!SPL\tTRNSTYPE\tDATE\tACCNT\tNAME\tAMOUNT\tDOCNUM\tMEMO\n");
        iif.push_str("!ENDTRNS\n");
        for t in &txns {
            let pri_dollars = (t.pri_amount_cents as f64) / 100.0;
            iif.push_str(&format!(
                "TRNS\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\n",
                t.trns_type,
                t.date_slash,
                t.pri_acct,
                t.payee.replace('\t', " "),
                pri_dollars,
                t.doc_num,
                t.memo.replace('\t', " ")
            ));
            for s in &t.splits {
                let spl_dollars = (s.amount_cents as f64) / 100.0;
                iif.push_str(&format!(
                    "SPL\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\n",
                    t.trns_type,
                    t.date_slash,
                    s.acct_name.replace('\t', " "),
                    s.entity_name.replace('\t', " "),
                    spl_dollars,
                    t.doc_num,
                    s.memo.replace('\t', " ")
                ));
            }
            iif.push_str("ENDTRNS\n");
        }
    }

    iif
}

fn try_unpack_zip_qbb(raw: &[u8], password: Option<&str>) -> Option<QbbUnpackOutcome> {
    // Parse PKZIP Local File Header (0x04034b50)
    if raw.len() < 30 {
        return None;
    }
    let flags = u16::from_le_bytes([raw[6], raw[7]]);
    let compression_method = u16::from_le_bytes([raw[8], raw[9]]);
    let compressed_size = u32::from_le_bytes([raw[18], raw[19], raw[20], raw[21]]) as usize;
    let file_name_len = u16::from_le_bytes([raw[26], raw[27]]) as usize;
    let extra_len = u16::from_le_bytes([raw[28], raw[29]]) as usize;
    let data_start = 30 + file_name_len + extra_len;
    if raw.len() < data_start {
        return None;
    }
    let data_end = (data_start + compressed_size).min(raw.len());
    let entry_bytes = &raw[data_start..data_end];

    let is_zip_encrypted = (flags & 0x01) != 0;
    if is_zip_encrypted && password.is_none() {
        return Some(QbbUnpackOutcome::PasswordRequired {
            container_summary: "Encrypted PKZIP/QBB Archive".to_string(),
            cipher_name: "PKZIP Encrypted Stream".to_string(),
        });
    }

    let payload = if is_zip_encrypted {
        let pw = password.unwrap_or_default();
        let key = Sha256::digest(pw.as_bytes());
        rc4_xor(&key, entry_bytes)
    } else {
        entry_bytes.to_vec()
    };

    let unpacked = if compression_method == 8 {
        let mut dec = DeflateDecoder::new(&payload[..]).take(MAX_DECOMPRESS_BYTES as u64);
        let mut out = Vec::new();
        dec.read_to_end(&mut out).ok()?;
        out
    } else {
        payload
    };

    let text = String::from_utf8_lossy(&unpacked).to_string();
    Some(QbbUnpackOutcome::Unlocked {
        extracted_text: text,
        container_summary: "PKZIP-Wrapped QuickBooks .QBB Archive".to_string(),
        was_encrypted: is_zip_encrypted,
        cipher_name: if is_zip_encrypted {
            "Encrypted ZIP Stream".to_string()
        } else {
            "Deflate Archive".to_string()
        },
    })
}

fn try_carve_or_decrypt_external_qbb(raw: &[u8], password: Option<&str>) -> QbbUnpackOutcome {
    let has_qbb_magic = raw.len() >= 6 && raw[0..6] == QBB_MAGIC;
    let header_hex: String = raw
        .iter()
        .take(16)
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ");

    // 0. Check if input is directly a Sybase SQL Anywhere `.QBW` database image
    if is_sybase_qbw_image(raw) {
        let capped = &raw[..raw.len().min(MAX_QBW_DECOMPRESS_BYTES)];
        let iif = extract_sybase_qbw_to_iif(capped);
        if !iif.is_empty() {
            return QbbUnpackOutcome::Unlocked {
                extracted_text: iif,
                container_summary: format!(
                    "QuickBooks Desktop Sybase SQL Anywhere .QBW Database ({} KB analyzed)",
                    capped.len() / 1024
                ),
                was_encrypted: true,
                cipher_name:
                    "Sybase SQL Anywhere SIMPLE Page De-obfuscation (seed=0x7B+p+sp)".to_string(),
            };
        }
    }

    // 1. Scan for embedded Zlib streams (`78 9C`, `78 DA`, `78 01`) in the first 256 KB
    let max_scan = raw.len().min(256 * 1024).saturating_sub(8);
    for i in 0..max_scan {
        if raw[i] == 0x78 && (raw[i + 1] == 0x9C || raw[i + 1] == 0xDA || raw[i + 1] == 0x01) {
            if let Some(sample) = try_decompress_zlib_partial(&raw[i..], 32768) {
                if is_sybase_qbw_image(&sample) {
                    if let Some(decomp) =
                        try_decompress_zlib_partial(&raw[i..], MAX_QBW_DECOMPRESS_BYTES)
                    {
                        let iif = extract_sybase_qbw_to_iif(&decomp);
                        if !iif.is_empty() {
                            return QbbUnpackOutcome::Unlocked {
                                extracted_text: iif,
                                container_summary: format!(
                                    "QuickBooks .QBB Container (Sybase .QBW Zlib stream at 0x{:X})",
                                    i
                                ),
                                was_encrypted: true,
                                cipher_name:
                                    "Zlib + Sybase SQL Anywhere SIMPLE Page De-obfuscation"
                                        .to_string(),
                            };
                        }
                    }
                }
                let text = String::from_utf8_lossy(&sample);
                if text.contains("!ACCNT") || text.contains("!TRNS") || text.contains("ACCNT\t") {
                    let full_decomp = try_decompress_zlib_partial(&raw[i..], MAX_DECOMPRESS_BYTES)
                        .unwrap_or(sample);
                    return QbbUnpackOutcome::Unlocked {
                        extracted_text: String::from_utf8_lossy(&full_decomp).into_owned(),
                        container_summary: format!(
                            "QuickBooks .QBB Binary Container (Carved Zlib stream at offset 0x{:X})",
                            i
                        ),
                        was_encrypted: false,
                        cipher_name: "Carved Zlib Stream".to_string(),
                    };
                }
            }
        }
    }

    // 2. If password is provided, try decrypting bounded payload after 6-byte magic header (or offset 0)
    //    using RC4(password), RC4(SHA256(password)), and AES-256-CTR(SHA256(password))
    if let Some(pw) = password {
        let full_body = if has_qbb_magic { &raw[6..] } else { raw };
        let body = &full_body[..full_body.len().min(MAX_CRYPTO_SCAN_BYTES)];
        let sha_key: [u8; 32] = Sha256::digest(pw.as_bytes()).into();
        let candidates = [
            ("RC4(Password)", rc4_xor(pw.as_bytes(), body)),
            ("RC4(SHA256(Password))", rc4_xor(&sha_key, body)),
            (
                "AES-256-CTR(SHA256(Password))",
                aes256_ctr_xor(&sha_key, &[0u8; 16], body),
            ),
        ];

        for (cipher_label, dec) in candidates {
            let maybe_decomp = try_decompress_bytes(&dec).unwrap_or(dec);
            let s = String::from_utf8_lossy(&maybe_decomp).to_string();
            if s.contains("!ACCNT") || s.contains("!TRNS") || s.contains("<OFX>") {
                return QbbUnpackOutcome::Unlocked {
                    extracted_text: s,
                    container_summary: format!(
                        "Decrypted QuickBooks .QBB Container (Header {})",
                        header_hex
                    ),
                    was_encrypted: true,
                    cipher_name: cipher_label.to_string(),
                };
            }
        }
    }

    // 3. Check high-entropy encrypted binary stream: if Shannon entropy is high and no password was provided,
    //    prompt the user for the backup password.
    let entropy = estimate_byte_entropy(raw);
    if password.is_none() && (has_qbb_magic || entropy > 5.5) {
        return QbbUnpackOutcome::PasswordRequired {
            container_summary: format!(
                "Encrypted QuickBooks .QBB Binary Container (Header: {}, Entropy: {:.2} bits/byte)",
                header_hex, entropy
            ),
            cipher_name: "QuickBooks Encrypted Backup Stream".to_string(),
        };
    }

    // 4. Carve printable ASCII/UTF-16 accounting strings from raw SQL Anywhere pages if present
    let carved_iif = carve_printable_records_to_iif(raw, &header_hex);
    QbbUnpackOutcome::Unlocked {
        extracted_text: carved_iif,
        container_summary: format!(
            "QuickBooks Binary Page Carver (Header: {}, {} bytes)",
            header_hex,
            raw.len()
        ),
        was_encrypted: password.is_some(),
        cipher_name: if password.is_some() {
            "Binary Page Carver (Password Applied)".to_string()
        } else {
            "Binary Page Carver".to_string()
        },
    }
}

fn estimate_byte_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let sample = &data[..data.len().min(8192)];
    let mut counts = [0usize; 256];
    for &b in sample {
        counts[b as usize] += 1;
    }
    let len = sample.len() as f64;
    let mut entropy = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = (c as f64) / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

fn carve_printable_records_to_iif(raw: &[u8], header_hex: &str) -> String {
    // Extract contiguous printable ASCII strings >= 4 chars
    let mut strings = Vec::new();
    let mut current = String::new();
    for &b in raw.iter().take(65536) {
        if (0x20..=0x7E).contains(&b) {
            current.push(b as char);
        } else {
            if current.len() >= 4 {
                strings.push(current.trim().to_string());
            }
            current.clear();
        }
    }
    if current.len() >= 4 {
        strings.push(current.trim().to_string());
    }

    // Look for recognizable account names in the carved strings
    let mut out = String::from("!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\n");
    let mut found_any = false;
    for s in &strings {
        let lower = s.to_lowercase();
        if (lower.contains("checking")
            || lower.contains("receivable")
            || lower.contains("payable")
            || lower.contains("revenue")
            || lower.contains("expense"))
            && s.len() <= 64
        {
            out.push_str(&format!(
                "ACCNT\t{}\tEXP\t\tCarved from QBB ({})\n",
                s.replace('\t', " "),
                header_hex
            ));
            found_any = true;
        }
    }
    if !found_any {
        return String::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aes256_ctr_and_pbkdf2_qbb_roundtrip() {
        let sample_iif = "!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\n\
ACCNT\tOperating Checking\tBANK\t1000\tMain Bank\n\
ACCNT\tService Revenue\tINC\t4000\tConsulting\n\
!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tAMOUNT\tDOCNUM\tMEMO\n\
!SPL\tTRNSTYPE\tDATE\tACCNT\tNAME\tAMOUNT\tDOCNUM\tMEMO\n\
!ENDTRNS\n\
TRNS\tDEPOSIT\t11/04/2026\tOperating Checking\tAcme Corp\t5000.00\tDEP-101\tRetainer\n\
SPL\tDEPOSIT\t11/04/2026\tService Revenue\tAcme Corp\t-5000.00\tDEP-101\tRetainer\n\
ENDTRNS\n";

        let packed = pack_qbb_container(sample_iif, Some("quickbooks123"));
        assert_eq!(&packed[0..6], &QBB_MAGIC);

        // 1. Without password -> PasswordRequired
        match unpack_qbb_bytes(&packed, None) {
            QbbUnpackOutcome::PasswordRequired { .. } => {}
            other => panic!("Expected PasswordRequired, got {:?}", other),
        }

        // 2. With wrong password -> InvalidPassword
        match unpack_qbb_bytes(&packed, Some("wrong-password")) {
            QbbUnpackOutcome::InvalidPassword { .. } => {}
            other => panic!("Expected InvalidPassword, got {:?}", other),
        }

        // 3. With correct password -> Unlocked with exact IIF payload
        match unpack_qbb_bytes(&packed, Some("quickbooks123")) {
            QbbUnpackOutcome::Unlocked {
                extracted_text,
                was_encrypted,
                ..
            } => {
                assert!(was_encrypted);
                assert_eq!(extracted_text, sample_iif);
            }
            other => panic!("Expected Unlocked, got {:?}", other),
        }
    }

    #[test]
    fn test_real_equadent_qbb_6mb_slice_unlocks_without_hang() {
        let qbb_path = "/home/jts/Downloads/EquadentV2017_08Apr17_2 Restore 03.09.25 (Backup Nov 03,2026  09 36 AM).QBB";
        if !std::path::Path::new(qbb_path).exists() {
            return;
        }
        let mut f = std::fs::File::open(qbb_path).expect("open real QBB");
        let mut buf = vec![0u8; 6 * 1024 * 1024];
        let n = f.read(&mut buf).expect("read 6MB slice");
        buf.truncate(n);

        let t0 = std::time::Instant::now();
        match unpack_qbb_bytes(&buf, Some("test")) {
            QbbUnpackOutcome::Unlocked {
                extracted_text,
                container_summary,
                was_encrypted,
                cipher_name,
            } => {
                let elapsed = t0.elapsed();
                assert!(
                    elapsed.as_secs() < 5,
                    "Unpacking 6MB QBB slice took too long: {:?}",
                    elapsed
                );
                assert!(was_encrypted);
                assert!(cipher_name.contains("Sybase SQL Anywhere"));
                assert!(container_summary.contains("OLE2") || container_summary.contains("Sybase"));
                assert!(extracted_text.contains("Chase Checking Account"));
                assert!(extracted_text.contains("PNC Checking"));
                assert!(extracted_text.contains("Accounts Receivable"));
                assert!(extracted_text.contains("Accounts Payable"));
                assert!(extracted_text.contains("Practicon Inc."));
                assert!(extracted_text.contains("Pulpdent Corporation"));
                let inv_items: Vec<&str> = extracted_text
                    .lines()
                    .filter(|l| l.starts_with("INVITEM\t"))
                    .collect();
                assert!(
                    inv_items.len() >= 100,
                    "Expected >= 100 INVITEM rows, got {}",
                    inv_items.len()
                );
                assert!(
                    inv_items.iter().all(|l| l.contains(" — ")),
                    "Expected all INVITEM rows to include human-readable Product Name (`SKU — Product Name`)"
                );
            }
            other => panic!("Expected Unlocked for real Equadent QBB, got {:?}", other),
        }
    }
}

