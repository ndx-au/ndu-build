"""End-to-end client/worker tests over dedicated loopback SSH."""

import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import time


work, script = map(Path, sys.argv[1:])
repo = work / "project"
repo.mkdir()
os.chdir(repo)


def command(*args, **kwargs):
    return subprocess.run(args, check=True, text=True, timeout=15, **kwargs)


def client(*args):
    return subprocess.run(
        [script, "submit", "fixture", *args], text=True, capture_output=True, timeout=15,
    )


def worker(*args):
    return command("sudo", "runuser", "-u", "ndubuildfixture", "--", *args,
                   stdout=subprocess.PIPE).stdout


def ready(path, expected=True, seconds=9):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        found = worker("find", str(work / "worker"), "-name", path).splitlines()
        if bool(found) == expected:
            return
        time.sleep(0.1)
    raise AssertionError(f"{path} state did not become {expected}")


def wire():
    return subprocess.Popen(
        ["ssh", "-T", "fixture", "ndu-build-ssh serve"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )


def begin_transfer(peer, size):
    peer.stdin.write(json.dumps({"version": 1, "task": "check", "bytes": size}).encode() + b"\n")
    peer.stdin.flush()


command("git", "init", "-q")
Path("Cargo.toml").write_text('[package]\nname = "sample"\nversion = "0.1.0"\nedition = "2021"\n')
Path("src").mkdir()
Path("src/main.rs").write_text('fn main() { println!("clean"); }\n')
command("cargo", "generate-lockfile", "--offline")
command("git", "add", "Cargo.toml", "Cargo.lock", "src/main.rs")
wrong_host = subprocess.run(
    [script, "submit", "wrong-host", "check"], text=True, capture_output=True, timeout=10,
)
assert wrong_host.returncode != 0 and "HOST IDENTIFICATION HAS CHANGED" in wrong_host.stderr
result = client("check")
assert result.returncode == 0, result
assert json.loads(result.stdout)["status"] == "passed"
Path("src/main.rs").write_text(
    'mod message; fn main() { println!("{}", message::TEXT); '
    'assert!(!std::path::Path::new(".env").exists()); }\n'
)
Path("src/message.rs").write_text('pub const TEXT: &str = "dirty snapshot";\n')
# Compile-time presence checks verify exclusions without copying the payloads.
Path("build.rs").write_text(
    'fn main() { for excluded in [".env", ".git", "target", "ignored.txt"] '
    '{ assert!(!std::path::Path::new(excluded).exists()); } }\n'
)
command("git", "add", "build.rs")
Path(".env").write_text("fixture-only credential\n")
Path("ignored.txt").write_text("must be excluded\n")
Path(".gitignore").write_text("ignored.txt\n")
Path("target").mkdir()
Path("target/junk").touch()
command("git", "add", "-f", ".env", "target/junk")
assert client("check").returncode != 0
assert client("check", "--include", "ignored.txt").returncode != 0
result = client("release", "--include", "src/message.rs", "--artifact", "sample",
                "--output", "sample-output")
assert result.returncode == 0, result
assert command("./sample-output", capture_output=True).stdout.strip() == "dirty snapshot"
assert client("release", "--artifact", "sample", "--output", "sample-output").returncode != 0

# An incomplete upload must leave no job directory.
with wire() as peer:
    begin_transfer(peer, 16384)
    ready("job.*")
    peer.stdin.close()
    assert peer.wait(timeout=10) != 0
ready("job.*", expected=False)

# Known-bad archive controls through the SSH worker.
for name, kind in [("../escape", tarfile.REGTYPE), ("link", tarfile.SYMTYPE)]:
    contents = io.BytesIO()
    with tarfile.open(fileobj=contents, mode="w") as archive:
        entry = tarfile.TarInfo(name)
        entry.type = kind
        entry.linkname = "../escape"
        archive.addfile(entry)
    with wire() as peer:
        begin_transfer(peer, contents.tell())
        peer.stdin.write(contents.getbuffer())
        peer.stdin.flush()
        assert peer.wait(timeout=10) != 0
    ready("job.*", expected=False)
    ready("escape", expected=False)

# Build-script behavior confirms isolation and observes worker disconnect.
Path("build.rs").write_text(
    'fn main() { std::fs::write("job-started", std::process::id().to_string()).unwrap(); '
    'std::thread::sleep(std::time::Duration::from_secs(30)); }\n'
)
with subprocess.Popen(
    [script, "submit", "fixture", "check", "--include", "src/message.rs"],
    stdout=subprocess.PIPE, stderr=subprocess.PIPE,
) as active:
    ready("job-started")
    busy = client("check", "--include", "src/message.rs")
    assert busy.returncode == 75 and json.loads(busy.stdout)["status"] == "busy", busy
    marker = worker("find", str(work / "worker"), "-name", "job-started").strip()
    pid = int(worker("cat", marker))
    active.terminate()
    assert active.wait(timeout=10) != 0
    ready("job.*", expected=False, seconds=2)
    # A SIGKILL watchdog on only the local client would fail this assertion.
    assert not Path(f"/proc/{pid}").exists()
timed = client("check", "--include", "src/message.rs")
assert timed.returncode == 124 and json.loads(timed.stdout)["status"] == "timeout", timed
ready("job.*", expected=False)
Path("build.rs").write_text("fn main() {}\n")
assert client("check", "--include", "src/message.rs").returncode == 0
print("Verified SSH host identity, snapshots, artifact, contention, interrupted uploads, "
      "archive rejection, job disconnect, timeout, and recovery.")
