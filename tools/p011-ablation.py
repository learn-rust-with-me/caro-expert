#!/usr/bin/env python3
"""Controlled frozen solid-Neon versus bounded-damage Neon diagnostic."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
from Xlib import display

spec = importlib.util.spec_from_file_location("visual", Path(__file__).with_name("p011-visual.py"))
visual = importlib.util.module_from_spec(spec)
spec.loader.exec_module(visual)
REFERENCE_SHA = "bd7240d8c1d6a8e5451b02143bd2ed5c600628d4baa23e16c5303f74e6724f3a"

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--reference", type=Path, required=True)
    p.add_argument("--optimized", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    visual.require(visual.digest(a.reference) == REFERENCE_SHA, "wrong solid-surface reference executable")
    new_sha = visual.digest(a.optimized)
    visual.require(new_sha != REFERENCE_SHA, "identical reference and optimized executable")
    a.out.mkdir(parents=True, exist_ok=True)
    conn = display.Display()
    rows = []
    report = {"schema":1, "scope":"controlled diagnostic only; original baseline acceptance is separate",
              "head":os.environ.get("GITHUB_SHA"), "run":os.environ.get("GITHUB_RUN_ID"),
              "attempt":os.environ.get("GITHUB_RUN_ATTEMPT"), "reference_sha256":REFERENCE_SHA,
              "optimized_sha256":new_sha, "lanes":rows, "status":"INCOMPLETE", "physical_uat":"NOT_RUN"}
    # Both binaries have the same candidate palette, geometry, input and gameplay.
    # A/B/B/A in the same Xvfb host. Five paired positions per lane, plus discarded warmup.
    first = visual.POSITIONS[:5]
    second = visual.POSITIONS[15:20]
    schedule = [("reference",a.reference,0,first),("optimized",a.optimized,0,first),
                ("optimized",a.optimized,1,second),("reference",a.reference,1,second)]
    try:
        for label,binary,lane,positions in schedule:
            dest = a.out / label
            dest.mkdir(exist_ok=True)
            row = visual.run_lane(conn,"candidate",binary,dest,lane,positions,visual.SIZES,
                                  strict_empty_trace=(label=="optimized"))
            visual.require(len(row["raw"]) == 5 and row["empty_grid_checks"] == 8 and
                           row["hover_transitions"] == 3 and len(row["captures"]) == 5,
                           "ablation coverage mismatch")
            visual.require(row["strict_empty_trace_checks"]==(12 if label=="optimized" else 0)
                           and row["full_hover_restore"]==(label=="optimized"),"strict trace coverage mismatch")
            r=row["hover_restore_evidence"]
            visual.require((r is not None and r["changed_pixels"]==r["max_channel_delta"]==0)
                           if label=="optimized" else r is None,"restoration evidence mismatch")
            visual.require(row["binary_sha256"] == (REFERENCE_SHA if label=="reference" else new_sha),
                           "ablation binary mismatch")
            rows.append({"label":label, **row})
        samples = {label:[s for lane in rows if lane["label"]==label for s in lane["raw"]]
                   for label in ("reference","optimized")}
        visual.require(all(len(v)==10 for v in samples.values()),"wrong sample count")
        visual.require([(x["row"],x["col"]) for x in samples["reference"]] ==
                       [(x["row"],x["col"]) for x in samples["optimized"]],"unpaired positions")
        report["summary"] = {label:visual.stats([x["click_to_x11_visible_ms"] for x in values])
                             for label,values in samples.items()}
        report["status"] = "DIAGNOSTIC_COMPLETE"
    except Exception as e:
        report["error"] = str(e)
        raise
    finally:
        (a.out/"ablation.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
        conn.close()
        print(json.dumps({k:v for k,v in report.items() if k!="lanes"},indent=2),flush=True)

if __name__ == "__main__":
    main()
