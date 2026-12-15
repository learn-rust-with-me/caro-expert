#!/usr/bin/env python3
"""Synthetic tooling tests only; never substitute for historical profiling."""
import pathlib
import runpy
import tempfile
import unittest

V=runpy.run_path(str(pathlib.Path(__file__).with_name("verify-p0068.py")))
class Checks(unittest.TestCase):
    def test_leaf_and_context(self):
        self.assertEqual(V["leaf_bucket"]("p0068_profile::traced::Position::rescore+0x3"),"rescore_line")
        self.assertEqual(V["leaf_bucket"]("[unknown]"),"other_unresolved")
        self.assertEqual(V["context"](["x::Position::play","x::Search::quiescence","x::Search::negamax"]),"qsearch")
        self.assertEqual(V["context"](["x::ProofSearch::attack"]),"tactical_combined")
    def test_exclusive_window(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp)
            (root/"sample499-full.stacks.txt").write_text(
                " 1.000000000: 100 cpu-clock:u:\n"
                "    123 x::Position::rescore (inlined)\n"
                "    456 x::Search::quiescence+0x1 (/tmp/symbol.bin)\n\n"
                " 2.000000000: 200 cpu-clock:u:\n"
                "    123 x::Position::rescore+0x1 (/tmp/symbol.bin)\n"
                " 3.000000000: 300 cpu-clock:u:\n"
                "    999 [unknown] ([unknown])\n")
            data={(0,0,"B"):{"mono_start_ns":"1000000000","mono_end_ns":"2000000000"},
                  (1,0,"B"):{"mono_start_ns":"3000000000","mono_end_ns":"4000000000"}}
            s=V["attribute"](root,"sample499","full",data)
            self.assertEqual(s["counts"],{"qsearch/rescore_line":1,"context_unresolved/other_unresolved":1})
            self.assertEqual(s["outside_count"],1)
            self.assertEqual(s["outside_weight"],200)
    def test_overhead(self):
        a={"a_wall":100,"b_wall":105,"a_cpu":100,"b_cpu":105,"case_wall_ratios":[1.05],"case_cpu_ratios":[1.05]}
        self.assertEqual(V["combine"]([a]*8)["gate"],"PASS")
        b=dict(a,b_wall=111)
        self.assertEqual(V["combine"]([a]*7+[b])["gate"],"FAIL")
    def test_no_attribution_from_small_samples(self):
        a=dict(counts={"qsearch/play_undo":100},weights={"qsearch/play_undo":100},outside_count=0,outside_weight=0)
        self.assertEqual(V["attribution_summary"]([a]*8)["gate"],"NOT_ESTABLISHED")
if __name__=="__main__":
    unittest.main()
