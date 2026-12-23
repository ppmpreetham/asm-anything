#[macro_export]
macro_rules! snap_expand {
    ($src:expr, $abi:expr, $out:expr) => {
        insta::assert_snapshot!(
            format!("{}_{:?}", $abi, $out),
            format!("{}\n----- {} -----\n{}", $src, $abi, $crate::expand($src, $abi, "aa_k", $out).expect("expands"))
        )
    };
}

#[macro_export]
macro_rules! snap_lint {
    ($name:literal, $src:expr, $abi:expr, $target:expr) => {
        insta::assert_snapshot!(
            $name,
            format!(
                "{}\n----- {} {} -----\n{}",
                $src,
                $abi,
                $target,
                $crate::lint($src, $abi, $target).iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
            )
        )
    };
}
