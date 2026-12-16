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

    def test_weak_version_is_not_strong(self):
        symbols = ("  7: 0000 0 FUNC WEAK DEFAULT UND pidfd_getpid@GLIBC_2.39 (18)\n"
                   "  9: 0000 0 FUNC GLOBAL DEFAULT UND hypotf@GLIBC_2.35 (10)\n")
        groups = audit["binding_groups"](symbols)
        self.assertEqual(groups, {"WEAK": ["pidfd_getpid@GLIBC_2.39"], "GLOBAL": ["hypotf@GLIBC_2.35"]})

    def test_partial_machine_code_never_counts_as_full_match(self):
        same = audit["trial_result"](b"test", b"test")
        self.assertTrue(same["byte_equal"])
        partial = audit["trial_result"](b"\xf3\x0f\x1e\xfatest", b"test")
        self.assertFalse(partial["byte_equal"])
        self.assertTrue(partial["equal_after_endbr64"])
        with self.assertRaises(ValueError):
            audit["trial_result"](b"", b"")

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
