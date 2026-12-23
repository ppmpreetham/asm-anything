pub const ASM_DIR: &str = "asm";
pub const UNIT_FILE: &str = "unit.toml";
pub const CASES_FILE: &str = "cases.aac";
pub const GATE_FILE: &str = "gate.json";
pub const RULES_FILE: &str = "RULES.md";
pub const BEGIN_MARK: &str = "asm-anything:begin";
pub const END_MARK: &str = "asm-anything:end";
pub const DEFAULT_SPEEDUP: f64 = 1.10;
pub const DEFAULT_MAX_LEN: usize = 4096;
pub const DEFAULT_PROOF_BOUND: usize = 64;
pub const FUZZ_CASES: usize = 2_000;
pub const FUZZ_CASES_VERIFIED: usize = 20_000;
pub const LENGTH_EDGES: &[usize] = &[
    0, 1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64, 65, 95, 96, 127, 128, 129, 191, 255, 256, 257, 511,
    512, 1000, 1023, 1024, 4095, 4096,
];
pub const NO_CONTRACT: &str = "-ffp-contract=off";
pub const RUNNER_ENV: &str = "AA_RUNNER";
