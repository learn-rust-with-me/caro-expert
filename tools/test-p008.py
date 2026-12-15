#!/usr/bin/env python3
"""Verifier-only regression fixtures, never package/runtime evidence."""
import importlib.util
import io
import hashlib
import subprocess
from pathlib import Path
import struct
import tarfile
import tempfile
import unittest
import warnings
import zipfile

spec = importlib.util.spec_from_file_location("v", Path(__file__).with_name("verify-p008.py"))
v = importlib.util.module_from_spec(spec)
spec.loader.exec_module(v)

producer_spec = importlib.util.spec_from_file_location("producer", Path(__file__).with_name("p008-package.py"))
producer = importlib.util.module_from_spec(producer_spec)
producer_spec.loader.exec_module(producer)

class ArchiveTests(unittest.TestCase):
    def test_traversal_and_duplicate_zip(self):
        for names in [["../payload"], ["payload","payload"], ["nested/payload"], ["PAYLOAD"]]:
            with tempfile.TemporaryDirectory() as d:
                p = Path(d)/"bad.zip"
                with warnings.catch_warnings(), zipfile.ZipFile(p,"w") as z:
                    warnings.simplefilter("ignore", UserWarning)
                    for name in names:
                        i = zipfile.ZipInfo(name)
                        i.create_system=3
                        i.external_attr=0o100644<<16
                        z.writestr(i,b"x")
                with self.assertRaises(ValueError):
                    v.read_archive(p,{"payload"})
    def test_tar_links_rejected(self):
        for kind in [tarfile.SYMTYPE,tarfile.LNKTYPE]:
            with tempfile.TemporaryDirectory() as d:
                p=Path(d)/"bad.tar.gz"
                with tarfile.open(p,"w:gz") as t:
                    i=tarfile.TarInfo("payload")
                    i.type=kind
                    i.size=1
                    i.linkname="/tmp/untrusted"
                    t.addfile(i,io.BytesIO(b"x"))
                with self.assertRaises(ValueError):
                    v.read_archive(p,{"payload"})
    def test_zip_symlink_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"bad.zip"
            with zipfile.ZipFile(p,"w") as z:
                i=zipfile.ZipInfo("payload")
                i.create_system=3
                i.external_attr=0o120777<<16
                z.writestr(i,b"outside")
            with self.assertRaises(ValueError):
                v.read_archive(p,{"payload"})
    def test_missing_member(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"bad.zip"
            with zipfile.ZipFile(p,"w"): pass
            with self.assertRaises(ValueError):
                v.read_archive(p,{"payload"})
    def test_duplicate_json_key(self):
        with self.assertRaises(ValueError):
            v.strict_json(b'{"head":"a","head":"b"}')
    def test_sidecar_tamper_rejected_before_archive_parse(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            name="caro-iced-0.2.0-linux-x64-"+("a"*12)+".tar.gz"
            (root/name).write_bytes(b"tampered")
            (root/(name+".sha256")).write_text("0"*64+"  "+name+"\n",encoding="ascii")
            with self.assertRaisesRegex(ValueError,"digest"):
                v.verify(root,"linux-x64","a"*40,"1",1)
    def test_raw_git_bytes_not_checkout_line_endings(self):
        # Actual Git fixture, no global config or real Cargo.lock change.
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            def git(*args):
                return subprocess.check_output(["git", "-C", str(root), *args])
            git("init", "-q")
            git("config", "core.autocrlf", "true")
            attrs = root / ".gitattributes"
            attrs.write_bytes(b"Cargo.lock text eol=lf\n")
            path = root / "Cargo.lock"
            raw = b"version = 4\n\n[[package]]\nname = \"fixture\"\n"
            path.write_bytes(raw)
            git("add", ".gitattributes", "Cargo.lock")
            tree = git("write-tree").decode().strip()
            path.unlink()
            git("checkout-index", "--", "Cargo.lock")
            self.assertEqual(path.read_bytes(), raw)
            expected = hashlib.sha256(raw).hexdigest()
            self.assertEqual(producer.checkout_digests(tree, ["Cargo.lock"], root), {"Cargo.lock":expected})
            self.assertEqual(v.git_blob(tree, "Cargo.lock", root), raw)
            # A CRLF working file must NOT be silently accepted by producer.
            path.write_bytes(raw.replace(b"\n", b"\r\n"))
            self.assertEqual(v.git_blob(tree, "Cargo.lock", root), raw)
            self.assertNotEqual(v.file_sha(path), expected)
            with self.assertRaisesRegex(RuntimeError, "checkout bytes differ"):
                producer.checkout_digests(tree, ["Cargo.lock"], root)

    def test_wrong_architecture_rejected(self):
        elf=bytearray(64)
        elf[:7]=b"\x7fELF\x02\x01\x01"
        struct.pack_into("<HH",elf,16,3,183) # AArch64, not x86-64
        with self.assertRaises(ValueError):
            v.check_binary(elf,"linux-x64")
        with self.assertRaises(ValueError):
            v.check_binary(b"not a PE","windows-x64")

if __name__=="__main__":
    unittest.main()
