use std::time::Instant;

fn main() {
    let buf: Vec<u8> = (0..1u32 << 24).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let start = Instant::now();
    let total: usize = (0..50u8).map(|r| rust_count::count_byte(&buf, r)).sum();
    let secs = start.elapsed().as_secs_f64();
    println!("{total} {:.2} GB/s", 50.0 * buf.len() as f64 / secs / 1e9);
}
