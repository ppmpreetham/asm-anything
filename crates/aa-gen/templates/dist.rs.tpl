#![allow(unused, clippy::all)]

{{asm}}
{{intrinsics}}
#[cfg(target_arch = "x86_64")]
type Kernel = {{kernel_x86}};
#[cfg(not(target_arch = "x86_64"))]
type Kernel = {{kernel_other}};

fn select() -> Option<Kernel> {
{{picks}}    None
}

pub fn call({{params}}) -> Option<{{ret}}> {
    static KERNEL: std::sync::OnceLock<Option<Kernel>> = std::sync::OnceLock::new();
    KERNEL.get_or_init(select).map(|kernel| unsafe { kernel({{args}}) })
}
