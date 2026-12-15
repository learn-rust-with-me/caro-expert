#!/usr/bin/env python3
"""Observe actual X11 framebuffer pixels; never assert physical desktop UAT."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import time

import numpy as np
from PIL import Image
from Xlib import X, display
from Xlib.ext import xtest
from p011_grid import grid_box, board_pixels, cyan_trace_pixels

BASELINE_SHA = "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a"
PALETTES = {"baseline": {"grid": (23,35,52), "x": (101,193,255), "o": (255,178,108)},
            "candidate": {"grid": (14,27,49), "x": (65,233,255), "o": (255,126,236)}}
SIZES = [(1200,840),(900,620),(1408,1056)]
POSITIONS = [(7,7),(6,6),(8,8),(6,8),(8,6),(5,7),(7,5),(9,7),(7,9),(5,5),(9,9),(5,9),(9,5),(4,7),(7,4),
             (10,7),(7,10),(4,4),(10,10),(4,10),(10,4),(3,7),(7,3),(11,7),(7,11),(3,3),(11,11),(3,11),(11,3),(7,8)]

def digest(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()

def require(ok, message):
    if not ok: raise RuntimeError(message)

def wait_for(fn, label, timeout=8.0):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        value=fn()
        if value is not None and value is not False: return value
        time.sleep(0.003)
    raise RuntimeError("timeout: "+label)

def pixels(win, box=None):
    if box is None:
        g=win.get_geometry(); box=(0,0,g.width,g.height)
    x,y,w,h=box
    image=win.get_image(x,y,w,h,X.ZPixmap,0xffffffff)
    require(image.depth==24 and len(image.data)==w*h*4,"unexpected X11 pixel format")
    return np.asarray(Image.frombytes("RGB",(w,h),image.data,"raw","BGRX"))

def center(grid, row, col):
    x,y,span=grid; c=span/15
    return (round(x+(col+0.5)*c),round(y+(row+0.5)*c))

def region(grid,row,col):
    x,y=center(grid,row,col); r=max(3,round(grid[2]/15*0.31))
    return (x-r,y-r,2*r+1,2*r+1)

def matches(img,color):
    # The hover center dot is excluded, to avoid counting it as a stone.
    h,w,_=img.shape; r=max(2,round(min(w,h)*0.14)); mask=np.all(img==color,axis=2)
    mask[h//2-r:h//2+r+1,w//2-r:w//2+r+1]=False
    return int(mask.sum())>=5

def counts(img,grid,pal):
    result={"x":0,"o":0}
    for row in range(15):
        for col in range(15):
            x,y,w,h=region(grid,row,col); patch=img[y:y+h,x:x+w]
            for side in result: result[side]+=int(matches(patch,pal[side]))
    return result

def screenshot(win,path):
    img=pixels(win); Image.fromarray(img).save(path); return img

def percentile(values,p):
    return sorted(values)[max(0,math.ceil(len(values)*p)-1)]

def stats(values):
    return {"count":len(values),"p50_ms":round(percentile(values,.5),3),
            "p95_ms":round(percentile(values,.95),3),"p99_ms":round(percentile(values,.99),3),
            "max_ms":round(max(values),3)}

def run_lane(conn, variant, binary, out, lane, positions, sizes, strict_empty_trace=False):
    pal=PALETTES[variant]; root=conn.screen().root
    before={w.id for w in root.query_tree().children}
    env={**os.environ,"WINIT_UNIX_BACKEND":"x11","WINIT_X11_SCALE_FACTOR":"1"}
    env.pop("WAYLAND_DISPLAY",None)
    prefix=out/f"{variant}-{lane}"
    raw=[]; read_ms=[]; captures=[]; win=None; strict_checks=0
    restore=None; empty_pixels=None
    with prefix.with_suffix(".stdout.txt").open("wb") as stdout,prefix.with_suffix(".stderr.txt").open("wb") as stderr:
        proc=subprocess.Popen([str(binary.resolve())],env=env,stdout=stdout,stderr=stderr)
        try:
            def find_window():
                exit_code=proc.poll()
                if exit_code is not None:
                    stderr.flush()
                    tail=prefix.with_suffix(".stderr.txt").read_text(encoding="utf-8",errors="replace")[-4000:]
                    raise RuntimeError(f"app exited before window mapped (exit {exit_code}): {tail}")
                for w in root.query_tree().children:
                    if w.id not in before:
                        g=w.get_geometry()
                        if g.width>=500 and g.height>=400 and w.get_attributes().map_state==X.IsViewable: return w
                return None
            win=wait_for(find_window,"mapped app window",20)
            def move(x,y):
                o=root.translate_coords(win,0,0)
                xtest.fake_input(conn,X.MotionNotify,x=o.x+x,y=o.y+y);conn.sync()
            def click(x,y):
                # Real button press/release with a dwell; no instantaneous
                # pointer move before the app processes the release.
                move(x,y);time.sleep(.04)
                xtest.fake_input(conn,X.ButtonPress,detail=1);conn.sync();time.sleep(.02)
                xtest.fake_input(conn,X.ButtonRelease,detail=1);conn.sync();time.sleep(.08)
            def resize(w,h):
                nonlocal strict_checks
                win.configure(x=20,y=20,width=w,height=h);conn.sync()
                wait_for(lambda: (win.get_geometry().width,win.get_geometry().height)==(w,h),"resize")
                move(w-3,h-3);time.sleep(.25)
                def clean_grid():
                    img=pixels(win)
                    box=grid_box(img,pal["grid"])
                    if box is None or (strict_empty_trace and cyan_trace_pixels(img,box)):
                        return None
                    return box
                box=wait_for(clean_grid,"square rendered grid without cyan residual")
                if strict_empty_trace: strict_checks+=1
                return box
            def capture(label,w,h,grid,extra=None):
                path=out/f"{variant}-{lane}-{label}.png"
                img=screenshot(win,path)
                if strict_empty_trace and label.endswith("-empty"):
                    require(cyan_trace_pixels(img,grid)==0,"captured empty board has cyan residual")
                entry={"size":[w,h],"grid":grid,"file":path.name,"sha256":digest(path)}
                if extra: entry.update(extra)
                captures.append(entry)
            for w,h in sizes:
                grid=resize(w,h)
                capture(f"{w}x{h}-empty",w,h,grid)
            grid=resize(*SIZES[0]); w,h=SIZES[0]
            empty_grid_checks=0
            def assert_empty_grid(label):
                nonlocal empty_grid_checks, strict_checks
                def check():
                    img=pixels(win)
                    observed=grid_box(img,pal["grid"])
                    return (observed is not None
                            and all(abs(a-b)<=1.0 for a,b in zip(observed,grid))
                            and counts(img,grid,pal)=={"x":0,"o":0}
                            and (not strict_empty_trace or cyan_trace_pixels(img,grid)==0))
                wait_for(check,label)
                empty_grid_checks+=1
                if strict_empty_trace: strict_checks+=1
            empty_pixels=board_pixels(pixels(win),grid).copy() if strict_empty_trace else None
            b0=region(grid,7,7); b1=region(grid,7,8)
            initial0=pixels(win,b0).copy(); initial1=pixels(win,b1).copy()
            move(*center(grid,7,7)); wait_for(lambda:not np.array_equal(pixels(win,b0),initial0),"hover enter")
            move(*center(grid,7,8)); wait_for(lambda:np.array_equal(pixels(win,b0),initial0) and not np.array_equal(pixels(win,b1),initial1),"adjacent hover redraw")
            move(w-3,h-3);wait_for(lambda:np.array_equal(pixels(win,b1),initial1),"hover leave")
            assert_empty_grid("full empty grid intact after hover leave")
            if strict_empty_trace:
                # Preserve exact equality. Persist real pre/post ROI snapshots
                # even when restoration fails; never synthesize success.
                before_path=out/f"{variant}-{lane}-hover-before.png"
                after_path=out/f"{variant}-{lane}-hover-after.png"
                Image.fromarray(empty_pixels).save(before_path)
                try:
                    wait_for(lambda:np.array_equal(board_pixels(pixels(win),grid),empty_pixels),
                             "whole board pixels restored after hover leave")
                finally:
                    after_pixels=board_pixels(pixels(win),grid)
                    Image.fromarray(after_pixels).save(after_path)
                    diff=np.abs(after_pixels.astype(np.int16)-empty_pixels.astype(np.int16))
                    restore={"before":before_path.name,"after":after_path.name,
                             "before_sha256":digest(before_path),"after_sha256":digest(after_path),
                             "changed_pixels":int(np.any(diff!=0,axis=2).sum()),
                             "max_channel_delta":int(diff.max())}
                require(restore["changed_pixels"]==0 and restore["max_channel_delta"]==0,
                        "full-board restoration snapshot mismatch")
            for index,(row,col) in enumerate([POSITIONS[0]]+positions):
                box=region(grid,row,col)
                require(not matches(pixels(win,box),pal["x"]),"sample begins occupied")
                move(*center(grid,row,col));time.sleep(.035)
                require(not matches(pixels(win,box),pal["x"]),"hover mistaken for X")
                t=time.perf_counter_ns();pixels(win,box);read_ms.append((time.perf_counter_ns()-t)/1e6)
                t=time.perf_counter_ns()
                xtest.fake_input(conn,X.ButtonPress,detail=1);xtest.fake_input(conn,X.ButtonRelease,detail=1);conn.sync()
                wait_for(lambda:matches(pixels(win,box),pal["x"]),"visible X",5)
                elapsed=(time.perf_counter_ns()-t)/1e6
                move(w-3,h-3)
                def reply():
                    c=counts(pixels(win),grid,pal)
                    return c if c=={"x":1,"o":1} else None
                c=wait_for(reply,"real Rust opponent visible O",12)
                if index==1: capture("played",w,h,grid,{"counts":c})
                if index>0: raw.append({"row":row+1,"col":col+1,"click_to_x11_visible_ms":round(elapsed,4)})
                click(w-66,42);move(w-3,h-3)
                assert_empty_grid("new game clears pieces and preserves exact grid colors")
            # Four real human/AI pairs cannot have a five-in-a-row yet.
            for n in range(1,5):
                img=pixels(win)
                chosen=None
                for row,col in POSITIONS:
                    x,y,rw,rh=region(grid,row,col);patch=img[y:y+rh,x:x+rw]
                    if not matches(patch,pal["x"]) and not matches(patch,pal["o"]):
                        chosen=(row,col);break
                require(chosen is not None,"no visible empty fixture cell")
                click(*center(grid,*chosen));move(w-3,h-3)
                wait_for(lambda:counts(pixels(win),grid,pal)=={"x":n,"o":n},f"real gameplay pair {n}",12)
            capture("eight-stones",w,h,grid,{"counts":{"x":4,"o":4}})
            click(w-66,42);move(w-3,h-3)
            assert_empty_grid("reset after gameplay preserves exact grid colors")
            return {"variant":variant,"lane":lane,"binary_sha256":digest(binary),"captures":captures,"hover_transitions":3,
                    "warmup_excluded":1,"empty_grid_checks":empty_grid_checks,
                    "strict_empty_trace_checks":strict_checks,"full_hover_restore":strict_empty_trace,
                    "hover_restore_evidence":restore,"raw":raw,"roi_read_overhead":stats(read_ms),"actual_physical_uat":"NOT_RUN"}
        except Exception:
            if win is not None:
                try: screenshot(win,out/f"{variant}-{lane}-failure.png")
                except Exception: pass
            (out/f"{variant}-{lane}-partial.json").write_text(json.dumps({"raw":raw,"captures":captures,
                "strict_empty_trace_checks":strict_checks,"hover_restore_evidence":restore},indent=2)+"\n")
            raise
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:proc.wait(timeout=5)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
            time.sleep(.15)

def main():
    p=argparse.ArgumentParser();p.add_argument("--baseline",type=Path,required=True)
    p.add_argument("--candidate",type=Path);p.add_argument("--out",type=Path,required=True)
    p.add_argument("--smoke",action="store_true");a=p.parse_args()
    require(digest(a.baseline)==BASELINE_SHA,"wrong accepted baseline binary")
    a.out.mkdir(parents=True,exist_ok=True); conn=display.Display();results=[]
    if a.smoke:
        schedule=[("baseline",a.baseline,0,POSITIONS[:2])]
    else:
        require(a.candidate is not None,"candidate required")
        schedule=[("baseline",a.baseline,0,POSITIONS[:15]),("candidate",a.candidate,0,POSITIONS[:15]),
                  ("candidate",a.candidate,1,POSITIONS[15:]),("baseline",a.baseline,1,POSITIONS[15:])]
    report={"schema":1,"scope":"Xvfb X11 framebuffer technical observation, not physical display/UAT",
            "head":os.environ.get("GITHUB_SHA"),"run":os.environ.get("GITHUB_RUN_ID"),
            "attempt":os.environ.get("GITHUB_RUN_ATTEMPT"),"lanes":results,"status":"INCOMPLETE",
            "physical_uat":"NOT_RUN","frame_intervals":"NOT_MEASURED",
            "measurement":"XTest input to first matching saturated mark pixels; includes polling/ROI read; no display scanout",
            "display":{"resolution":[1600,1200],"scale":1,"depth":24}}
    try:
        for v,b,l,positions in schedule:
            print("Lane",v,l,flush=True);results.append(run_lane(conn,v,b,a.out,l,positions,SIZES,strict_empty_trace=(v=="candidate")))
        summary={}
        for v in {r["variant"] for r in results}:
            values=[s["click_to_x11_visible_ms"] for r in results if r["variant"]==v for s in r["raw"]]
            summary[v]=stats(values)
        report["summary"]=summary
        if not a.smoke:
            require(set(summary)=={"baseline","candidate"} and all(s["count"]==30 for s in summary.values()),"sample count mismatch")
            b=summary["baseline"]["p95_ms"];c=summary["candidate"]["p95_ms"]
            report["performance_proxy"]="WITHIN_REVIEW_TARGET" if c<=50 and c<=max(b*1.25,b+5) else "REVIEW_REQUIRED"
        report["status"]="BASELINE_SMOKE_COMPLETE" if a.smoke else "TECHNICAL_OBSERVATION_COMPLETE"
    except Exception as exc:
        report["error"]=str(exc);raise
    finally:
        (a.out/"report.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
        conn.close();print(json.dumps({k:v for k,v in report.items() if k!="lanes"},indent=2),flush=True)

if __name__=="__main__":main()
