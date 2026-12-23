use std::path::Path;

use aa_core::{Contract, UnitPaths};

#[derive(Debug, Clone, Copy)]
pub struct Original<'a> {
    pub source: &'a Path,
    pub fingerprint: &'a str,
    pub rust_items: Option<&'a str>,
    pub go_package: Option<&'a str>,
}

#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub contract: &'a Contract,
    pub paths: &'a UnitPaths,
    pub root: &'a Path,
    pub original: Original<'a>,
}
