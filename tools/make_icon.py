#!/usr/bin/env python3
"""Generate MijiaMenuBar.app icon (Mijia-style) and an .iconset for iconutil.

Design: Xiaomi-orange squircle background, white house silhouette, an orange
"smart core" disc with a white hub dot in the centre. All shapes are drawn at
4x and downsampled with LANCZOS for clean anti-aliasing.

Usage:
    python3 tools/make_icon.py <output_dir>

Produces:
    <output_dir>/AppIcon-1024.png   source PNG (1024x1024)
    <output_dir>/AppIcon.iconset/   macOS iconset
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 4                      # supersample factor
N = 1024 * S               # supersampled canvas size


def sc(v):
    return int(round(v * S))


def make_gradient_bg():
    """Diagonal Xiaomi-orange gradient across the whole canvas."""
    yy, xx = np.mgrid[0:N, 0:N]
    t = np.clip((xx + yy) / (2.0 * N), 0, 1)[..., None]
    c1 = np.array([255, 158, 64], dtype=np.float32)   # warm top-left
    c2 = np.array([255, 88, 0], dtype=np.float32)     # deep bottom-right
    rgb = c1 * (1 - t) + c2 * t
    return Image.fromarray(rgb.astype("uint8"), "RGB").convert("RGBA")


def squircle_mask():
    m = Image.new("L", (N, N), 0)
    d = ImageDraw.Draw(m)
    pad = sc(52)
    d.rounded_rectangle([pad, pad, N - pad, N - pad], radius=sc(224), fill=255)
    return m


def house_shape(draw, fill, offset_y=0):
    """Draw the white house (roof triangle + body) with a given fill."""
    # body (rounded rectangle)
    draw.rounded_rectangle(
        [sc(303), sc(470 + offset_y), sc(721), sc(758 + offset_y)],
        radius=sc(26), fill=fill,
    )
    # roof (triangle with overlapping eaves)
    draw.polygon(
        [(sc(512), sc(252 + offset_y)), (sc(258), sc(504 + offset_y)),
         (sc(766), sc(504 + offset_y))],
        fill=fill,
    )


def build():
    # 1) background clipped to squircle
    bg = make_gradient_bg()
    mask = squircle_mask()
    icon = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    icon.paste(bg, (0, 0), mask)

    # 2) subtle top highlight inside the squircle
    hi = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    hd = ImageDraw.Draw(hi)
    hd.rectangle([0, 0, N, sc(520)], fill=(255, 255, 255, 26))
    hi = hi.filter(ImageFilter.GaussianBlur(sc(60)))
    hi.putalpha(Image.composite(hi.getchannel("A"), Image.new("L", (N, N), 0), mask))
    icon = Image.alpha_composite(icon, hi)

    # 3) soft drop shadow behind the house
    shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    house_shape(ImageDraw.Draw(shadow), (170, 60, 0, 90), offset_y=sc(8))
    shadow = shadow.filter(ImageFilter.GaussianBlur(sc(26)))
    icon = Image.alpha_composite(icon, shadow)

    # 4) white house
    house = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    house_shape(ImageDraw.Draw(house), (255, 255, 255, 255))
    icon = Image.alpha_composite(icon, house)

    # 5) orange "smart core" disc with white ring
    core = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    cd = ImageDraw.Draw(core)
    cx, cy, r = sc(512), sc(614), sc(96)
    cd.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 255, 255, 255))
    r2 = sc(86)
    # radial-ish orange: simple vertical gradient disc
    disc = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    dd = ImageDraw.Draw(disc)
    dd.ellipse([cx - r2, cy - r2, cx + r2, cy + r2], fill=(255, 122, 20, 255))
    disc_mask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(disc_mask).ellipse(
        [cx - r2, cy - r2, cx + r2, cy + r2], fill=255)
    # inner highlight on the disc top
    arr = np.asarray(disc).copy()
    ys, xs = np.mgrid[0:N, 0:N]
    inner = ((xs - cx) ** 2 + (ys - cy) ** 2) <= r2 ** 2
    tone = np.clip(1.0 - (ys - cy) / (2 * r2), 0, 1)
    arr[..., 0] = np.clip(255, 0, 255)
    arr[..., 1] = np.clip(90 + 70 * tone, 0, 255)
    arr[..., 2] = np.clip(10 + 30 * tone, 0, 255)
    arr[..., 3] = np.where(inner, 255, 0)
    disc = Image.fromarray(arr, "RGBA")
    icon = Image.alpha_composite(icon, core)
    icon = Image.alpha_composite(icon, disc)

    # 6) white hub dot at the centre
    hub = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    hd2 = ImageDraw.Draw(hub)
    hr = sc(30)
    hd2.ellipse([cx - hr, cy - hr, cx + hr, cy + hr], fill=(255, 255, 255, 255))
    icon = Image.alpha_composite(icon, hub)

    return icon.resize((1024, 1024), Image.LANCZOS)


def write_iconset(icon, out_dir):
    iset = os.path.join(out_dir, "AppIcon.iconset")
    os.makedirs(iset, exist_ok=True)
    sizes = {
        "icon_16x16.png": 16,
        "icon_16x16@2x.png": 32,
        "icon_32x32.png": 32,
        "icon_32x32@2x.png": 64,
        "icon_128x128.png": 128,
        "icon_128x128@2x.png": 256,
        "icon_256x256.png": 256,
        "icon_256x256@2x.png": 512,
        "icon_512x512.png": 512,
        "icon_512x512@2x.png": 1024,
    }
    for name, px in sizes.items():
        icon.resize((px, px), Image.LANCZOS).save(os.path.join(iset, name))
    return iset


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    out_dir = sys.argv[1]
    os.makedirs(out_dir, exist_ok=True)
    icon = build()
    png = os.path.join(out_dir, "AppIcon-1024.png")
    icon.save(png)
    iset = write_iconset(icon, out_dir)
    print(f"PNG:     {png}")
    print(f"Iconset: {iset}")
    print(f"Run: iconutil -c icns {iset} -o {os.path.join(out_dir, 'AppIcon.icns')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
