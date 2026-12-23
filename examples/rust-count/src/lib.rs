pub fn count_byte(buf: &[u8], needle: u8) -> usize {
    buf.iter().filter(|&&b| b == needle).count()
}
