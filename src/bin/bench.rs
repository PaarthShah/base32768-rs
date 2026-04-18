use std::time::Instant;

fn main() {
    let pattern: Vec<u8> = (0..=255u8).collect();
    let data: Vec<u8> = pattern.iter().cycle().take(256 * 4000).copied().collect();

    // Warmup
    let encoded = base32768::encode(&data);
    let _ = base32768::decode(&encoded).unwrap();

    let iters = 200;

    // Encode
    let start = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(base32768::encode(std::hint::black_box(&data)));
    }
    let enc_us = start.elapsed().as_micros() as f64 / iters as f64;

    // Decode
    let start = Instant::now();
    for _ in 0..iters {
        std::hint::black_box(base32768::decode(std::hint::black_box(&encoded)).unwrap());
    }
    let dec_us = start.elapsed().as_micros() as f64 / iters as f64;

    println!(
        "1MB: encode={:.2}ms  decode={:.2}ms",
        enc_us / 1000.0,
        dec_us / 1000.0,
    );
}
