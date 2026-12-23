use super::target::Abi;

pub const fn host_abi() -> Option<Abi> {
    match (std::env::consts::ARCH.as_bytes(), std::env::consts::OS.as_bytes()) {
        (b"x86_64", b"windows") => Some(Abi::SysvCoff),
        (b"x86_64", b"macos") => Some(Abi::SysvMacho),
        (b"x86_64", _) => Some(Abi::SysvElf),
        (b"aarch64", b"windows") => Some(Abi::A64Coff),
        (b"aarch64", b"macos") => Some(Abi::A64Macho),
        (b"aarch64", _) => Some(Abi::A64Elf),
        _ => None,
    }
}

pub fn exe(stem: &str) -> String {
    format!("{stem}{}", std::env::consts::EXE_SUFFIX)
}

pub const fn null_device() -> &'static str {
    if matches!(std::env::consts::OS.as_bytes(), b"windows") { "NUL" } else { "/dev/null" }
}
