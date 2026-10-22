/// macOS' default temporary directory can traverse /var -> /private/var.
/// Create fixtures at the physical parent; the engine must still reject links.
pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    let parent = std::env::temp_dir();
    #[cfg(unix)]
    let parent = parent.canonicalize()?;
    // Keep Windows' ordinary path form: canonicalize produces a verbatim
    // device path there, which the regular-file image provider also rejects.
    tempfile::Builder::new().tempdir_in(parent)
}
