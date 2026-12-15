use std::fs::File;
use std::process::Command;

fn runner() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ndu-build"))
}

#[test]
fn rejects_extra_commands() {
    let out = runner().args(["check", "run"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[test]
fn contention_then_success_then_cargo_error() {
    let scratch = std::env::temp_dir().join(format!("ndu-build-test-{}", std::process::id()));
    std::fs::create_dir(&scratch).unwrap();
    let path = scratch.join("slot");
    let lock = File::create(&path).unwrap();
    lock.lock().unwrap();
    let mut worker = runner();
    worker
        .arg("test")
        .current_dir("fixtures/counter")
        .env("NDU_BUILD_LOCK", &path)
        .env("CARGO_TARGET_DIR", scratch.join("target"));
    let busy = worker.output().unwrap();
    assert_eq!(busy.status.code(), Some(75));
    assert_eq!(busy.stdout, b"{\"task\":\"test\",\"status\":\"busy\"}\n");
    drop(lock);
    let ok = worker.output().unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let summary = String::from_utf8(ok.stdout).unwrap();
    assert_eq!(summary.lines().count(), 1);
    assert!(summary.contains(r#""status":"passed""#));
    assert!(String::from_utf8_lossy(&ok.stderr).contains("counts_samples"));
    std::fs::write(scratch.join("Cargo.toml"), "[invalid").unwrap();
    let bad = worker.current_dir(&scratch).output().unwrap();
    assert_eq!(bad.status.code(), Some(101));
    assert!(String::from_utf8_lossy(&bad.stdout).contains(r#""status":"failed""#));
    std::fs::remove_dir_all(&scratch).unwrap();
}
