mod lookups;
#[cfg(feature = "extension-module")]
mod python;

use std::fmt;
use std::sync::LazyLock;

const MASK_15: u128 = 0x7FFF;

static TABLES: LazyLock<lookups::Tables> = LazyLock::new(lookups::init);

#[derive(Debug)]
pub enum Error {
    UnrecognisedCharacter(char),
    SecondaryBeforeEnd(usize),
    PaddingMismatch,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnrecognisedCharacter(c) => {
                write!(f, "Unrecognised Base32768 character: {c}")
            }
            Error::SecondaryBeforeEnd(pos) => {
                write!(
                    f,
                    "Secondary character found before end of input at position {pos}"
                )
            }
            Error::PaddingMismatch => write!(f, "Padding mismatch"),
        }
    }
}

impl std::error::Error for Error {}

/// Encodes a slice of binary data into a base32768 string.
pub fn encode(data: &[u8]) -> String {
    if data.is_empty() {
        return String::new();
    }

    let tables = &*TABLES;
    let enc15 = &*tables.encode_15;
    let enc7 = &*tables.encode_7;

    let n = data.len();
    let max_chars = (n * 8).div_ceil(15) + 1;
    let mut output: Vec<u16> = Vec::with_capacity(max_chars);

    // Process 15-byte blocks (120 bits = 8 × 15-bit chars) via u128
    let mut i = 0;
    while i + 15 <= n {
        let mut buf = [0u8; 16];
        buf[1..16].copy_from_slice(&data[i..i + 15]);
        let v = u128::from_be_bytes(buf);

        output.extend_from_slice(&[
            enc15[((v >> 105) & MASK_15) as usize],
            enc15[((v >> 90) & MASK_15) as usize],
            enc15[((v >> 75) & MASK_15) as usize],
            enc15[((v >> 60) & MASK_15) as usize],
            enc15[((v >> 45) & MASK_15) as usize],
            enc15[((v >> 30) & MASK_15) as usize],
            enc15[((v >> 15) & MASK_15) as usize],
            enc15[(v & MASK_15) as usize],
        ]);
        i += 15;
    }

    // Handle remainder (1-14 bytes)
    if i < n {
        let rem = &data[i..];
        let rem_bits = rem.len() * 8;
        let mut buf = [0u8; 16];
        buf[16 - rem.len()..].copy_from_slice(rem);
        let v = u128::from_be_bytes(buf);

        let mut pos = rem_bits;
        while pos >= 15 {
            pos -= 15;
            output.push(enc15[((v >> pos) & MASK_15) as usize]);
        }

        if pos > 0 {
            let z = (v & ((1u128 << pos) - 1)) as u16;
            if pos > 7 {
                let pad = 15 - pos;
                output.push(enc15[((z << pad) | ((1u16 << pad) - 1)) as usize]);
            } else {
                let pad = 7 - pos;
                output.push(enc7[((z << pad) | ((1u16 << pad) - 1)) as usize]);
            }
        }
    }

    String::from_utf16(&output).unwrap()
}

/// Decodes a base32768 string into binary data.
pub fn decode(s: &str) -> Result<Vec<u8>, Error> {
    if s.is_empty() {
        return Ok(Vec::new());
    }

    let tables = &*TABLES;
    let dt = &*tables.decode;

    // Convert to UTF-16 code points
    let cps: Vec<u16> = s.encode_utf16().collect();
    let length = cps.len();

    // Check last char
    let last_entry = dt[*cps.last().unwrap() as usize];
    if last_entry == lookups::INVALID {
        return Err(Error::UnrecognisedCharacter(s.chars().next_back().unwrap()));
    }
    let last_is_secondary = last_entry & lookups::SECONDARY_FLAG != 0;
    let primary_end = if last_is_secondary {
        length - 1
    } else {
        length
    };

    let mut result: Vec<u8> = Vec::with_capacity(length * 2);

    // Process 8-char blocks (120 bits = 15 bytes) via u128
    let mut i = 0;
    while i + 8 <= primary_end {
        let e0 = dt[cps[i] as usize] as u128;
        let e1 = dt[cps[i + 1] as usize] as u128;
        let e2 = dt[cps[i + 2] as usize] as u128;
        let e3 = dt[cps[i + 3] as usize] as u128;
        let e4 = dt[cps[i + 4] as usize] as u128;
        let e5 = dt[cps[i + 5] as usize] as u128;
        let e6 = dt[cps[i + 6] as usize] as u128;
        let e7 = dt[cps[i + 7] as usize] as u128;

        // Batch validate: any INVALID (0xFFFF) or SECONDARY_FLAG (0x8000) set?
        let combined = (e0 | e1 | e2 | e3 | e4 | e5 | e6 | e7) as u16;
        if combined & lookups::SECONDARY_FLAG != 0 || combined == lookups::INVALID {
            report_block_error(s, &cps, dt, i)?;
        }

        let v = (e0 << 105)
            | (e1 << 90)
            | (e2 << 75)
            | (e3 << 60)
            | (e4 << 45)
            | (e5 << 30)
            | (e6 << 15)
            | e7;
        result.extend_from_slice(&v.to_be_bytes()[1..16]);
        i += 8;
    }

    // Handle remaining primary chars + optional secondary
    let mut v: u128 = 0;
    let mut remaining_bits: u32 = 0;
    while i < primary_end {
        let entry = dt[cps[i] as usize];
        if entry == lookups::INVALID {
            return Err(Error::UnrecognisedCharacter(
                char::from_u32(cps[i] as u32).unwrap_or(char::REPLACEMENT_CHARACTER),
            ));
        }
        if entry & lookups::SECONDARY_FLAG != 0 {
            return Err(Error::SecondaryBeforeEnd(i));
        }
        v = (v << 15) | entry as u128;
        remaining_bits += 15;
        i += 1;
    }

    if last_is_secondary {
        v = (v << 7) | (last_entry & 0x7F) as u128;
        remaining_bits += 7;
    }

    // Verify padding and extract final bytes
    let num_pad = remaining_bits % 8;
    let num_bytes = (remaining_bits / 8) as usize;

    if num_pad > 0 {
        let pad_mask = (1u128 << num_pad) - 1;
        if v & pad_mask != pad_mask {
            return Err(Error::PaddingMismatch);
        }
        v >>= num_pad;
    }

    if num_bytes > 0 {
        let bytes = v.to_be_bytes();
        result.extend_from_slice(&bytes[16 - num_bytes..]);
    }

    Ok(result)
}

#[cold]
fn report_block_error(
    _s: &str,
    cps: &[u16],
    dt: &[u16; 65536],
    block_start: usize,
) -> Result<(), Error> {
    for j in 0..8 {
        let pos = block_start + j;
        let entry = dt[cps[pos] as usize];
        if entry == lookups::INVALID {
            return Err(Error::UnrecognisedCharacter(
                char::from_u32(cps[pos] as u32).unwrap_or(char::REPLACEMENT_CHARACTER),
            ));
        }
        if entry & lookups::SECONDARY_FLAG != 0 {
            return Err(Error::SecondaryBeforeEnd(pos));
        }
    }
    Ok(())
}
