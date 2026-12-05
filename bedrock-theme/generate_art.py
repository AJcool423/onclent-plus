"""Generate original cubemap pixel art and a distributable Bedrock resource pack.

Only Python's standard library is used. No upstream game or PolyPlus art is copied.
Run: py -3 generate_art.py
"""

from __future__ import annotations

import math
from pathlib import Path
import struct
import zlib
import zipfile
import json

ROOT = Path(__file__).resolve().parent
SIZE = 512


def hdr(path: Path, width: int, height: int, pixels: bytes) -> None:
    """Write a linear-light Radiance cubemap face for modern Bedrock menus."""
    linear = [v / 255 / 12.92 if v <= 10 else ((v / 255 + .055) / 1.055) ** 2.4 for v in range(256)]
    cache: dict[bytes, bytes] = {}
    body = bytearray(f"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n".encode())
    for row in range(height):
        scanline = bytearray()
        for col in range(width):
            start = (row * width + col) * 3
            rgb = bytes(pixels[start:start + 3])
            if rgb not in cache:
                values = [linear[v] for v in rgb]
                maximum = max(values)
                if maximum < 1e-32:
                    cache[rgb] = bytes(4)
                else:
                    mantissa, exponent = math.frexp(maximum)
                    scale = mantissa * 256 / maximum
                    cache[rgb] = bytes([*(int(v * scale) for v in values), exponent + 128])
            scanline.extend(cache[rgb])
        body.extend((2, 2, width >> 8, width & 255))
        for channel in range(4):
            plane = scanline[channel::4]
            # Literal runs are valid Radiance RLE; ZIP handles pack compression.
            for start in range(0, width, 128):
                chunk = plane[start:start + 128]
                body.append(len(chunk))
                body.extend(chunk)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(body)


def png(path: Path, width: int, height: int, pixels: bytes) -> None:
    def chunk(name: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    rows = b"".join(b"\0" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def blend(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(round(x + (y - x) * max(0.0, min(1.0, t))) for x, y in zip(a, b))


def direction(face: int, u: float, v: float) -> tuple[float, float, float]:
    # Conventional cubemap order: +Z, +X, -Z, -X, +Y, -Y.
    return ((u, -v, 1), (1, -v, -u), (-u, -v, -1), (-1, -v, u), (u, 1, v), (u, -1, -v))[face]


def meadow(x: float, y: float, z: float) -> tuple[int, int, int]:
    angle = math.atan2(x, z)
    elevation = math.atan2(y, math.hypot(x, z))
    # Quantized angular coordinates retain a deliberate, original pixel-art look.
    a = math.floor(angle * 65) / 65
    e = math.floor(elevation * 80) / 80
    far = -0.02 + 0.075 * math.sin(a * 3) + 0.035 * math.cos(a * 7)
    mid = -0.13 + 0.065 * math.sin(a * 4 + 1.3) + 0.035 * math.cos(a * 9)
    near = -0.31 + 0.10 * math.sin(a * 2 - 0.4) + 0.04 * math.cos(a * 6)
    if e > far:
        sky = blend((226, 232, 196), (77, 141, 171), e / 1.3)
        # A soft square sun and long, block-shaped cloud ribbons.
        sun_dist = max(abs(a - 0.7), abs(e - 0.35))
        if sun_dist < 0.055:
            return (255, 241, 172)
        if 0.19 < e < 0.25 and math.sin(a * 4 + 0.8) > 0.25:
            return blend(sky, (244, 242, 216), 0.65)
        return sky
    if e > mid:
        return (89, 137, 121) if math.sin(a * 17) > 0 else (84, 130, 115)
    if e > near:
        # Tiny square tree silhouettes sit naturally along a middle ridge.
        return (59, 110, 80) if math.sin(a * 23) > 0.15 else (66, 119, 84)
    tile = (math.floor(a * 50) + math.floor(e * 50)) % 5
    return ((72, 112, 65), (76, 118, 68), (80, 122, 69), (73, 115, 64), (83, 124, 71))[tile]


def main() -> None:
    for face in range(6):
        pixels = bytearray()
        for py in range(SIZE):
            for px in range(SIZE):
                pixels.extend(meadow(*direction(face, 2 * (px + 0.5) / SIZE - 1, 2 * (py + 0.5) / SIZE - 1)))
        png(ROOT / "textures" / "ui" / f"panorama_{face}.png", SIZE, SIZE, pixels)
        hdr(ROOT / "textures" / "ui" / f"panoramahdr_{face}.hdr", SIZE, SIZE, pixels)
        # The current game can choose either panorama set depending on settings.
        (ROOT / "textures" / "ui" / f"panoramahdr_alternate_{face}.hdr").write_bytes(
            (ROOT / "textures" / "ui" / f"panoramahdr_{face}.hdr").read_bytes())
    # Original flat UI surfaces; native controls retain their existing input bindings.
    surfaces = {
        "onclent_panel": (18, 23, 32),
        "onclent_nav": (23, 29, 40),
        "onclent_nav_hover": (44, 59, 79),
        "onclent_nav_pressed": (31, 44, 63),
        "onclent_play": (45, 118, 219),
        "onclent_play_hover": (65, 143, 244),
        "onclent_play_pressed": (33, 92, 180),
    }
    for name, color in surfaces.items():
        png(ROOT / "textures" / "ui" / f"{name}.png", 16, 16, bytes(color) * 256)
    icon = bytearray()
    for y in range(128):
        for x in range(128):
            if 27 <= x < 102 and 26 <= y < 79:
                color = (217, 235, 222) if x < 37 or x >= 92 or y < 36 or y >= 69 else (35, 65, 60)
            else:
                color = (35, 65, 60) if y < 85 else (72, 112, 65)
            icon.extend(color)
    png(ROOT / "pack_icon.png", 128, 128, icon)
    for path in (ROOT / "manifest.json", ROOT / "ui" / "start_screen.json"):
        json.loads(path.read_text(encoding="utf-8"))
    out = ROOT / "dist" / "onclent-plus-meadow.mcpack"
    out.parent.mkdir(exist_ok=True)
    files = [ROOT / "manifest.json", ROOT / "pack_icon.png", ROOT / "LICENSE", ROOT / "ui" / "start_screen.json", *sorted((ROOT / "textures" / "ui").glob("panorama_*.png")), *sorted((ROOT / "textures" / "ui").glob("panoramahdr*.hdr")), *sorted((ROOT / "textures" / "ui").glob("onclent_*.png"))]
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as pack:
        for path in files:
            pack.write(path, path.relative_to(ROOT).as_posix())
    with zipfile.ZipFile(out) as pack:
        assert pack.testzip() is None
        assert "manifest.json" in pack.namelist()
        assert len(pack.namelist()) == 29
        assert json.loads(pack.read("manifest.json"))["header"]["version"] == [0, 3, 0]
    print(f"Built {out.name}: {out.stat().st_size} bytes, 29 validated files")


if __name__ == "__main__":
    main()
