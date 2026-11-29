"""Measures Develop's neutral against Apple's rendering of the same RAW files (DV-18).

The architect's measuring tool for the brief, kept beside it so the implementer and the reviewer
read the same numbers. Not shipped, not part of the gates.

    python3 measure_neutral.py <apple sRGB dir> <ours dir> [--csv]

<apple sRGB dir> holds <stem>.tif from:
    sips -s format tiff <raw> --out apple/<stem>.tif
    sips --matchTo "/System/Library/ColorSync/Profiles/sRGB Profile.icc" apple/<stem>.tif --out apple_srgb/<stem>.tif
<ours dir> holds <stem>.jpg, e.g. one `fit_neutral` output directory. fit_neutral writes the sensor's
orientation and Apple writes the displayed one, so each of ours is tried in the four rotations and the
one closest to Apple's is used.

Needs numpy and pillow.

Columns, per file:
  clip%      share of pixels with any channel >= 250 of 255: ours / Apple's. "Burned" highlights.
  hiEV       mean log2(ours / Apple's) luminance where Apple's linear luminance > 0.45.
  midEV      the same where Apple's is 0.05-0.30.
  redC       chroma (max - min channel) of ours / Apple's, over pixels Apple renders clearly red
             (R > 0.25 and R - max(G, B) > 0.15). Below 1 means our reds are softer. "-" when fewer
             than 500 such pixels.
  red%       share of the frame those red pixels make up.
  R/G B/G    channel means of ours / Apple's over pixels Apple renders near-grey (chroma < 0.04,
             0.15 < value < 0.85). 1.000 is neutral.
"""
import glob
import os
import sys

import numpy as np
from PIL import Image, ImageOps

# Apple silicon numpy reports spurious matmul warnings on finite input; the results are unaffected.
np.seterr(all="ignore")

W = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
SIZE = (1920, 1280)


def to_array(im):
    size = SIZE if im.size[0] >= im.size[1] else SIZE[::-1]
    return np.asarray(im.convert("RGB").resize(size, Image.LANCZOS), dtype=np.float32) / 255


def lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def best_rotation(ours_img, ref):
    best, best_err = None, None
    for rot in (None, Image.ROTATE_90, Image.ROTATE_180, Image.ROTATE_270):
        cand = to_array(ours_img if rot is None else ours_img.transpose(rot))
        if cand.shape != ref.shape:
            continue
        err = float(np.abs(cand[::8, ::8] - ref[::8, ::8]).mean())
        if best_err is None or err < best_err:
            best, best_err = cand, err
    return best


def measure(ours, ref):
    lo, lr = lin(ours) @ W, lin(ref) @ W
    clip_o = (ours.max(-1) >= 250 / 255).mean() * 100
    clip_r = (ref.max(-1) >= 250 / 255).mean() * 100
    hi = lr > 0.45
    hi_ev = float(np.log2((lo[hi] + 1e-4) / (lr[hi] + 1e-4)).mean()) if hi.any() else float("nan")
    mid = (lr > 0.05) & (lr < 0.3)
    mid_ev = float(np.log2((lo[mid] + 1e-4) / (lr[mid] + 1e-4)).mean()) if mid.any() else float("nan")
    r, g, b = ref[..., 0], ref[..., 1], ref[..., 2]
    red = (r > 0.25) & (r - np.maximum(g, b) > 0.15)

    def chroma(x):
        return x.max(-1) - x.min(-1)

    red_c = float(chroma(ours)[red].mean() / chroma(ref)[red].mean()) if red.sum() > 500 else float("nan")
    grey = (chroma(ref) < 0.04) & (ref.mean(-1) > 0.15) & (ref.mean(-1) < 0.85)
    if grey.sum() > 500:
        o, a = lin(ours)[grey].mean(0), lin(ref)[grey].mean(0)
        rg = float((o[0] / o[1]) / (a[0] / a[1]))
        bg = float((o[2] / o[1]) / (a[2] / a[1]))
    else:
        rg = bg = float("nan")
    return clip_o, clip_r, hi_ev, mid_ev, red_c, red.mean() * 100, rg, bg


def fmt(v, spec):
    return "-" if v != v else format(v, spec)


def main():
    apple_dir, ours_dir = sys.argv[1], sys.argv[2]
    print(f"{'file':10} {'clip% ours/apple':>17} {'hiEV':>6} {'midEV':>6} {'redC':>5} {'red%':>5} {'R/G':>6} {'B/G':>6}")
    reds = []
    for path in sorted(glob.glob(os.path.join(ours_dir, "*.jpg"))):
        stem = os.path.splitext(os.path.basename(path))[0]
        ref_path = os.path.join(apple_dir, stem + ".tif")
        if not os.path.exists(ref_path):
            continue
        ref = to_array(ImageOps.exif_transpose(Image.open(ref_path)))
        ours = best_rotation(Image.open(path), ref)
        if ours is None:
            print(f"{stem:10} shapes do not match")
            continue
        m = measure(ours, ref)
        if m[4] == m[4] and m[5] >= 1.0:
            reds.append(m[4])
        print(
            f"{stem:10} {m[0]:7.2f} / {m[1]:6.2f} {fmt(m[2], '+.2f'):>6} {fmt(m[3], '+.2f'):>6} "
            f"{fmt(m[4], '.2f'):>5} {m[5]:5.1f} {fmt(m[6], '.3f'):>6} {fmt(m[7], '.3f'):>6}"
        )
    if reds:
        print(f"redC over files with red >= 1% of the frame: median {np.median(reds):.2f}, min {min(reds):.2f} ({len(reds)} files)")


if __name__ == "__main__":
    main()
