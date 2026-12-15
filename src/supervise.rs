use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(10);
const GRACE: Duration = Duration::from_millis(500);

pub enum Outcome {
    Completed(ExitStatus),
    Interrupted(u8),
    TimedOut,
    LeftChildren,
}

pub struct Supervisor {
    signal: Arc<AtomicUsize>,
}

impl Supervisor {
    pub fn new() -> io::Result<Self> {
        // Linux reparents orphaned grandchildren here so we can wait for them.
        if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } == -1 {
            return Err(io::Error::last_os_error());
        }
        let signal = Arc::new(AtomicUsize::new(0));
        for kind in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            signal_hook::flag::register_usize(kind, Arc::clone(&signal), kind as usize)?;
        }
        Ok(Self { signal })
    }

    pub fn run(&self, command: &mut Command, timeout: Duration) -> io::Result<Outcome> {
        let start = Instant::now();
        let mut child = command.process_group(0).spawn()?;
        let group = child.id() as libc::pid_t;
        let mut status = None;
        let mut stop: Option<(Outcome, Instant)> = None;
        let mut escalated = false;
        loop {
            if status.is_none() {
                status = child.try_wait()?;
            }
            // Preserve the Cargo exit status by waiting on it separately.
            if let Some(status) = status
                && reap_descendants()?
            {
                return Ok(stop.map_or(Outcome::Completed(status), |(outcome, _)| outcome));
            }

            if let Some((_, since)) = &stop {
                if !escalated && since.elapsed() >= GRACE {
                    signal_group(group, libc::SIGKILL)?;
                    escalated = true;
                }
            } else {
                let signal = self.signal.load(Ordering::SeqCst);
                let outcome = if signal != 0 {
                    Some(Outcome::Interrupted(128 + signal as u8))
                } else if start.elapsed() >= timeout {
                    Some(Outcome::TimedOut)
                } else if status.is_some() {
                    Some(Outcome::LeftChildren)
                } else {
                    None
                };
                if let Some(outcome) = outcome {
                    signal_group(group, libc::SIGTERM)?;
                    stop = Some((outcome, Instant::now()));
                }
            }
            thread::sleep(POLL);
        }
    }
}

fn signal_group(group: libc::pid_t, signal: libc::c_int) -> io::Result<()> {
    // A negative PID targets the process group created for this job.
    if unsafe { libc::kill(-group, signal) } == -1 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::ESRCH) {
            return Err(err);
        }
    }
    Ok(())
}

fn reap_descendants() -> io::Result<bool> {
    loop {
        match unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } {
            0 => return Ok(false),
            -1 => {
                let err = io::Error::last_os_error();
                match err.raw_os_error() {
                    Some(libc::ECHILD) => return Ok(true),
                    Some(libc::EINTR) => (),
                    _ => return Err(err),
                }
            }
            _ => (),
        }
    }
}
