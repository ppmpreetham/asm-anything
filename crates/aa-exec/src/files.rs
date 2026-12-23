use std::path::Path;

use miette::{IntoDiagnostic, Result};

pub fn write_if_changed(path: &Path, text: &str) -> Result<()> {
    if std::fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(());
    }
    std::fs::write(path, text).into_diagnostic()
}
