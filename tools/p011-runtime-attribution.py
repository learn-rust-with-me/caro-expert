#!/usr/bin/env python3
"""Same-host exact-binary P011 attribution; never an acceptance or physical UAT run."""
import argparse
import bisect
import collections
import ctypes as C
import hashlib
import importlib.util
import itertools
import json
import math
import os
from pathlib import Path
import random
import struct
import subprocess
import time
import zipfile
import numpy as np
from PIL import Image
from Xlib import X, XK, display
from Xlib.ext import xtest
from p011_grid import grid_box, board_pixels, cyan_trace_pixels

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(path))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m

v = load("visual", "p011-visual.py")
PINS = {
  "original": {
    "kind": "original",
    "id": 16858296275,
    "zip_sha256": "5c3b89f54c70d0d6eb7ffaff5dc76ab8646e6fc25e6d5d0107b9418dac3fc568",
    "binary_sha256": "9076c35a6dd1a23b60e25b131297bc6489b22aaa217f8004dd1f5b3a97b1222a",
    "manifest_entries_verified": 5
  },
  "overdraw": {
    "kind": "overdraw",
    "id": 16908862557,
    "zip_sha256": "a438d1036a9af99d8fd997d77bff1ce2abe100fe86bca35efd810b6a45928128",
    "binary_sha256": "85617123854442f06d86c6143ba4ea3add29b0d67aa32891a8974772215d74d2"
  },
  "cache": {
    "id": 16942741842,
    "zip_sha256": "438c94fbb196eadbb48757f212213aa6d0dd0631c845a06c4266351c70825d91",
    "binary_sha256": "b93b663ac92782f1bc779b5c51660100f8416c102a35963751fc4712b41a02af"
  }
}
NAMES = ("original", "overdraw", "cache")
ORDERS = list(itertools.permutations(NAMES))
PROFILE_ORDERS = [("original","overdraw","cache"), ("overdraw","cache","original"),
                  ("cache","original","overdraw")]
VISUAL_HEADS = {"overdraw": ("50f920f701f82294e3370e7f5b1280b3ed642394","49600104523","1"),
                "cache": ("86d826b936044ae9a616fb95e70b6d62a3a0c33d","49671696480","1")}
W,H = 1408,1056
UNAVAILABLE = {"damage_region_actual":"UNAVAILABLE: no renderer damage counter in pinned executable",
               "cache_hits_misses":"UNAVAILABLE: no hit/miss counter in pinned executable",
               "cache_invalidation_duration":"UNAVAILABLE: no timed cache counter in pinned executable",
               "clip_mask_exact_duration":"UNAVAILABLE: IP observations are not duration",
               "mark_raster_exact_duration":"UNAVAILABLE: IP observations are not duration"}
# Reserve two adjacent empty cells and an adjacent occupied pair. A coloring
# based on (r+2*c)%4 has no monochromatic 5 on any Gomoku axis.
EMPTY = [(7,7),(7,8)]
def side(p):
    return "x" if (p[0]+2*p[1])%4 < 2 else "o"
def fixture():
    rng=random.Random(20261216)
    cells=[(r,c) for r in range(15) for c in range(15) if (r,c) not in EMPTY]
    xs=[p for p in cells if side(p)=="x"]
    os_=[p for p in cells if side(p)=="o"]
    rng.shuffle(xs);rng.shuffle(os_)
    # (0,0) and (0,1) are a known adjacent occupied pair of opposite sides.
    xs.remove((0,0));os_.remove((0,1))
    xs.insert(0,(0,0));os_.insert(0,(0,1))
    return [p for pair in zip(xs[:36],os_[:36]) for p in pair]
def require(ok, msg):
    if not ok: raise RuntimeError(msg)
def digest_bytes(x): return hashlib.sha256(x).hexdigest()
def digest(path): return digest_bytes(Path(path).read_bytes())
def write_json(path,data):
    path.write_text(json.dumps(data,indent=2,sort_keys=True,allow_nan=False)+"\n")
def verify_fixture():
    seq=fixture()
    require(len(seq)==len(set(seq))==72 and not set(seq)&set(EMPTY),"invalid fixture coverage")
    seen={}
    for i,p in enumerate(seq):
        s="x" if i%2==0 else "o"
        require(side(p)==s,"invalid turn")
        seen[p]=s
        for dr,dc in ((1,0),(0,1),(1,1),(1,-1)):
            for r,c in seen:
                require(not all(seen.get((r+k*dr,c+k*dc))==s for k in range(5)),
                        "fixture terminal before target density")
    require(all(sum(order[i]==name for order in ORDERS)==2 for i in range(3) for name in NAMES),
            "unbalanced timing schedule")
    require(all(sum(order[i]==name for order in PROFILE_ORDERS)==1 for i in range(3) for name in NAMES),
            "unbalanced profiling schedule")
def binaries(archives,out):
    out.mkdir(parents=True,exist_ok=True); paths={}; records={}
    for name in NAMES:
        pin=PINS[name]; path=archives/(name+".zip")
        require(digest(path)==pin["zip_sha256"],name+" archive digest")
        with zipfile.ZipFile(path) as z:
            require(len(z.namelist())==len(set(z.namelist())) and z.testzip() is None,name+" ZIP integrity")
            if name=="original":
                p=load("p009","p009-operator.py")
                platform,meta,files=p.verified_package(path)
                require(platform=="linux-x64","wrong original platform")
                data=files[meta["binary"]]
            else:
                report=json.loads(z.read("report.json"))
                require((report["head"],report["run"],report["attempt"])==VISUAL_HEADS[name],name+" exact source identity")
                require(report["status"]=="TECHNICAL_OBSERVATION_COMPLETE",name+" observation status")
                data=z.read("candidate-linux-x64")
        require(digest_bytes(data)==pin["binary_sha256"],name+" binary digest")
        require(data[:6]==b"\x7fELF\x02\x01" and struct.unpack_from("<H",data,18)[0]==62,name+" ELF64 x86-64")
        p=out/name;p.write_bytes(data);p.chmod(0o755);paths[name]=p
        records[name]={**pin,"archive_size":path.stat().st_size,"binary_size":len(data),"verified":"PASS"}
    return paths,records

def snap_sched(pid):
    # schedstat measures scheduled CPU time and runqueue wait, not wall latency.
    p=Path("/proc")/str(pid)/"task"/str(pid)
    result={}
    try:
        a=list(map(int,(p/"schedstat").read_text().split()))
        require(len(a)==3,"schedstat fields")
        result["schedstat"]={"runtime_ns":a[0],"runqueue_wait_ns":a[1],"timeslices":a[2]}
    except (OSError,ValueError,RuntimeError) as e: result["schedstat_unavailable"]=str(e)
    try:
        for line in (p/"status").read_text().splitlines():
            key,sep,value=line.partition(":")
            if key in ("voluntary_ctxt_switches","nonvoluntary_ctxt_switches"):
                result[key]=int(value.strip())
    except (OSError,ValueError) as e: result["status_unavailable"]=str(e)
    return result
def sched_delta(a,b):
    d={}
    if "schedstat" in a and "schedstat" in b:
        d["schedstat"]={k:b["schedstat"][k]-a["schedstat"][k] for k in a["schedstat"]}
        require(all(x>=0 for x in d["schedstat"].values()),"nonmonotonic schedstat")
    for k in ("voluntary_ctxt_switches","nonvoluntary_ctxt_switches"):
        if k in a and k in b: d[k]=b[k]-a[k]
    if not d: d["status"]="UNAVAILABLE"
    return d
def pixel_delta(a,b):
    require(a.shape==b.shape,"frame shape mismatch")
    ys,xs=np.where(np.any(a!=b,axis=2))
    return {"changed_pixels":int(len(xs)),"bbox":None if not len(xs) else
            [int(xs.min()),int(ys.min()),int(xs.max()+1),int(ys.max()+1)]}

# Parent-only Linux x86-64 ptrace. Each raw sample is preserved with the
# original IP and ELF address; neither interrupted wall time nor sample
# counts are treated as CPU time. This runs ONLY in fresh profile processes.
class Regs(C.Structure):
    _fields_=[(s,C.c_ulonglong) for s in
        "r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax rip cs eflags rsp ss fs_base gs_base ds es fs gs".split()]
lib=C.CDLL(None,use_errno=True)
lib.ptrace.restype=C.c_long
lib.ptrace.argtypes=[C.c_uint,C.c_int,C.c_void_p,C.c_void_p]
def ptrace(req,pid,addr=0,data=0):
    if lib.ptrace(req,pid,addr,data)==-1:
        e=C.get_errno();raise OSError(e,os.strerror(e))
class Sampler:
    def __init__(self,pid,binary):
        self.pid=pid; self.binary=binary.resolve(); self.attached=False
        self.stopped=False; self.symbols=[]; self.maps=[]; self.load_delta=None
        self.samples=[]; self.error=None
        try:
            elf=binary.read_bytes()
            phoff=struct.unpack_from("<Q",elf,32)[0]
            ents,num=struct.unpack_from("<HH",elf,54)
            segments=[struct.unpack_from("<IIQQQQQQ",elf,phoff+i*ents) for i in range(num)]
            executable=[p for p in segments if p[0]==1 and p[1]&1]
            require(len(executable)==1,"expected one executable PT_LOAD")
            self.load_delta=executable[0][3]-executable[0][2]
            raw=subprocess.check_output(["nm","-n","-S","--defined-only","-C",str(binary)],text=True,errors="replace")
            for line in raw.splitlines():
                a=line.split(maxsplit=3)
                if len(a)==4 and a[2].lower()=="t":
                    try:self.symbols.append((int(a[0],16),int(a[1],16),a[3]))
                    except ValueError:continue
            self.symbols.sort();self.starts=[x[0] for x in self.symbols]
            for line in Path("/proc/%d/maps"%pid).read_text().splitlines():
                a=line.split(maxsplit=5)
                if "x" not in a[1]:continue
                start,end=map(lambda x:int(x,16),a[0].split("-"))
                self.maps.append((start,end,int(a[2],16),a[5] if len(a)>5 else a[0]))
            ptrace(0x4206,pid);self.attached=True
        except (OSError,RuntimeError,subprocess.SubprocessError,ValueError,struct.error) as e:
            self.error=str(e)
    def stop(self):
        ptrace(0x4207,self.pid)
        _,status=os.waitpid(self.pid,0x40000000)
        require(os.WIFSTOPPED(status),"tracee did not stop")
        self.stopped=True
    def resolve(self,ip):
        for start,end,offset,name in self.maps:
            if start<=ip<end:
                if name==str(self.binary):
                    addr=ip-start+offset+self.load_delta
                    j=bisect.bisect_right(self.starts,addr)-1
                    sym=self.symbols[j][2] if j>=0 and addr<self.symbols[j][0]+self.symbols[j][1] else "UNRESOLVED"
                    return {"ip":ip,"elf_address":addr,"symbol":sym,"mapping":Path(name).name}
                return {"ip":ip,"elf_address":None,"symbol":"UNRESOLVED","mapping":Path(name).name}
        return {"ip":ip,"elf_address":None,"symbol":"UNRESOLVED","mapping":"UNMAPPED"}
    def sample(self,stage,event):
        if not self.attached or self.error:return
        try:
            self.stop();regs=Regs()
            try:ptrace(12,self.pid,0,C.byref(regs));ip=int(regs.rip)
            finally:ptrace(7,self.pid);self.stopped=False
            self.samples.append({"stage":stage,"event":event,"monotonic_ns":time.monotonic_ns(),**self.resolve(ip)})
        except (OSError,RuntimeError) as e:self.error=str(e)
    def close(self):
        if not self.attached:return
        try:
            if not self.stopped:self.stop()
            ptrace(17,self.pid);self.attached=False;self.stopped=False
        except (OSError,RuntimeError) as e:self.error=str(e)
    def evidence(self):
        return {"status":"COMPLETE" if len(self.samples)==480 and not self.error else "UNAVAILABLE_OR_PARTIAL",
                "mappings":[[a,b,off,Path(path).name] for a,b,off,path in self.maps],
                "error":self.error,"symbol_count":len(self.symbols),"elf_load_delta":self.load_delta,
                "raw":self.samples}

def observe_leave(read,active,initial,timeout=5.0):
    # Wait only while the complete active frame is still on screen. Stop
    # at the FIRST change, even if it contains a single residual pixel.
    deadline=time.monotonic()+timeout
    current=initial;polls=1
    while np.array_equal(current,active) and time.monotonic()<deadline:
        time.sleep(.01);current=read();polls+=1
    return current,polls

def leave_regression():
    before=np.zeros((4,4,3),dtype=np.uint8)
    active=before.copy();active[1:3,1:3]=255
    residue=before.copy();residue[1,1,0]=1
    for first in (before,residue):
        frame,reads=observe_leave(iter([active,first,before]).__next__,active,active)
        require(reads==3 and np.array_equal(frame,first),"first changed frame skipped")
    frame,reads=observe_leave(lambda:before,active,active,timeout=0)
    require(reads==1 and not np.array_equal(frame,before),"stuck hover accepted")
    frame,reads=observe_leave(lambda:before,active,residue)
    require(reads==1 and pixel_delta(before,frame)["changed_pixels"]==1,"residual hidden")

def field_state(img, name):
    # Same pinned field, extended 12 px left to include the entire digit.
    # In the archived crops the final placeholder "8" spans columns 8..15
    # (original) or 12..19 (Neon), away from both caret positions.
    require(img.shape==(24,152,3),"wrong field ROI")
    left=20 if name=="original" else 24
    ink=np.any(img!=img[:,100:101],axis=2).any(axis=0)
    tail=int(ink[left:left+8].sum())
    if tail>=5:return "empty"
    if tail==0 and ink[4:left].sum()>=3:return "typed"
    return "unknown"

def observe_field(read,name,target,timeout=5.0):
    # One key only. Keep the original dwell, then bound the observation
    # window independently of the profiler. Never convert this to latency.
    deadline=time.monotonic()+timeout
    polls=0
    while True:
        frame=read();polls+=1
        if field_state(frame,name)==target or time.monotonic()>=deadline:
            return frame,polls
        time.sleep(.01)

def field_regression():
    for name in NAMES:
        left=20 if name=="original" else 24
        blank=np.zeros((24,152,3),dtype=np.uint8)
        empty=blank.copy();empty[5:16,left:left+8]=1
        caret=empty.copy();caret[:,5]=1
        typed=blank.copy();typed[5:16,8:14]=1
        require(field_state(blank,name)=="unknown","blank accepted as typed")
        for target,frames in (("typed",[empty,caret,typed]),("empty",[typed,typed,empty])):
            result,polls=observe_field(iter(frames).__next__,name,target)
            require(polls==3 and np.array_equal(result,frames[-1]),"stale frame or caret accepted")
        result,polls=observe_field(lambda:caret,name,"typed",timeout=0)
        require(polls==1 and field_state(result,name)!="typed","missing key accepted")
    sampler=Sampler.__new__(Sampler)
    sampler.samples=[{}]*479;sampler.error=None;sampler.symbols=[];sampler.maps=[];sampler.load_delta=0
    require(sampler.evidence()["status"]=="UNAVAILABLE_OR_PARTIAL","partial trace marked complete")

class Session:
    def __init__(self,conn,binary,name,out):
        self.conn=conn;self.root=conn.screen().root;self.out=out;self.name=name
        self.pal=v.PALETTES["baseline" if name=="original" else "candidate"]
        self.proc=None;self.stdout=None;self.stderr=None
        self.out.mkdir(parents=True,exist_ok=True)
        self.binary=binary
        self.sampler=None
        self.placed=[]
        self.rng=random.Random(314159)
    def __enter__(self):
        before={w.id for w in self.root.query_tree().children}
        env={**os.environ,"WINIT_UNIX_BACKEND":"x11","WINIT_X11_SCALE_FACTOR":"1"};env.pop("WAYLAND_DISPLAY",None)
        self.stdout=(self.out/"stdout.txt").open("wb");self.stderr=(self.out/"stderr.txt").open("wb")
        self.proc=subprocess.Popen([str(self.binary.resolve())],env=env,stdout=self.stdout,stderr=self.stderr)
        try:
            def find():
                require(self.proc.poll() is None,"app exited before window mapped")
                return next((w for w in self.root.query_tree().children if w.id not in before and
                             w.get_geometry().width>=500 and w.get_attributes().map_state==X.IsViewable),None)
            self.win=v.wait_for(find,"attribution mapped window",20)
            self.win.configure(x=20,y=20,width=W,height=H);self.conn.sync()
            # Xvfb without a window manager does not guarantee keyboard focus.
            self.win.set_input_focus(X.RevertToParent,X.CurrentTime);self.conn.sync()
            v.wait_for(lambda:(self.win.get_geometry().width,self.win.get_geometry().height)==(W,H),"resize")
            self.away();time.sleep(.35)
            self.grid=v.wait_for(lambda:grid_box(v.pixels(self.win),self.pal["grid"]),"grid detection")
            # Coordinates are pinned to the actual 1408x1056 archived layouts.
            # Selection is validated by the first two legal turns and all cell colors.
            self.click(1220,325 if self.name=="original" else 340)
            self.click(1220,416 if self.name=="original" else 452)
            self.away();time.sleep(.25)
            self.require_board([])
            self.mode_capture=self.capture("mode-empty")
            return self
        except BaseException:
            self.__exit__(None,None,None);raise
    def __exit__(self,*args):
        if self.sampler:self.sampler.close()
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:self.proc.kill();self.proc.wait()
        if self.stdout:self.stdout.close()
        if self.stderr:self.stderr.close()
    def move(self,x,y):
        o=self.root.translate_coords(self.win,0,0)
        xtest.fake_input(self.conn,X.MotionNotify,x=o.x+x,y=o.y+y);self.conn.sync()
    def away(self):self.move(W-3,H-3)
    def press(self):
        xtest.fake_input(self.conn,X.ButtonPress,detail=1);self.conn.sync()
        xtest.fake_input(self.conn,X.ButtonRelease,detail=1);self.conn.sync()
    def click(self,x,y):
        self.move(x,y);time.sleep(.04)
        xtest.fake_input(self.conn,X.ButtonPress,detail=1);self.conn.sync();time.sleep(.02)
        xtest.fake_input(self.conn,X.ButtonRelease,detail=1);self.conn.sync();time.sleep(.12)
    def key(self,key):
        code=self.conn.keysym_to_keycode(XK.string_to_keysym(key))
        require(code>0,"key unavailable")
        xtest.fake_input(self.conn,X.KeyPress,detail=code);xtest.fake_input(self.conn,X.KeyRelease,detail=code);self.conn.sync()
    def pix(self,box=None):return v.pixels(self.win,box)
    def patch(self,p):return self.pix(v.region(self.grid,*p))
    def has(self,p,s):return v.matches(self.patch(p),self.pal[s])
    def require_board(self,seq):
        img=self.pix(); observed={}
        for r,c in itertools.product(range(15),repeat=2):
            x,y,w,h=v.region(self.grid,r,c);patch=img[y:y+h,x:x+w]
            for s in ("x","o"):
                if v.matches(patch,self.pal[s]):
                    require((r,c) not in observed,"both colors in one cell");observed[(r,c)]=s
        require(observed=={p:"x" if i%2==0 else "o" for i,p in enumerate(seq)},
                "unexpected position/turn; wrong mode or drawing defect")
    def capture(self,label):
        p=self.out/(label+".png");Image.fromarray(self.pix()).save(p)
        return {"file":p.name,"sha256":digest(p),"size":[W,H]}
    def observe(self,stage,event):
        if not self.sampler:return
        for _ in range(4):
            time.sleep(.001+self.rng.random()*.003)
            self.sampler.sample(stage,event)
    def place(self,p,stage,event):
        s="x" if len(self.placed)%2==0 else "o"
        require(not any(self.has(p,k) for k in ("x","o")),"preoccupied move")
        self.move(*v.center(self.grid,*p));time.sleep(.035)
        t=time.perf_counter_ns();self.press();self.observe(stage,event)
        v.wait_for(lambda:self.has(p,s),"visible two-player mark",5)
        elapsed=(time.perf_counter_ns()-t)/1e6
        self.placed.append(p);self.away();time.sleep(.05)
        # In timing mode only, record input-to-visible ROI latency.
        return round(elapsed,4) if self.sampler is None else None
    def hover(self,stage,points):
        self.away();time.sleep(.12);before=self.pix()
        roi=board_pixels(before,self.grid).copy()
        samples=[]
        for i in range(12):
            p=points[i%2];initial=self.patch(p)
            t=time.perf_counter_ns();self.move(*v.center(self.grid,*p));self.observe(stage,i)
            if stage!="occupied_hover":
                v.wait_for(lambda:not np.array_equal(self.patch(p),initial),"hover visible",5)
                if self.sampler is None:samples.append(round((time.perf_counter_ns()-t)/1e6,4))
            else:time.sleep(.05)
        time.sleep(.12);active=self.pix()
        self.away();time.sleep(.12);after=self.pix()
        initial=board_pixels(after,self.grid).copy()
        active_roi=board_pixels(active,self.grid)
        reads=1
        if stage!="occupied_hover":
            def read():
                nonlocal after
                after=self.pix()
                return board_pixels(after,self.grid)
            board_after,reads=observe_leave(read,active_roi,initial)
        else:board_after=initial
        restore=pixel_delta(roi,board_after)
        for name,img in (("before",roi),("after",board_after),("active",active_roi),("at-120ms",initial)):
            path=self.out/(stage+"-"+name+".png");Image.fromarray(img).save(path)
        # The frozen original reference is not subject to the candidate-only
        # strict gate in the accepted 120-sample protocol. Preserve its actual
        # differences, including known adjacent-hover AA residue, as diagnostics.
        leave={"reads":reads,"at_120ms_delta":pixel_delta(roi,initial),
               "initial_file":{"file":stage+"-at-120ms.png","sha256":digest(self.out/(stage+"-at-120ms.png"))},
               "restoration":restore}
        write_json(self.out/(stage+"-leave.json"),leave)
        if stage!="occupied_hover":
            require(not np.array_equal(roi,active_roi),stage+" hover missing")
            require(not np.array_equal(board_after,active_roi),stage+" hover did not exit")
        strict_required=self.name!="original"
        if strict_required:
            require(restore["changed_pixels"]==0,stage+" strict board restoration failed")
        self.require_board(self.placed)
        if stage=="occupied_hover":
            require(pixel_delta(roi,board_pixels(active,self.grid))["changed_pixels"]==0,
                    "occupied hover changed board")
        return {"events":12,"leave":leave,"latency_ms":samples,"changed_frame":pixel_delta(before,active),
                "changed_board":pixel_delta(roi,board_pixels(active,self.grid)),
                "active_file":{"file":stage+"-active.png","sha256":digest(self.out/(stage+"-active.png"))},
                "restoration":restore,"strict_required":strict_required,
                "restoration_status":"EXACT" if restore["changed_pixels"]==0 else "REFERENCE_DIFFERENCE_OBSERVED",
                "restoration_files":[{"file":stage+"-"+k+".png","sha256":digest(self.out/(stage+"-"+k+".png"))}
                                     for k in ("before","after")]}
    def panel(self):
        x,y=(1210,395) if self.name=="original" else (1180,426)
        self.win.set_input_focus(X.RevertToParent,X.CurrentTime);self.conn.sync()
        self.click(x,y);time.sleep(.15);before=self.pix()
        roi=board_pixels(before,self.grid).copy()
        field=(x-97,y-12,152,24);edits=[]
        def save(i,side,img):
            path=self.out/("panel-%02d-%s.png"%(i,side))
            Image.fromarray(img).save(path)
            return {"file":path.name,"sha256":digest(path),"size":[152,24]}
        for i in range(12):
            key,prior,target=("1","empty","typed") if i%2==0 else ("BackSpace","typed","empty")
            b=self.pix(field)
            event={"index":i,"key":key,"before":save(i,"before",b)}
            edits.append(event)
            write_json(self.out/"panel-events.json",edits)
            require(field_state(b,self.name)==prior,"unexpected coordinate state before event %d"%i)
            self.key(key);self.observe("panel_edit",i)
            time.sleep(.12)
            a,polls=observe_field(lambda:self.pix(field),self.name,target)
            event.update(after=save(i,"after",a),polls=polls,delta=pixel_delta(b,a),
                         observed=field_state(a,self.name))
            write_json(self.out/"panel-events.json",edits)
            require(event["observed"]==target and event["delta"]["changed_pixels"]>0,
                    "coordinate event %d (%s) did not reach %s after %d reads"%(i,key,target,polls))
        after=self.pix();board_after=board_pixels(after,self.grid)
        boards=[]
        for label,img in (("before",roi),("after",board_after)):
            path=self.out/("panel-board-"+label+".png")
            Image.fromarray(img).save(path)
            boards.append({"file":path.name,"sha256":digest(path)})
        require(np.array_equal(roi,board_after),"panel edit changed board")
        self.require_board(self.placed)
        return {"events":12,"edits":edits,"changed_frame":pixel_delta(before,after),
                "board_changed_pixels":0,"board_files":boards,"latency_status":"NOT_MEASURED: caret and bounded polling"}
    def stage(self,label,action):
        start=snap_sched(self.proc.pid);t=time.monotonic_ns()
        r=action();end=snap_sched(self.proc.pid)
        r.update({"stage":label,"wall_window_ns":time.monotonic_ns()-t,
                  "sched_before":start,"sched_after":end,"sched_delta":sched_delta(start,end)})
        return r

def dense_lane(conn,binary,name,out,profile):
    record={"name":name,"binary_sha256":digest(binary),"mode":"intrusive" if profile else "untraced",
            "stages":[],"captures":[],"status":"INCOMPLETE"}
    seq=fixture();s=None
    try:
        with Session(conn,binary,name,out) as s:
            record["mode_capture"]=s.mode_capture
            if profile:s.sampler=Sampler(s.proc.pid,binary)
            def stage(label,fn):
                r=s.stage(label,fn);record["stages"].append(r);write_json(out/"lane.json",record)
            stage("empty_hover",lambda:s.hover("empty_hover",EMPTY))
            def moves(label,seq_):
                timings=[s.place(p,label,i) for i,p in enumerate(seq_)]
                s.require_board(s.placed)
                return {"events":len(seq_),"positions":[list(p) for p in seq_],
                        "latency_ms":[x for x in timings if x is not None],"stone_count_after":len(s.placed)}
            # No engine in this lane; verify exact occupied positions, not just totals.
            stage("populate_64",lambda:moves("populate_64",seq[:64]))
            record["captures"].append(s.capture("dense-64"))
            stage("dense_empty_hover",lambda:s.hover("dense_empty_hover",EMPTY))
            stage("occupied_hover",lambda:s.hover("occupied_hover",[(0,0),(0,1)]))
            stage("dense_moves",lambda:moves("dense_moves",seq[64:]))
            record["captures"].append(s.capture("dense-72"))
            stage("panel_edit",s.panel)
            record["status"]="OBSERVATION_COMPLETE"
    except Exception as e:
        record["error"]=repr(e);raise
    finally:
        # Session.__exit__ detaches first. Preserve even a failing stage's samples.
        if s is not None and s.sampler:record["profile"]=s.sampler.evidence()
        write_json(out/"lane.json",record)
    return record

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--archives",type=Path);p.add_argument("--out",type=Path)
    p.add_argument("--self-test",action="store_true")
    args=p.parse_args();verify_fixture()
    if args.self_test:
        require(pixel_delta(np.zeros((2,2,3),dtype=np.uint8),np.zeros((2,2,3),dtype=np.uint8))==
                {"changed_pixels":0,"bbox":None},"zero pixel diff")
        a=np.zeros((2,3,3),dtype=np.uint8);b=a.copy();b[1,2,0]=1
        require(pixel_delta(a,b)=={"changed_pixels":1,"bbox":[2,1,3,2]},"pixel diff bounds")
        leave_regression();field_regression()
        print("fixture, schedule, first changed hover frame, field transition and partial trace regression PASS");return
    require(args.archives is not None and args.out is not None,"archives and out required")
    out=args.out;out.mkdir(parents=True,exist_ok=True)
    report={"schema":3,"head":os.environ.get("GITHUB_SHA"),"run":os.environ.get("GITHUB_RUN_ID"),
            "attempt":os.environ.get("GITHUB_RUN_ATTEMPT"),"scope":"DIAGNOSTIC_ONLY",
            "physical_uat":"NOT_RUN","performance_acceptance":"NOT_RUN","status":"INCOMPLETE",
            "timing_schedule":ORDERS,"dense_schedule":PROFILE_ORDERS,"profile_schedule":PROFILE_ORDERS,
            "unavailable":UNAVAILABLE,"fixture":[list(p) for p in fixture()],
            "first_move":[],"dense":[],"profile":[]}
    conn=None
    try:
        paths,records=binaries(args.archives,out.parent/"p011-pinned-executables")
        report["pins"]=records;conn=display.Display()
        # Real first-move Engine mode: 6 permutations x 5 positions each = 30
        # per binary. No tracing and no mixing with historical acceptance.
        for block,order in enumerate(ORDERS):
            for name in order:
                d=out/"first-move"/str(block)/name;d.mkdir(parents=True,exist_ok=True)
                print("first move",block,name,flush=True)
                label="baseline" if name=="original" else "candidate"
                lane=v.run_lane(conn,label,paths[name],d,0,v.POSITIONS[block*5:(block+1)*5],
                                [(1200,840)],strict_empty_trace=(name!="original"))
                report["first_move"].append({"block":block,"name":name,"path":str(d.relative_to(out)),**lane})
                write_json(out/"report.json",report)
        for kind,profile in (("dense",False),("profile",True)):
            for block,order in enumerate(PROFILE_ORDERS):
                for name in order:
                    d=out/kind/str(block)/name
                    print(kind,block,name,flush=True)
                    lane=dense_lane(conn,paths[name],name,d,profile)
                    report[kind].append({"block":block,"name":name,"path":str(d.relative_to(out)),
                                         "lane_sha256":digest(d/"lane.json"),"status":lane["status"],
                                         "profiler":lane.get("profile",{}).get("status","NOT_USED")})
                    write_json(out/"report.json",report)
        for name in NAMES:
            lanes=[l for l in report["first_move"] if l["name"]==name]
            require(len(lanes)==6 and sum(len(l["raw"]) for l in lanes)==30,"first move coverage")
            require([(x["row"]-1,x["col"]-1) for l in lanes for x in l["raw"]]==v.POSITIONS,
                    "position pairing mismatch")
        report["first_move_summary"]={n:v.stats([x["click_to_x11_visible_ms"] for l in report["first_move"]
                                    if l["name"]==n for x in l["raw"]]) for n in NAMES}
        report["status"]="DIAGNOSTIC_OBSERVATION_COMPLETE"
    except Exception as e:
        report["error"]=repr(e);raise
    finally:
        if conn:conn.close()
        write_json(out/"report.json",report)
        print(json.dumps({k:report[k] for k in ("status","performance_acceptance","physical_uat")}),flush=True)
if __name__=="__main__":main()
