"""Locate the empty 15x15 board from actual framebuffer pixels."""
import numpy as np


def _bands(projection):
    peak = int(projection.max())
    if peak == 0:
        return None
    dense = np.flatnonzero(2 * projection >= peak)
    groups = np.split(dense, np.flatnonzero(np.diff(dense) > 1) + 1)
    if len(groups) != 15 or any(len(g) == 0 for g in groups):
        return None
    widths = [len(g) for g in groups]
    gaps = [int(b[0] - a[-1] - 1) for a, b in zip(groups, groups[1:])]
    if min(widths) < 8 or max(widths) - min(widths) > 3 or any(g > 4 for g in gaps):
        return None
    return groups


def grid_box(img, color):
    # The original all-pixel bounding box included unrelated exact-color
    # pixels from the candidate's control-panel gradient. Keep exact RGB,
    # then require the dense, regularly spaced 15x15 lattice on both axes.
    mask = np.all(img[:, :int(img.shape[1] * 0.8)] == color, axis=2)
    if int(mask.sum()) < 2000:
        return None
    xs = _bands(mask.sum(axis=0))
    ys = _bands(mask.sum(axis=1))
    if xs is None or ys is None:
        return None
    left, right = int(xs[0][0]), int(xs[-1][-1])
    top, bottom = int(ys[0][0]), int(ys[-1][-1])
    w, h = right-left+1, bottom-top+1
    if min(w, h) < 180 or abs(w-h) > 4 or int(mask[top:bottom+1, left:right+1].sum()) < w*h*0.7:
        return None
    # All 225 detected cell interiors must be present in an empty board.
    for y in ys:
        for x in xs:
            if not mask[int(y[len(y)//2]), int(x[len(x)//2])]:
                return None
    return (left-1, top-1, (w+h)/2+2)

def board_pixels(img, grid):
    """Whole interior, including cell edges; exclude outside outer grid edge."""
    x,y,span=grid
    x,y,w=int(x)+1,int(y)+1,int(span)-2
    return img[y:y+w,x:x+w]


def cyan_trace_pixels(img, grid):
    """Reject residual cyan hover marks in an expected empty Neon board."""
    roi=board_pixels(img,grid).astype(np.int16)
    return int(((roi[:,:,2]-roi[:,:,0]>60) & (roi[:,:,1]-roi[:,:,0]>65)).sum())
