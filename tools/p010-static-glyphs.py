"""Pinned outline comparisons only. No rights inference or redistribution of glyph data."""
import hashlib
import math
import re
import struct
import urllib.request

def fmt(f,b,i=0):return struct.unpack_from('>'+f,b,i)
def tables(raw):
 out={}
 for j in range(fmt('H',raw,4)[0]):
  k,_,pos,n=fmt('4sIII',raw,12+16*j)
  out[k.decode()]=raw[pos:pos+n]
 return out
def outline(t,id):
 size='I' if fmt('h',t['head'],50)[0] else 'H'
 start,end=fmt(2*size,t['loca'],struct.calcsize('>'+size)*id)
 k=1 if size=='I' else 2
 b=t['glyf'][start*k:end*k]
 if not b:return []
 n,*box=fmt('hhhhh',b)
 if n<0:return ['compound',box]
 ends=fmt('H'*n,b,10)
 j=12+2*n+fmt('H',b,10+2*n)[0]
 flags=[]
 while len(flags)<=ends[-1]:
  f=b[j];j+=1
  count=1
  if f&8:count+=b[j];j+=1
  flags.extend([f]*count)
 axes=[]
 for bit in (2,4):
  pos=0;axis=[]
  for f in flags:
   if f&bit:pos+=b[j]*(1 if f&(bit*8) else -1);j+=1
   elif not f&(bit*8):pos+=fmt('h',b,j)[0];j+=2
   axis.append(pos)
  axes.append(axis)
 return [box,ends,list(zip(*axes,[x&1 for x in flags]))]
def codes(t):
 a=t['cmap']
 for i in range(fmt('H',a,2)[0]):
  p,e,m=fmt('HHI',a,4+i*8)
  if fmt('H',a,m)[0]!=4:continue
  b=a[m:];n=fmt('H',b,6)[0]//2
  for j in range(n):
   end=fmt('H',b,14+2*j)[0]
   start=fmt('H',b,16+2*n+2*j)[0]
   delta=fmt('h',b,16+4*n+2*j)[0]
   off=16+6*n+2*j;r=fmt('H',b,off)[0]
   for cp in range(start,min(end+1,65535)):
    gid=cp if not r else fmt('H',b,off+r+2*(cp-start))[0]
    yield cp,(gid+delta)%65536
  break

ICED = "3997291f318a8bc06fa522f5579836fb3feb94df"
FONT = "29d4e3ff028fc850a21b5eaafde0a83f22f59cf1"
PINS = {
    "src/svg/down-dir.svg": "ba315b0d1e5ee26ec75c4a970b710321e9cc0e3f",
    "src/svg/down-open.svg": "29ae2ed277db85fdec0502ecc7674a6ed5574233",
    "src/svg/left-open.svg": "be6aa57538261c6a94fa6149d16f7c08993c7b0e",
    "src/svg/ok.svg": "8343533f51edef14cd72f78d8f909e8c7fa18a9a",
    "src/svg/right-open.svg": "ee7831f91a5ee33ecb1c8adc2666556763f6ef5b",
    "src/svg/up-open.svg": "c41627e79f3ca1caa288ad59658066e40ac66c2e"
}
CANDIDATES = ["down-dir", "logo", "up-open", "down-open", "left-open", "right-open", "ok"]


def fetch(repo, rev, path, pin):
    url = f"https://raw.githubusercontent.com/{repo}/{rev}/{path}"
    with urllib.request.urlopen(url, timeout=45) as stream:
        raw = stream.read()
    if hashlib.sha1(b"blob %d\0" % len(raw) + raw).hexdigest() != pin:
        raise ValueError("wrong Git blob " + path)
    return raw


def svg(text):
    """Only the commands in these seven pinned foreground paths."""
    path = re.search(r'<path d="([^"]+)"', text)[1]
    tokens = re.findall(r"[a-zA-Z]|-?[0-9.]+", path)[::-1]
    here = start = prev = 0j
    contours = []
    while tokens:
        if tokens[-1].isalpha():
            cmd = tokens.pop()
        key = cmd.upper()
        origin = here if cmd.islower() else 0j
        def pair():
            return origin + complex(float(tokens.pop()), float(tokens.pop()))
        if key == 'M':
            here = start = pair()
            contours.append([])
            cmd = 'l' if cmd == 'm' else 'L'
        elif key == 'Z':
            if here != start:
                contours[-1].append((here, start))
            here = start
        else:
            if key == 'H':
                seg = (here, complex(origin.real + float(tokens.pop()), here.imag))
            elif key == 'L':
                seg = (here, pair())
            elif key == 'Q':
                seg = (here, pair(), pair())
            elif key == 'T':
                seg = (here, 2 * here - prev, pair())
            elif key == 'C':
                seg = (here, pair(), pair(), pair())
            else:
                raise ValueError(cmd)
            contours[-1].append(seg)
            here = seg[-1]
            prev = seg[-2] if key in ('Q', 'T') else here
    return contours


def contours_from_glyf(t, gid):
    _, ends, pts = outline(t, gid)
    start = 0
    result = []
    for end in ends:
        pts1 = pts[start:end+1]
        start = end + 1
        if not pts1[0][2]:
            raise ValueError("unexpected first control")
        a = complex(*pts1[0][:2])
        pending = None
        contour = []
        for x, y, on in pts1[1:] + pts1[:1]:
            b = complex(x, y)
            if on:
                contour.append((a,b) if pending is None else (a,pending,b))
                a, pending = b, None
            else:
                if pending is not None:
                    mid = (pending + b) / 2
                    contour.append((a,pending,mid))
                    a = mid
                pending = b
        result.append(contour)
    return result


def points(contour, transform):
    for seg in contour:
        # Sample each line or curve at <= 0.5 unit steps along its control polygon.
        nodes = [transform(p) for p in seg]
        count = max(1, math.ceil(2 * sum(abs(b-a) for a,b in zip(nodes,nodes[1:]))))
        for j in range(count):
            u = j / count
            tmp = nodes
            while len(tmp) > 1:
                tmp = [a + u * (b-a) for a,b in zip(tmp,tmp[1:])]
            yield tmp[0]


def distance(a,b):
    # Exact nearest sampled point within adjacent grid cells for distances below 8.
    def cell(p):
        return math.floor(p.real / 8), math.floor(p.imag / 8)
    grid = {}
    for p in b:
        grid.setdefault(cell(p), []).append(p)
    worst = 0
    for p in a:
        x,y = cell(p)
        d = min((abs(p-q) for i in (x-1,x,x+1) for j in (y-1,y,y+1)
                 for q in grid.get((i,j), ())), default=math.inf)
        if d >= 8:
            raise ValueError("candidate outside comparison grid")
        worst = max(d, worst)
    return worst


def compare():
    raw = fetch("iced-rs/iced", ICED, "graphics/fonts/Iced-Icons.ttf",
                "f6b5a4edf585e8118f8fd28644719be0beacb1a7")
    t = tables(raw)
    mapping = dict(codes(t))
    keys = [*range(0xE800, 0xE806), 0xF00C]
    if sorted(mapping) != keys:
        raise ValueError("cmap")
    for cp, key in zip(keys, CANDIDATES):
        target = contours_from_glyf(t, mapping[cp])
        if key == "logo":
            doc = fetch("iced-rs/iced", ICED, "docs/logo-no-shadow.svg",
                        "459b7fbb5a5a676f53dd7561814167576fcaca55")
            # Align upper-right vertex and match foreground width. Omit backing rect.
            transform = lambda p: (928+736j) + (p - complex(182.62,65.747)).conjugate() * (856/111.34)
        else:
            path = "src/svg/" + key + ".svg"
            doc = fetch("fontello/awesome-uni.font", FONT, path, PINS[path])
            transform = lambda p: p.conjugate() + 850j
        source = svg(doc.decode())
        if len(source) != len(target):
            raise ValueError("contour count")
        errors = []
        for a,b in zip(source, target):
            left = list(points(a, transform))
            right = list(points(b, lambda p: p))
            errors.append(round(max(distance(left,right),distance(right,left)), 4))
        print(f"U+{cp:04X}", key, len(errors), max(errors), "sampled units, rights OPEN")


if __name__ == "__main__":
    compare()
