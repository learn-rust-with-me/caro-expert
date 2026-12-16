#!/usr/bin/env python3
"""Controlled frozen UI executable versus new UI candidate diagnostic."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
from Xlib import display

spec = importlib.util.spec_from_file_location("visual", Path(__file__).with_name("p011-visual.py"))
visual = importlib.util.module_from_spec(spec)
spec.loader.exec_module(visual)
REFERENCE_PINS = {
    "single":"56037aedbada35e0c692bb6edff2dda1babd347daad7d0619cea3be78b901c3f",
    "wrapped":"fe4005a697733809e50f7f20bd82c0a28f7d5ef51c285688555acacea6ffd27c",
    "compact":"c0e9571177d2408cf8321f68c46628953615b8ddfc95deffd86e2feb255c71d5",
    "refined":"7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b",
    "panel":"fdb098067025d86ec0e93250409b2573fae9ff9d286ae44dbd21d2777fac651d",
    "cache":"b93b663ac92782f1bc779b5c51660100f8416c102a35963751fc4712b41a02af",
    "overdraw":"85617123854442f06d86c6143ba4ea3add29b0d67aa32891a8974772215d74d2",
    "solid":"bd7240d8c1d6a8e5451b02143bd2ed5c600628d4baa23e16c5303f74e6724f3a",
    "raster":"0eb722aac2338246b1f7a81d08e26a4d4ec93e09f45c74a835cb49d9a0d1ce72",
}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--reference", type=Path, required=True)
    p.add_argument("--optimized", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--reference-kind",choices=tuple(REFERENCE_PINS),default="solid")
    a = p.parse_args()
    reference_sha=REFERENCE_PINS[a.reference_kind]
    visual.require(visual.digest(a.reference) == reference_sha, "wrong frozen reference executable")
    new_sha = visual.digest(a.optimized)
    visual.require(new_sha != reference_sha, "identical reference and optimized executable")
    a.out.mkdir(parents=True, exist_ok=True)
    conn = display.Display()
    rows = []
    report = {"schema":1, "scope":"controlled diagnostic only; original baseline acceptance is separate",
              "head":os.environ.get("GITHUB_SHA"), "run":os.environ.get("GITHUB_RUN_ID"),
              "attempt":os.environ.get("GITHUB_RUN_ATTEMPT"), "reference_kind":a.reference_kind,
              "reference_sha256":reference_sha,
              "optimized_sha256":new_sha, "lanes":rows, "status":"INCOMPLETE", "physical_uat":"NOT_RUN"}
    # Both binaries retain the candidate board palette, logical hit-testing,
    # real input and gameplay. Raster reference also requires exact restoration.
    # A/B/B/A in the same Xvfb host. Five paired positions per lane, plus discarded warmup.
    first = visual.POSITIONS[:5]
    second = visual.POSITIONS[15:20]
    schedule = [("reference",a.reference,0,first),("optimized",a.optimized,0,first),
                ("optimized",a.optimized,1,second),("reference",a.reference,1,second)]
    try:
        for label,binary,lane,positions in schedule:
            dest = a.out / label
            dest.mkdir(exist_ok=True)
            strict=(label=="optimized" or a.reference_kind in ("raster","overdraw","cache","panel","refined","compact","wrapped","single"))
            row = visual.run_lane(conn,"candidate",binary,dest,lane,positions,visual.SIZES,
                                  strict_empty_trace=strict)
            visual.require(len(row["raw"]) == 5 and row["empty_grid_checks"] == 8 and
                           row["hover_transitions"] == 3 and len(row["captures"]) == 5,
                           "ablation coverage mismatch")
            visual.require(row["strict_empty_trace_checks"]==(12 if strict else 0)
                           and row["full_hover_restore"]==strict,"strict trace coverage mismatch")
            r=row["hover_restore_evidence"]
            visual.require((r is not None and r["changed_pixels"]==r["max_channel_delta"]==0)
                           if strict else r is None,"restoration evidence mismatch")
            visual.require(row["binary_sha256"] == (reference_sha if label=="reference" else new_sha),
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
