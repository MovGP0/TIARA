"""Generate original native text and parameter cases from the repository root."""
from pathlib import Path
from struct import pack
import sys

ROOT = Path("tests/fixtures")
sys.path.insert(0, str(ROOT.resolve()))
from analog.build import circuit, designer, passive, record, short, wide


def text(x, y, body, revision=0x70, formatted=False, size=14):
    """One native note with a sub-grid anchor and an optional identity."""
    data = pack("<hhH", x, y, revision)
    data += bytes((47 if revision == 0x30 else 49) - len(data))
    data += short("Arial") + pack("<IIII", 0x800080, size, 1, 1)
    data += (short if revision < 0x50 else wide)(body) + bytes(4)
    if revision > 0x50:
        data += bytes(1)
    data += short("Symbol") + pack("<IIII", 0, 0xffffff, 0, formatted)
    data += pack("<6dH", 0.5, 0.5, 0.75, 0.75, 0.25, 0.5, 2)
    data += bytes([255] * 10) + bytes(16)
    if revision == 0x70:
        data += wide("")
    if revision > 0x50:
        data += short(f"Note{x}_{y}")
    return record(0x106, 0x102 if revision > 0x50 else 0x101, data)


def entries(rows):
    return pack("<I", len(rows)) + b"".join(short(row) + bytes(4) for row in rows)


def descriptor(assignments=None):
    """Keep the first named list separate from the assignment list."""
    data = short("$Circuit$") + pack("<HHIhhd", 0, 0xffff, 0, 0, 0, -1.0)
    data += short("") + bytes(4) + entries(["Board=Prototype"])
    if assignments is not None:
        return record(0x200, 0x17, data + entries(assignments))
    return record(0x200, 0x15, data)


def main():
    directory = ROOT / "notes"
    directory.mkdir(exist_ok=True)

    def save(name, *records):
        (directory / f"{name}.tsc").write_bytes(circuit(*records))

    save("labels",
         text(187, 24, "Test bench Δ"),
         text(151, 59, r"Ratio = \f(3,8)", formatted=True))
    save("legacy", text(8, 24, "Probe's gain", revision=0x30, size=16))
    save("links",
         text(0, 32, r"\a(Manual,http:\\example.org)", revision=0x60, formatted=True),
         text(0, 64, r"\a(Sweep,tdl://analysis.ac.transfer)", formatted=True),
         text(0, 96, r"\a(Run,tdl://analysis.tr)", formatted=True))
    # Loaded voltage divider. Parallel load and trim terms make the
    # intermediate result depend on several earlier assignments.
    rows = ["Supply=12", "Upper=2k", "Lower=4k", "Load=4k", "Trim=1k",
            "Bias=Supply/2", "Series=Upper+Trim", "Parallel=Lower*Load/(Lower+Load)",
            "Total=Series+Parallel", "Output=Supply*Parallel/(Series+Parallel)",
            "ErrorV=Output-Bias", "Current=Supply/Total"]
    resistor = passive("R1", 1, 1, 3000)
    save("parameters", descriptor(rows), resistor, record(0xf280, 0x19, bytes(57)), designer())
    save("legacy-header", descriptor(), resistor)


if __name__ == "__main__":
    main()
