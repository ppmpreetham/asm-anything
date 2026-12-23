#![allow(dead_code, unused)]

pub fn count_byte(buf: &[u8], needle: u8) -> usize {
    buf.iter().filter(|&&b| b == needle).count()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn aa_count_byte_aarch64_neon(buf: *const u8, buf_len: usize, needle: u8) -> usize {
    let buf = if buf_len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(buf, buf_len) } };
    count_byte(buf, needle)
}
