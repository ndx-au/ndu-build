"""Run the wire protocol and snapshot controls without an SSH daemon."""

import importlib.machinery
import importlib.util
import io
from pathlib import Path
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
