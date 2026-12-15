use std::env;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

mod supervise;
use supervise::{Outcome, Supervisor};

const HELP: &str = "Usage: ndu-build <check|test|build|release>\nRun Cargo --locked in the current project. Set NDU_BUILD_LOCK to an absolute worker lock path shared by all jobs. Set NDU_BUILD_TIMEOUT_SECS to a positive whole number (default 1800). Cargo output goes to stderr. A JSON summary goes to stdout.";

fn worker_lock() -> io::Result<File> {
    let path = env::var_os("NDU_BUILD_LOCK")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".ndu-build.lock")))
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::other("set an absolute NDU_BUILD_LOCK path"))?;
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
}

fn run(task: &str) -> io::Result<ExitCode> {
    let lock = worker_lock()?;
    match lock.try_lock() {
        Ok(()) => (),
        Err(TryLockError::WouldBlock) => {
            writeln!(
                io::stdout().lock(),
                r#"{{"task":"{task}","status":"busy"}}"#
            )?;
            return Ok(ExitCode::from(75));
        }
        Err(TryLockError::Error(err)) => return Err(err),
    }
    let timeout = match env::var("NDU_BUILD_TIMEOUT_SECS") {
        Ok(value) => value
            .parse::<u64>()
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs)
            .ok_or_else(|| io::Error::other("NDU_BUILD_TIMEOUT_SECS must be a positive integer"))?,
        Err(env::VarError::NotPresent) => Duration::from_secs(1800),
        Err(err) => return Err(io::Error::other(err)),
    };
    let supervisor = Supervisor::new()?;
    let mut command = Command::new("cargo");
    command
        .args([
            if task == "release" { "build" } else { task },
            "--locked",
            "--jobs",
            "1",
        ])
        .stdout(Stdio::from(io::stderr()));
    if task == "release" {
        command.arg("--release");
    }
    let start = Instant::now();
    let (result, code) = match supervisor.run(&mut command, timeout)? {
        Outcome::Completed(status) => (
            if status.success() { "passed" } else { "failed" },
            status
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .unwrap_or(1),
        ),
        Outcome::Interrupted(code) => ("cancelled", code),
        Outcome::TimedOut => ("timeout", 124),
        Outcome::LeftChildren => ("failed", 1),
    };
    let elapsed = start.elapsed().as_millis();
    writeln!(
        io::stdout().lock(),
        r#"{{"task":"{task}","status":"{result}","exit_code":{code},"elapsed_ms":{elapsed}}}"#
    )?;
    Ok(ExitCode::from(code))
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [task] if matches!(task.as_str(), "check" | "test" | "build" | "release") => run(task)
            .unwrap_or_else(|err| {
                eprintln!("ndu-build: {err}");
                ExitCode::FAILURE
            }),
        [flag] if matches!(flag.as_str(), "-h" | "--help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{HELP}");
            ExitCode::from(2)
        }
    }
}
