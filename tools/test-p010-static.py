import hashlib
import io
import unittest
import zipfile
from pathlib import Path
from runpy import run_path

audit = run_path(str(Path(__file__).with_name("p010-static.py")))
scan = audit["offsets"]
unzip = audit["unzip"]


rel = run_path(str(Path(__file__).with_name("p010-static-relocations.py")))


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


objects = run_path(str(Path(__file__).with_name("p010-static-objects.py")))


class ObjectReview(unittest.TestCase):
    def test_exact_span_and_ambiguity(self):
        probe = bytes(range(128))
        classify = objects["classify"]
        self.assertEqual(classify(probe, [("x", 12, b"p" + probe, 0)]), ("UNIQUE_FULL_SPAN", 13))
        self.assertEqual(classify(probe, [("x", 0, probe * 2, 0)])[0], "AMBIGUOUS")
        self.assertEqual(classify(probe, [("x", 0, probe[:-1], 0)])[0], "NO_FULL_SPAN")
        self.assertEqual(classify(probe[:4], [("x", 0, probe, 0)])[0], "LOW_SPECIFICITY")

    def test_relocation_evidence_is_distinct_from_exact(self):
        a = bytes(range(120))
        b = a[:40] + b"move" + a[44:]
        targets = [(".text", 900, b"stub"+b, 0)]
        self.assertEqual(objects["classify"](a, targets)[0], "NO_FULL_SPAN")
        compare = objects["compare_fixed_bytes"]
        self.assertEqual(compare(a, targets, [(40, 4)]), ("UNIQUE_FIXED_BYTES", 904, 116))
        self.assertEqual(compare(a, targets, [(41, 4)])[0], "NO_FIXED_MATCH")
        self.assertEqual(compare(a, targets*2, [(40, 4)])[0], "AMBIGUOUS")
        self.assertEqual(compare(a, targets, None)[0], "UNSUPPORTED_RELOCATION")
        for invalid in [[(118,4)], [(5,4),(6,4)], [(8,8)], [(-1,4)]]:
            with self.assertRaises(ValueError):
                compare(a, targets, invalid)

    def test_nondefault_build_directory(self):
        import tempfile
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = root / "build-cache" / "custom"
            folder.mkdir(parents=True)
            event = dict(reason="build-script-executed", out_dir=str(folder),
                         linked_libs=["static=ring_core_0_17_14_", "static=ring_core_0_17_14__test"])
            (folder / "libring_core_0_17_14__test.a").write_bytes(b"!<arch>\n")
            with self.assertRaises(ValueError):
                objects["core_archive"]([event])
            lib = folder / "libring_core_0_17_14_.a"
            lib.write_bytes(b"!<arch>\n")
            self.assertFalse(list(root.glob("release/build/ring-*/out/libring_core_0_17_14*.a")))
            self.assertEqual(objects["core_archive"]([event]), lib)
            with self.assertRaises(ValueError):
                objects["core_archive"]([event, event])

    def test_directory_descriptors_do_not_include_functions(self):
        sample = "Entry 4 0000000000000000 00000000 Security Directory\n71f5a4 575 GetCurrentDirectoryW"
        self.assertEqual(audit["pe_directories"](sample), [sample.splitlines()[0]])

    def test_truncation_and_wrong_architecture(self):
        with self.assertRaises(ValueError):
            objects["chunk"](b"sample", 1, 6)
        with self.assertRaises(ValueError):
            list(objects["coff"](bytes(100), False))
        with self.assertRaises(ValueError):
            list(objects["elf"](bytes(100), False))

    def test_prior_fiat_regression(self):
        import json
        ref = Path(__file__).resolve().parents[1] / "docs/evidence/p0104d/native.json"
        data = json.loads(ref.read_bytes())
        objects["accepted_native"](data)
        data["fiat"][0]["byte_equal"] = False
        self.assertEqual(len(data["fiat"]), 2)  # Original count-only gate still passed.
        with self.assertRaises(ValueError):
            objects["accepted_native"](data)

    def test_strong_binding_drift(self):
        import json
        ref = Path(__file__).resolve().parents[1] / "docs/evidence/p0104d/native.json"
        data = json.loads(ref.read_bytes())
        data["bindings"]["GLOBAL"].append("pidfd_getpid@GLIBC_2.39")
        with self.assertRaises(ValueError):
            objects["accepted_native"](data)


    def test_reject_platform_only_or_modified_section_list(self):
        path = Path(__file__).resolve().parents[1] / "docs/evidence/p0104e/ring-sections.csv"
        b = path.read_bytes()
        self.assertEqual(len(rel["frozen_rows"](b)), 108)
        lines = b.splitlines(keepends=True)
        reduced = b"".join([lines[0], lines[1], lines[-1]])
        self.assertEqual({r["platform"] for r in rel["read_csv"](reduced)}, {"linux-x64", "windows-x64"})
        for bad in (reduced, b.replace(b"5085440", b"5085441", 1)):
            with self.assertRaises(ValueError):
                rel["frozen_rows"](bad)

    def test_relocation_arithmetic(self):
        f = rel["destination"]
        self.assertEqual(f("windows-x64", 4, 900, -32, 8), 864)
        self.assertEqual(f("linux-x64", 2, 900, -32, -4), 872)
        self.assertEqual(f("linux-x64", 4, 900, -32, -4), 872)
        self.assertIsNone(f("linux-x64", 42, 900, 15, -4))
        with self.assertRaises(ValueError):
            f("windows-x64", 7, 900, 15, 0)

    def test_reject_changed_unmasked_bytes(self):
        body = bytes(range(160))
        mod = body[:50] + b"test" + body[54:]
        locate = rel["locate"]
        self.assertEqual(locate(body, [(321, mod)], [50]), ("HIT", 321))
        self.assertEqual(locate(body, [(321, mod)], [51]), ("MISS", None))
        for positions in ([49, 51], [157], [-1]):
            with self.assertRaises(ValueError):
                locate(body, [(321, mod)], positions)
        with self.assertRaises(ValueError):
            locate(body, [(0, mod+mod)], [50])

    def test_independent_field_verification(self):
        base = dict(platform="linux-x64", section=".text", member="f.o")
        rows = [dict(base, size="80", relocations="1", relocation_review="UNIQUE_FIXED_BYTES")]
        r = dict(base, place="999", encoded="10", addend="-4", kind="2", offset="3",
                 candidate="1013", expected="1013", outcome="SYMBOL_MATCH", region=".text",
                 block_check="UNTESTED", block_size="", block_sha256="")
        validate = rel["verify_relocations"]
        validate(rows, [r])
        for bad in ([], [r, r], [dict(r, candidate="1014")], [dict(r, expected="1020")],
                    [dict(r, offset="78")], [dict(r, expected="")]):
            with self.assertRaises(ValueError):
                validate(rows, bad)

    def test_no_silent_yank_gaps(self):
        f = audit["registry_flag"]
        for x in (None, {}, {"yanked": None}, {"yanked": "false"}, {"yanked": 0}):
            with self.assertRaises(ValueError):
                f(x)
        self.assertTrue(f({"yanked": True}))
        self.assertFalse(f({"yanked": False}))


    def test_plt_slot_requires_matching_got(self):
        from struct import pack_into
        b = bytearray(32)
        b[16:18] = b"\xff\x25"
        pack_into("<i", b, 18, 0x280-0x116)
        regions = {1: (".plt", 0x100, 0, 32, True, True)}
        line = "00000280 0000 R_X86_64_JUMP_SLOT 00000 memset@GLIBC_2.2.5 + 0"
        self.assertEqual(rel["plt_slots"](b, regions, line), {"memset": {0x110}})
        b[18] += 1
        self.assertFalse(rel["plt_slots"](b, regions, line))

    def test_pe_lookup_uses_iat_not_name_table(self):
        from struct import pack_into
        b = bytearray(1024)
        pack_into("<I", b, 60, 80)
        pack_into("<H", b, 104, 0x20b)
        pack_into("<II", b, 224, 300, 40)
        pack_into("<5I", b, 300, 400, 0, 0, 720, 500)
        pack_into("<Q", b, 400, 600)
        b[602:608] = b"memset"
        regions = {1: (".rdata", 0, 0, len(b), False, True)}
        self.assertEqual(rel["import_slots"](bytes(b), regions), {"__imp_memset": {500}})
        with self.assertRaises(ValueError):
            rel["file_at"]({**regions, 2: regions[1]}, 300, 40)

    def test_constant_bytes_are_not_address_proof(self):
        f = rel["compare_block"]
        regions = {1: (".rodata", 650, 0, 8, False, True)}
        self.assertEqual(f(b"abcdabcd", regions, 650, b"abcd")[2], "EQUAL")
        self.assertEqual(f(b"abcdabcd", regions, 654, b"abcd")[2], "EQUAL")
        self.assertEqual(f(b"abcdabcd", regions, 650, b"abce")[2], "DIFFERENT")
        self.assertEqual(f(b"abcdabcd", regions, 655, b"abcd")[2], "OUT_OF_RANGE")


unittest.main()
