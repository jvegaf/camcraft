#!/usr/bin/env python3
"""Shared PNG comparison for the visual-review harnesses.

`scripts/ui-review-sway.sh` (egui scenes) and `scripts/ui-review-svelte.sh` (tauri scenes) compare a
fresh capture against its `fixtures/ui/` reference, so both need the same comparison, the same
per-pixel noise floor and the same exit codes. Keeping one copy here is what stops the two gates
from drifting apart.

    ui-diff.py --style sway --name <scene> <reference.png> <actual.png> <diff.png>
    ui-diff.py --style svelte <reference.png> <actual.png> <diff.png>

Tolerance — the two styles do not apply the same gate, on purpose:

  * Shared: a pixel counts as different when the sum of its R+G+B+A channel deltas exceeds
    `UI_REVIEW_PIXEL_THRESHOLD` (default 16). That is a noise floor for anti-aliasing between two
    render paths, not an equality margin; with `UI_REVIEW_PIXEL_THRESHOLD=0` it disappears and a
    match is byte-exact.
  * `svelte` applies both checks: it passes when at most `MAX_PCT` percent of the pixels are above
    that floor AND the total channel delta stays under `total_pixels * 4 channels *
    MAX_CHANNEL_PER_PIXEL`.
  * `sway` applies only the pixel-count check. When no pixel is above the floor it reports success
    (and deletes the actual and diff images) without consulting the channel budget. That asymmetry
    is the egui harness's pre-existing behaviour, carried over unchanged by the extraction: a pair
    whose every pixel stays under the floor but whose aggregate channel delta exceeds the budget
    passes the sway gate and fails the svelte one. Equalising the two gates is an owner decision,
    not a side effect of sharing this file.

Exit codes are the same for both styles: 0 within tolerance, 1 outside it, 2 for a size mismatch.
The styles differ in their output lines and in the zero-pixel cleanup (`sway` speaks the
`ui-review: <scene>` report and removes the actual and diff images on a zero-pixel match; `svelte`
prints the bare `ref vs actual` pair and always writes the diff image), which is what each harness
printed before this file existed.
"""

import argparse
import os
import struct
import sys
import zlib

MAX_PCT = 0.50
# Channel budget per pixel: 4 channels x 2. The budget is `total_pixels * 4 * MAX_CHANNEL_PER_PIXEL`.
MAX_CHANNEL_PER_PIXEL = 2
PIXEL_THRESHOLD_ENV = "UI_REVIEW_PIXEL_THRESHOLD"
PIXEL_THRESHOLD_DEFAULT = 16


def pixel_threshold():
    return int(os.environ.get(PIXEL_THRESHOLD_ENV, PIXEL_THRESHOLD_DEFAULT))


def read_png(path):
    with open(path, "rb") as f:
        data = f.read()
    i = 8
    ihdr = None
    idat = b""
    ct = 6
    while i < len(data):
        length = struct.unpack(">I", data[i:i + 4])[0]
        ctype = data[i + 4:i + 8]
        chunk = data[i + 8:i + 8 + length]
        i += 12 + length
        if ctype == b"IHDR":
            w, h, bit, cm, comp, filt, inter = struct.unpack(">IIBBBBB", chunk)
            ihdr = (w, h)
            ct = cm
        elif ctype == b"IDAT":
            idat += chunk
        elif ctype == b"IEND":
            break
    w, h = ihdr
    if ct == 2:
        bpp = 3
    elif ct == 6:
        bpp = 4
    else:
        raise SystemExit(f"color type {ct} no soportado en {path}")
    raw = zlib.decompress(idat)
    stride = w * bpp

    def paeth(a, b, c):
        p = a + b - c
        pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
        return a if pa <= pb and pa <= pc else (b if pb <= pc else c)

    recon = bytearray(h * stride)
    j = 0
    for row in range(h):
        fb = raw[j]
        j += 1
        cur = bytearray(raw[j:j + stride])
        j += stride
        row_off = row * stride
        for k in range(stride):
            a = recon[row_off + k - bpp] if k >= bpp else 0
            b = recon[(row - 1) * stride + k] if row > 0 else 0
            c = recon[(row - 1) * stride + k - bpp] if row > 0 and k >= bpp else 0
            if fb == 0:
                v = cur[k]
            elif fb == 1:
                v = (cur[k] + a) & 255
            elif fb == 2:
                v = (cur[k] + b) & 255
            elif fb == 3:
                v = (cur[k] + ((a + b) // 2)) & 255
            elif fb == 4:
                v = (cur[k] + paeth(a, b, c)) & 255
            else:
                v = cur[k]
            recon[row_off + k] = v
    if bpp == 3:
        rgba = bytearray(w * h * 4)
        for i in range(w * h):
            rgba[i * 4:i * 4 + 3] = recon[i * 3:i * 3 + 3]
            rgba[i * 4 + 3] = 255
        recon = rgba
    return w, h, recon


def write_png(path, w, h, rgba):
    raw = bytearray()
    stride = w * 4
    for row in range(h):
        raw.append(0)
        raw.extend(rgba[row * stride:(row + 1) * stride])
    comp = zlib.compress(bytes(raw))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    out += chunk(b"IDAT", comp) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(out)


def compare(style, name, ref_p, act_p, diff_p):
    rw, rh, ref = read_png(ref_p)
    aw, ah, act = read_png(act_p)
    if (rw, rh) != (aw, ah):
        if style == "sway":
            print(f"ui-review: {name}  SIZE_MISMATCH ref={rw}x{rh} actual={aw}x{ah}")
        else:
            print(f"SIZE_MISMATCH ref={rw}x{rh} actual={aw}x{ah}")
        return 2

    total = rw * rh
    diff_px = 0
    channel = 0
    diff_img = bytearray(total * 4)
    threshold = pixel_threshold()
    for i in range(0, total * 4, 4):
        p = (abs(ref[i] - act[i]) + abs(ref[i + 1] - act[i + 1])
             + abs(ref[i + 2] - act[i + 2]) + abs(ref[i + 3] - act[i + 3]))
        channel += p
        if p > threshold:
            diff_px += 1
            diff_img[i:i + 4] = bytes([255, 0, 0, max(80, min(255, p))])
        else:
            g = (ref[i] + ref[i + 1] + ref[i + 2]) // 3
            diff_img[i:i + 4] = bytes([g // 3, g // 3, g // 3, 255])

    pct = diff_px * 100.0 / total
    max_channel = total * 4 * MAX_CHANNEL_PER_PIXEL
    ok = pct <= MAX_PCT and channel <= max_channel

    if style == "svelte":
        write_png(diff_p, rw, rh, diff_img)
        print(f"{act_p} vs {ref_p}: {diff_px}/{total} px ({pct:.3f}%), channel_diff={channel}")
        print(f"tolerance pct<={MAX_PCT} channel<={max_channel}: {'OK' if ok else 'FAIL'}")
        return 0 if ok else 1

    if diff_px == 0:
        for path in (diff_p, act_p):
            try:
                os.remove(path)
            except OSError:
                pass
        # Zero pixels above the noise floor is not an exact match: it is a match within the
        # per-pixel tolerance, and saying so is the difference between "nothing changed" and
        # "nothing changed above the noise". With `UI_REVIEW_PIXEL_THRESHOLD=0` it is exact.
        if threshold == 0:
            print(f"ui-review: {name}  OK  match byte a byte (0/{total} px distintos, umbral 0)")
        else:
            print(f"ui-review: {name}  OK  0/{total} px por encima del umbral por pixel ({threshold}/canal); no es un match byte a byte")
        return 0

    write_png(diff_p, rw, rh, diff_img)
    print(f"ui-review: {name}  DIFF  {diff_px}/{total} px ({pct:.3}%), channel_diff={channel}")
    print(f"  reference: {ref_p}")
    print(f"  actual:    {act_p}")
    print(f"  diff:      {diff_p}")
    if ok:
        print(f"ui-review: {name}  OK  dentro de tolerancia ({diff_px}/{total} px, {pct:.3f}%, channel_diff={channel})")
        return 0
    return 1


def main(argv):
    parser = argparse.ArgumentParser(description="Compara una captura contra su referencia.")
    parser.add_argument("--style", choices=("sway", "svelte"), default="sway")
    parser.add_argument("--name", default="")
    parser.add_argument("reference")
    parser.add_argument("actual")
    parser.add_argument("diff")
    args = parser.parse_args(argv)
    if args.style == "sway" and not args.name:
        parser.error("--name es obligatorio con --style sway")
    return compare(args.style, args.name, args.reference, args.actual, args.diff)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
