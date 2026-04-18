mod data;

const BLOCK_SIZE: usize = 32;
pub const SECONDARY_FLAG: u16 = 0x8000;
pub const INVALID: u16 = 0xFFFF;

pub struct Tables {
    pub encode_15: Box<[u16; 32768]>,
    pub encode_7: Box<[u16; 128]>,
    pub decode: Box<[u16; 65536]>,
}

fn build_repertoire(
    block_starts: &str,
    encode: &mut [u16],
    decode: &mut [u16; 65536],
    secondary: bool,
) {
    for (block_idx, ch) in block_starts.chars().enumerate() {
        let base_cp = ch as u16;
        let base_z = (block_idx * BLOCK_SIZE) as u16;
        for offset in 0..BLOCK_SIZE as u16 {
            let cp = base_cp + offset;
            let z = base_z + offset;
            encode[z as usize] = cp;
            decode[cp as usize] = if secondary { z | SECONDARY_FLAG } else { z };
        }
    }
}

pub fn init() -> Tables {
    let mut encode_15 = Box::new([0u16; 32768]);
    let mut encode_7 = Box::new([0u16; 128]);
    let mut decode = Box::new([INVALID; 65536]);

    build_repertoire(data::BLOCK_START_0, &mut encode_15[..], &mut decode, false);
    build_repertoire(data::BLOCK_START_1, &mut encode_7[..], &mut decode, true);

    Tables {
        encode_15,
        encode_7,
        decode,
    }
}
