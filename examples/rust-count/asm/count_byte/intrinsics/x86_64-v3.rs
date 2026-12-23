use core::arch::x86_64::{__m256i, _mm256_add_epi64, _mm256_cmpeq_epi8, _mm256_loadu_si256, _mm256_sad_epu8, _mm256_set1_epi8, _mm256_setzero_si256, _mm256_storeu_si256, _mm256_sub_epi8};

#[unsafe(no_mangle)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,fma,lzcnt,popcnt")]
pub unsafe extern "sysv64" fn aa_count_byte_x86_64_v3_intr(buf: *const u8, buf_len: usize, needle: u8) -> usize {
    let bytes = if buf_len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(buf, buf_len) } };
    let n = _mm256_set1_epi8(i8::from_ne_bytes([needle]));
    let zero = _mm256_setzero_si256();
    let mut chunks = bytes.chunks_exact(32);
    let mut total = zero;
    let mut pending = 0;
    let mut acc = zero;
    for chunk in chunks.by_ref() {
        let v = unsafe { _mm256_loadu_si256(chunk.as_ptr().cast::<__m256i>()) };
        acc = _mm256_sub_epi8(acc, _mm256_cmpeq_epi8(v, n));
        pending += 1;
        if pending == 255 {
            total = _mm256_add_epi64(total, _mm256_sad_epu8(acc, zero));
            acc = zero;
            pending = 0;
        }
    }
    total = _mm256_add_epi64(total, _mm256_sad_epu8(acc, zero));
    let mut lanes = [0u64; 4];
    unsafe { _mm256_storeu_si256(lanes.as_mut_ptr().cast::<__m256i>(), total) };
    let vector: u64 = lanes.iter().sum();
    usize::try_from(vector).unwrap_or(0) + chunks.remainder().iter().filter(|&&b| b == needle).count()
}
