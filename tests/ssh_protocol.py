"""Run the wire protocol and snapshot controls without an SSH daemon."""

import importlib.machinery
import importlib.util
import io
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "scripts/ndu-build-ssh"
loader = importlib.machinery.SourceFileLoader("transport", str(SCRIPT))
spec = importlib.util.spec_from_loader(loader.name, loader)
transport = importlib.util.module_from_spec(spec)
loader.exec_module(transport)


def payload(name, kind=tarfile.REGTYPE):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as stream:
        entry = tarfile.TarInfo(name)
        entry.type = kind
        if kind == tarfile.REGTYPE:
            entry.size = 1
        else:
            entry.linkname = "../escape"
        stream.addfile(entry, io.BytesIO(b"x"))
    data.seek(0)
    return data


CREDENTIAL_NAMES = (
    "id_dsa",
    "id_ecdsa",
    "id_ecdsa_sk",
    "id_ed25519_sk",
    "id_ed25519",
    "id_rsa",
    "id_xmss",
    ".git-credentials",
)


class Protocol(unittest.TestCase):
    def test_extractor_copies_regular_files(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            transport.extract(payload("src/main.rs"), root)
            self.assertEqual((root / "src/main.rs").read_bytes(), b"x")

    def test_extractor_denies_escapes_links_and_secrets(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "source"
            root.mkdir()
            cases = [
                ("../escape", tarfile.REGTYPE),
                ("/escape", tarfile.REGTYPE),
                ("link", tarfile.SYMTYPE),
                ("link", tarfile.LNKTYPE),
                ("nested/.env", tarfile.REGTYPE),
                (".cargo/credentials.toml", tarfile.REGTYPE),
                ("target/release/bin", tarfile.REGTYPE),
            ]
            for name, kind in cases:
                with self.subTest(name=name, kind=kind), self.assertRaises(ValueError):
                    transport.extract(payload(name, kind), root)
            self.assertEqual(list(root.parent.iterdir()), [root])
            self.assertEqual(list(root.iterdir()), [])

    def test_snapshot_excludes_tracked_credentials_and_refuses_explicit_includes(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            subprocess.run(["git", "init", "--quiet", str(root)], check=True)
            (root / "Cargo.toml").write_text("[workspace]\n")
            for name in CREDENTIAL_NAMES:
                (root / name).write_text("synthetic marker\n")
            subprocess.run(["git", "-C", str(root), "add", "."], check=True)

            data = io.BytesIO()
            transport.archive(root, [], data)
            data.seek(0)
            with tarfile.open(fileobj=data) as stream:
                self.assertEqual(stream.getnames(), ["Cargo.toml"])

            untracked = root / "untracked"
            untracked.mkdir()
            for name in CREDENTIAL_NAMES:
                (untracked / name).write_text("synthetic marker\n")
                include = f"untracked/{name}"
                with self.subTest(name=include), self.assertRaisesRegex(ValueError, "excluded"):
                    transport.archive(root, [include], io.BytesIO())

    def test_worker_rejects_credential_names_before_writing(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in CREDENTIAL_NAMES:
                member = f"nested/{name}"
                with self.subTest(name=member), self.assertRaisesRegex(ValueError, "excluded"):
                    transport.extract(payload(member), root)
            self.assertEqual(list(root.iterdir()), [])

    def test_extractor_rejects_duplicates_without_overwrite(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            transport.extract(payload("entry"), root)
            with self.assertRaises(FileExistsError):
                transport.extract(payload("entry"), root)

    def test_byte_limit_and_early_eof(self):
        self.assertRaises(ValueError, transport.bytes_field, transport.LIMIT + 1, transport.LIMIT)
        self.assertRaises(ValueError, transport.transfer, io.BytesIO(b"x"), io.BytesIO(), 2)


if __name__ == "__main__":
    unittest.main()
