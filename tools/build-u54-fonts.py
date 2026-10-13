#!/usr/bin/env python3
"""Rasterize licensed DejaVu inputs into bounded native ASCII coverage atlases.

Normal OS builds consume the committed atlases and do not need Pillow/fonts.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import PIL
from PIL import Image, ImageDraw, ImageFont, features

ROOT = Path(__file__).resolve().parents[1]


def atlas(path, size, fixed_width=0):
    font = ImageFont.truetype(str(path), size)
    height = 18 if fixed_width == 0 else 16
    table, masks = bytearray(), bytearray()
    for code in range(32, 127):
        advance = fixed_width or round(font.getlength(chr(code)))
        canvas = Image.new("L", (fixed_width or 16, height))
        ImageDraw.Draw(canvas).text((0, 0), chr(code), font=font, fill=255)
        bounds = canvas.getbbox()
        x, y, right, bottom = bounds or (0, 0, 0, 0)
        width, ink_height = right - x, bottom - y
        assert x + width <= (fixed_width or advance + 1)
        table.extend(struct.pack("<6BH", advance, width, ink_height, x, y, 0, 768 + len(masks)))
        if bounds:
            masks.extend(canvas.crop(bounds).tobytes())
    result = b"VUI1" + bytes([height, fixed_width, 0, 0]) + table + masks
    assert len(result) < 16384
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--font-dir", type=Path, default=Path("/usr/share/fonts/truetype/dejavu"))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    out = ROOT / "console/assets"
    out.mkdir(exist_ok=True)
    receipts = {"format": "VUI1; 8-byte header,95 x8-byte glyph descriptors, cropped u8 coverage",
                "ascii": [32, 126], "Pillow": PIL.__version__,
                "FreeType": features.version_module("freetype2"), "fonts": {}}
    for name, ttf, size, width in [("ui-sans", "DejaVuSans.ttf", 13, 0),
                                   ("terminal-mono", "DejaVuSansMono.ttf", 12, 8)]:
        source = args.font_dir / ttf
        data = atlas(source, size, width)
        target = out / (name + ".bin")
        if args.check:
            assert target.read_bytes() == data, name
        else:
            target.write_bytes(data)
        receipts["fonts"][name] = {"input": ttf, "input_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                                  "pixels": size, "cell_width": width, "bytes": len(data),
                                  "sha256": hashlib.sha256(data).hexdigest()}
    encoded = json.dumps(receipts, indent=2) + "\n"
    if args.check:
        assert (out / "fonts.json").read_text() == encoded
    else:
        (out / "fonts.json").write_text(encoded)
    print("Native font atlases:", sum(r["bytes"] for r in receipts["fonts"].values()), "bytes;", "CHECK PASS" if args.check else "written")


if __name__ == "__main__":
    main()
