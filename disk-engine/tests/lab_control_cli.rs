#[cfg(feature = "recovery-lab")]
#[test]
fn malformed_fixture_commands_fail_before_context_or_file_creation() {
    let directory = tempfile::tempdir().unwrap();
    for args in [
        vec![],
        vec!["unknown", "job"],
        vec!["schedule", "job"],
        vec!["schedule-deferred", "job"],
        vec!["schedule-deferred", "job", "digest", "unexpected"],
        vec!["template", "job"],
        vec!["prepare", "job", "base", "worker", "wrong-confirmation"],
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_sysctrl-recovery-lab-control"))
            .args(args)
            .current_dir(directory.path())
            .output()
            .unwrap();
        assert!(!output.status.success());
        #[cfg(windows)]
        assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
        assert!(output.stdout.is_empty());
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }
}
