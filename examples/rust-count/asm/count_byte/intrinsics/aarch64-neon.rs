use core::arch::aarch64::{vaddlvq_u8, vceqq_u8, vdupq_n_u8, vld1q_u8, vsubq_u8};

#[unsafe(no_mangle)]
#[target_feature(enable = "neon")]
pub unsafe extern "C" fn aa_count_byte_aarch64_neon_intr(buf: *const u8, buf_len: usize, needle: u8) -> usize {
    let bytes = if buf_len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(buf, buf_len) } };
    let n = vdupq_n_u8(needle);
    let mut chunks = bytes.chunks_exact(16);
    let mut total = 0usize;
    let mut acc = vdupq_n_u8(0);
    let mut held = 0u32;
    for c in chunks.by_ref() {
        acc = vsubq_u8(acc, vceqq_u8(unsafe { vld1q_u8(c.as_ptr()) }, n));
        held += 1;
        if held == 255 {
            total += usize::from(vaddlvq_u8(acc));
            acc = vdupq_n_u8(0);
            held = 0;
        }
    }
    total += usize::from(vaddlvq_u8(acc));
    total + chunks.remainder().iter().filter(|&&b| b == needle).count()
}
