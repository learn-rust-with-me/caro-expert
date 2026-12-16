import hashlib
import io
import unittest
import zipfile
from pathlib import Path
from runpy import run_path

audit = run_path(str(Path(__file__).with_name("p010-static.py")))
scan = audit["offsets"]
unzip = audit["unzip"]


class StaticReview(unittest.TestCase):
    def test_overlap(self):
        self.assertEqual(scan(b"aaaa", b"aa"), [0, 1, 2])

    def test_literal_and_complete(self):
        self.assertEqual(scan(b"\x00.*[x]\x00", b".*[x]"), [1])
        self.assertEqual(scan(b"\x00.*[x]\x00", b".*[x]\x01"), [])

    def test_empty(self):
        with self.assertRaises(ValueError):
            scan(b"", b"")

    def test_zip_crc_and_pin(self):
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as z:
            z.writestr("item", b"unique-payload")
        raw = buf.getvalue()
        self.assertEqual(unzip(raw, hashlib.sha256(raw).hexdigest()), {"item": b"unique-payload"})
        with self.assertRaises(ValueError):
            unzip(raw, "f" * 64)
        damaged = raw.replace(b"unique-payload", b"unique-payloaD")
        with self.assertRaises(zipfile.BadZipFile):
            unzip(damaged, hashlib.sha256(damaged).hexdigest())


unittest.main()
