#!/usr/bin/env python3
"""Extract the Wichmann French-curve set from the black-on-white plate into normalized boundary
polylines (+ a preview). PIL/numpy/scipy only; Moore boundary tracing (no cv2/skimage)."""
import json, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

sys.setrecursionlimit(100000)

SRC = "/Users/persephone/Downloads/L-Zeichnen2.png"
OUT_JSON = sys.argv[1] if len(sys.argv) > 1 else "/tmp/wichmann.json"
OUT_PREVIEW = sys.argv[2] if len(sys.argv) > 2 else "/tmp/wichmann_preview.png"

im = np.array(Image.open(SRC).convert("L"))
H, W = im.shape
binimg = im < 128  # True = black shape

lab, n = ndimage.label(binimg)
objs = ndimage.find_objects(lab)
sizes = ndimage.sum(np.ones_like(lab), lab, index=range(1, n + 1))

# Keep sizeable shapes whose top is above the caption band.
CAPTION_TOP = int(0.915 * H)
comps = []
for i in range(n):
    sl = objs[i]
    if sizes[i] < 2500:
        continue
    if sl[0].start >= CAPTION_TOP:
        continue
    comps.append((i + 1, int(sizes[i]), sl))

# Order like reading the plate: by row band, then left-to-right.
comps.sort(key=lambda c: (round(c[2][0].start / 120), c[2][1].start))


def moore_trace(mask):
    """Clockwise Moore boundary trace of the outer contour of a single connected mask."""
    ys, xs = np.where(mask)
    if len(xs) == 0:
        return []
    # Start: topmost, then leftmost foreground pixel.
    y0 = ys.min()
    x0 = xs[ys == y0].min()
    # 8-neighborhood offsets clockwise starting from West.
    nbr = [(-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1)]
    h, w = mask.shape

    def get(y, x):
        return 0 <= y < h and 0 <= x < w and mask[y, x]

    contour = [(x0, y0)]
    start = (y0, x0)
    # Direction we came from (backtrack) index into nbr.
    b = 6  # entered from the west
    cur = (y0, x0)
    steps = 0
    max_steps = 8 * int(mask.sum()) + 1000
    while steps < max_steps:
        steps += 1
        found = False
        # Search neighbors clockwise starting just after the backtrack direction.
        for k in range(8):
            idx = (b + 1 + k) % 8
            dy, dx = nbr[idx]
            ny, nx = cur[0] + dy, cur[1] + dx
            if get(ny, nx):
                # New backtrack = direction from new pixel back to cur.
                b = (idx + 4) % 8
                cur = (ny, nx)
                contour.append((nx, ny))
                found = True
                break
        if not found:
            break
        if cur == start and len(contour) > 3:
            break
    return contour


def rdp(points, eps):
    """Douglas-Peucker simplify (keeps corners)."""
    if len(points) < 3:
        return points
    pts = np.asarray(points, float)
    a, b = pts[0], pts[-1]
    ab = b - a
    L = np.hypot(*ab)
    rel = pts - a
    if L < 1e-9:
        d = np.hypot(rel[:, 0], rel[:, 1])
    else:
        # 2-D perpendicular distance to line a->b (numpy 2.x has no 2-D cross).
        d = np.abs(ab[0] * rel[:, 1] - ab[1] * rel[:, 0]) / L
    i = int(d.argmax())
    if d[i] > eps:
        left = rdp(points[: i + 1], eps)
        right = rdp(points[i:], eps)
        return left[:-1] + right
    return [points[0], points[-1]]


def trace_simplify(mask, eps=1.6):
    contour = moore_trace(mask)
    if len(contour) < 20:
        return None
    simp = rdp(contour, eps)
    return simp if len(simp) >= 8 else None


curves = []
preview = Image.new("RGB", (W, H), "white")
pd = ImageDraw.Draw(preview)
for ci, (cid, sz, sl) in enumerate(comps):
    mask = lab == cid
    filled = ndimage.binary_fill_holes(mask)
    outer = trace_simplify(filled)
    if outer is None:
        continue
    # Cutouts: enclosed white regions the shape wraps around are real traceable edges.
    holes_mask = filled & ~mask
    hlab, hn = ndimage.label(holes_mask)
    hole_contours = []
    for h in range(1, hn + 1):
        hsz = int((hlab == h).sum())
        if hsz < 120:  # ignore specdust
            continue
        hc = trace_simplify(hlab == h)
        if hc is not None:
            hole_contours.append(hc)

    # Normalize every contour of this shape by one transform: center on the outer centroid,
    # flip y to math-up, scale to unit max extent.
    opts = np.asarray(outer, float)
    c = opts.mean(axis=0)
    extent = max((opts - c).max(axis=0).max() * 2.0, (c - opts.min(axis=0)).max() * 2.0, 1e-9)

    def norm(poly):
        p = np.asarray(poly, float) - c
        p[:, 1] = -p[:, 1]
        p = p / extent
        return [[round(float(x), 5), round(float(y), 5)] for x, y in p]

    name = f"wichmann-{ci + 1:02d}"
    curves.append({"name": name, "outer": norm(outer), "holes": [norm(h) for h in hole_contours]})
    # Preview: outer in crimson, holes in teal.
    pd.line([(float(x), float(y)) for x, y in outer] + [tuple(map(float, outer[0]))], fill=(220, 20, 60), width=2)
    for hc in hole_contours:
        pd.line([(float(x), float(y)) for x, y in hc] + [tuple(map(float, hc[0]))], fill=(0, 150, 140), width=2)
    r, col = sl
    pd.text((col.start + 4, r.start + 4), str(ci + 1), fill=(0, 0, 200))

with open(OUT_JSON, "w") as f:
    json.dump({"source": "Wichmann Kurvenlineale (Fig. 6)", "curves": curves}, f)
preview.save(OUT_PREVIEW)
print(f"extracted {len(curves)} curves -> {OUT_JSON}")
for c in curves:
    print(f"  {c['name']}: outer {len(c['outer'])} pts, {len(c['holes'])} holes")
