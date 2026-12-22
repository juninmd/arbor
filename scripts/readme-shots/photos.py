"""Procedural landscape photos: the README never depends on third-party pictures."""
import numpy as np
from PIL import Image, ImageFilter

# sky top, sky bottom, far ridge, near ridge, sun
SCENES = [
    ("#1b2a5a", "#ff9e6d", "#6b4a7d", "#141733", "#ffe2a8"),
    ("#2f7fd1", "#cfeaff", "#7fa6c9", "#1f4a3a", "#ffffff"),
    ("#0b1030", "#2de0a5", "#1c3b56", "#060a18", None),
    ("#e8b27a", "#fbe6c8", "#c98a5a", "#7a3f28", "#fff6dc"),
    ("#4b2a6b", "#ff6f91", "#8a3f74", "#1f1030", "#ffd0b0"),
    ("#8fb8d8", "#f3f7fb", "#a9bfd1", "#4a6478", "#ffffff"),
    ("#14506b", "#9be7d8", "#3f8f8b", "#0e3036", "#f6ffd8"),
    ("#f2a65a", "#f9dcc4", "#b56576", "#355070", "#fff1c9"),
]


def rgb(h):
    return np.array([int(h[i : i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)


def ridge(rng, w, base, amp):
    x = np.linspace(0, 1, w)
    y = sum(amp / 1.9**k * np.sin(2 * np.pi * (1.3 * 2**k * x + rng.random())) * (0.6 + rng.random() * 0.6) for k in range(7))
    return base + y


def photo(seed, w=1500, h=1200):
    rng = np.random.default_rng(seed)
    top, bottom, far, near, sun = SCENES[seed % len(SCENES)]
    yy = np.linspace(0, 1, h)[:, None, None]
    img = rgb(top) * (1 - np.clip(yy * 1.6, 0, 1)) + rgb(bottom) * np.clip(yy * 1.6, 0, 1)
    img = np.repeat(img, w, axis=1)
    gy, gx = np.mgrid[0:h, 0:w].astype(np.float32)
    if sun:
        d = np.hypot(gx - w * (0.25 + rng.random() * 0.5), gy - h * (0.3 + rng.random() * 0.12))
        glow = np.exp(-d / (h * 0.16))[..., None] * 0.75 + (d < h * 0.045)[..., None]
        img = img * (1 - np.clip(glow, 0, 1)) + rgb(sun) * np.clip(glow, 0, 1)
    else:  # night: stars and an aurora ribbon
        stars = rng.random((h, w)) > 0.9994
        img[stars & (gy < h * 0.6)] = 235
        mid = h * 0.25 + 70 * np.sin(gx / w * 7 + rng.random() * 6)
        band = np.exp(-np.abs(gy - mid) / 95)[..., None] * 0.7
        img = img * (1 - band) + rgb("#53ffc0") * band
    layers = 5
    for i in range(layers):
        t = i / (layers - 1)
        line = ridge(rng, w, h * (0.52 + 0.1 * i), h * (0.075 - 0.007 * i))
        mask = np.clip((gy - line) / 2, 0, 1)[..., None]
        haze = np.clip((gy - line) / (h * 0.35), 0, 1)[..., None] * 0.28 * (1 - t)
        color = rgb(far) * (1 - t) + rgb(near) * t
        img = img * (1 - mask) + (color * (1 - haze) + rgb(bottom) * haze) * mask
    img += rng.normal(0, 3, (h, w, 1))
    return Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.6))
