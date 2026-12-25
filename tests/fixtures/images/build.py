"""Make original picture and title-block fixtures. Run from the repository root."""
from functools import reduce
from operator import xor
from pathlib import Path
from struct import iter_unpack, pack
import sys

ROOT = Path("tests/fixtures")
sys.path.insert(0, str(ROOT.resolve()))
from analog.build import circuit, passive, record, short, wide


def title(version=2, alignment=0, kind="R", *, oversized=False, malformed=False):
    """The native field list can be in a different order than the template."""
    color = ",clBlack" if version == 2 else ""
    caption = "Sheet\0" if malformed else "Sheet"
    template = [
        f"VER=1.{version}",
        f"Font0=Arial,10{color},I",
        "Rect0=1,0,0,112,24",
        f"Text0=0,2,2,{caption}",
        "Field0=0,T,4,10,20",
        "Field1=0,S,48,10,6",
        f"Field2=0,{kind},68,10,8",
        "Field3=0,T,92,10,4",
    ]
    values = ["F0=Probe Δ", "F2=3", "F1=A4", "F3=" + ("Existing" if oversized else "A")]
    data = pack("<hh", 11, 99 + 150 * version)
    for rows in [template, values]:
        data += pack("<I", len(rows)) + b"".join(wide(row) + bytes(4) for row in rows)
    return record(0x108, 0x101, data + bytes([alignment]))


def picture(revision, x, y, image, *, raster=False, border=False):
    prefix = pack("<hhddIbI", x, y, 1, 1, 0 if border else 0x03000000, 1, 0xffffff)
    if revision > 0x14:
        prefix += b"\0" + short("frame")
    prefix += short("")
    if revision >= 0x16:
        prefix += bytes([raster])
    if revision >= 0x17:
        prefix += wide("Δ")
    return record(0x107, revision, prefix + image)


def placeable(header, image):
    checksum = reduce(xor, (value for value, in iter_unpack("<H", header)))
    return header + pack("<H", checksum) + image


def enhanced(width, height):
    # A rectangle inside a 4-pixels/mm reference device. EMF frame units
    # are 0.01 mm. The three records are HEADER, RECTANGLE and EOF.
    frame = (0, 0, width * 25, height * 25)
    header = pack("<22I", 1, 88, 0, 0, width - 1, height - 1, *frame,
                  0x464d4520, 0x10000, 132, 3, 1, 0, 0, 0, 1000, 800, 250, 200)
    rectangle = pack("<6I", 43, 24, 8, 8, width - 8, height - 8)
    eof = pack("<5I", 14, 20, 0, 0, 20)
    return placeable(pack("<5IH", 0x9ac6cdd7, *frame, 8), header + rectangle + eof)


def legacy():
    # A 100 x 50 logical window containing a smaller rectangle.
    header = pack("<IH4hHI", 0x9ac6cdd7, 0, 0, 0, 2540, 1270, 2540, 0)
    words = [1, 9, 0x300, 24, 0, 0, 7, 0, 0,
             5, 0, 0x20c, 50, 100,
             7, 0, 0x41b, 45, 90, 5, 10,
             3, 0, 0]
    return placeable(header, pack("<24H", *words))


def checkerboard():
    # Two colors, four pixels. Clear before each pixel to keep three-bit
    # codes throughout the GIF image block, then terminate with code 5.
    codes = [4, 0, 4, 1, 4, 1, 4, 0, 5]
    bits = sum(code << (3 * i) for i, code in enumerate(codes))
    gif = b"GIF87a" + pack("<HHBBB", 2, 2, 0x80, 0, 0) + b"\x10\x30\x60\xdd\xff\xbb"
    gif += pack("<B4HB", 0x2c, 0, 0, 2, 2, 0)
    gif += b"\x02\x04" + bits.to_bytes(4, "little") + b"\0;"
    return pack("<I", len(gif)) + gif


def main():
    directory = ROOT / "images"
    directory.mkdir(exist_ok=True)

    def save(name, *records):
        (directory / f"{name}.tsc").write_bytes(circuit(*records))

    save("rectangle", picture(0x14, 35, 21, enhanced(160, 80)))
    save("caption", picture(0x16, 11, 29, enhanced(96, 48)))
    save("unicode", picture(0x17, 47, 13, enhanced(64, 40)))
    save("legacy", picture(0x12, 19, 53, legacy(), border=True))
    save("checkerboard", passive("R1", 0, 0, 1000), title(),
         picture(0x17, 17, 49, checkerboard(), raster=True, border=True),
         picture(0x17, 58, 34, checkerboard(), raster=True))
    save("titles", *(title(version, (version * 3 + index) % 5, kind)
                     for version in range(3) for index, kind in enumerate("RPA")))
    save("oversized", title(oversized=True))
    save("embedded-nul", title(malformed=True))


if __name__ == "__main__":
    main()
