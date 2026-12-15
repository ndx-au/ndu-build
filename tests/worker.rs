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
    for task in ["check", "build", "release"] {
        let mut job = runner();
        let outcome = job
            .arg(task)
            .current_dir("fixtures/counter")
            .env("NDU_BUILD_LOCK", &path)
            .env("CARGO_TARGET_DIR", scratch.join("target"))
            .output()
            .unwrap();
        assert!(
            outcome.status.success(),
            "{task}: {}",
            String::from_utf8_lossy(&outcome.stderr)
        );
        assert!(String::from_utf8_lossy(&outcome.stdout).contains(&format!("\"task\":\"{task}\"")));
    }
    assert!(
        scratch
            .join("target/release/libcounter_fixture.rlib")
            .is_file()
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

struct Scratch(std::path::PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "ndu-build-lifecycle-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wait_for<T>(mut probe: impl FnMut() -> Option<T>) -> T {
    let start = std::time::Instant::now();
    loop {
        if let Some(result) = probe() {
            return result;
        }
        assert!(start.elapsed().as_secs() < 5, "worker probe deadline");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn cancels_and_reaps_before_unlocking() {
    exercise_stop(Some(libc::SIGINT), "cancelled", 130);
    exercise_stop(Some(libc::SIGTERM), "cancelled", 143);
    exercise_stop(Some(libc::SIGHUP), "cancelled", 129);
}

#[test]
fn times_out_and_reaps_before_unlocking() {
    exercise_stop(None, "timeout", 124);
}

fn exercise_stop(signal: Option<i32>, label: &str, code: i32) {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    let scratch = Scratch::new();
    let slot = scratch.0.join("slot");
    let marker = scratch.0.join("pid");
    let cargo = scratch.0.join("cargo");
    std::fs::write(
        &cargo,
        r#"#!/bin/sh
/bin/sh -c 'trap "" TERM; printf "%s\n" "$$" > "$1"; exec /bin/sleep 6' sh "$MARKER" &
wait
"#,
    )
    .unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut job = runner()
        .arg("check")
        .env("PATH", &scratch.0)
        .env("MARKER", &marker)
        .env("NDU_BUILD_LOCK", &slot)
        .env(
            "NDU_BUILD_TIMEOUT_SECS",
            if signal.is_some() { "4" } else { "1" },
        )
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let pid: i32 = wait_for(|| std::fs::read_to_string(&marker).ok()?.trim().parse().ok());
    let alive = || std::path::Path::new(&format!("/proc/{pid}")).exists();
    assert!(alive());
    let contender = runner()
        .arg("check")
        .env("NDU_BUILD_LOCK", &slot)
        .output()
        .unwrap();
    assert_eq!(contender.status.code(), Some(75));
    if let Some(signal) = signal {
        assert_eq!(unsafe { libc::kill(job.id() as i32, signal) }, 0);
    }

    let observation = File::open(&slot).unwrap();
    let status = wait_for(|| {
        if observation.try_lock().is_ok() {
            assert!(!alive(), "slot became available before child was reaped");
            observation.unlock().unwrap();
        }
        job.try_wait().unwrap()
    });
    assert_eq!(status.code(), Some(code));
    assert!(!alive(), "worker returned while child was alive");
    let result = job.wait_with_output().unwrap();
    let summary = String::from_utf8(result.stdout).unwrap();
    assert_eq!(summary.lines().count(), 1);
    assert!(summary.contains(&format!(r#""status":"{label}""#)));
    observation.try_lock().unwrap();
}
