"""Original LC test instrument, RC startup, and scalar revision records."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from analog.build import circuit, component, ground, header, passive, scalar, signal, source, wire


def save(name, *records):
    Path(__file__).with_name(name + ".tsc").write_bytes(circuit(*records))


def meter(tag, version, frequency, text=None):
    trailer = b"\x01\0\x01\0" + (b"\x01\0" if version == 0x46 else b"")
    body = header(version, uid="meter")
    return component(tag, "ZM1", 13, 12, body + scalar(frequency, text, version) + trailer, version)


def startup(tag, name, x, y, version, value, text=None):
    data = header(version, uid=name) + scalar(value, text, version)
    return component(tag, name, x, y, data, version)


if __name__ == "__main__":
    # Series LC. Three wires meet at ground, one at each terminal.
    save("series", meter(0x209, 0x42, 1000),
         passive("L1", 21, 12, 0.006, "6m"),
         passive("C1", 30, 12, 22e-9, "22n", direction=3),
         ground(20, 17), wire(13, 12, 21, 12), wire(13, 17, 20, 17),
         wire(26, 12, 30, 12), wire(30, 17, 20, 17))

    # An unmodelled coupled inductor should generate its own diagnostic,
    # independent of the meter class.
    save("ac", meter(0x263, 0x42, 400), component(0x20d, "K1", 21, 12, header()),
         wire(13, 12, 21, 12), wire(13, 17, 21, 17), ground(21, 17))
    save("expression", meter(0x209, 0x46, 2000, "2k"))

    # Two otherwise identical RC circuits distinguish an enforced initial
    # voltage from a convergence hint. The RC time constant is 1 ms.
    for name, tag, label, version in [
        ("initial", 0x252, "IC1", 0x39), ("hint", 0x254, "NS1", 0x36)
    ]:
        save(name, source("VS1", 8, 8, 9, direction=3),
             passive("R1", 12, 8, 2000, "2k"),
             passive("C1", 21, 8, 500e-9, "500n", direction=3),
             startup(tag, label, 21, 8, version, 1.25),
             wire(8, 8, 12, 8), wire(17, 8, 21, 8), wire(8, 13, 21, 13), ground(8, 13))

    # A 15 V source and 1 kOhm resistor with interchangeable storage elements.
    # Revision 0x39 has an always-active scalar preset with no enable flag.
    supply = [source("V1", 26, 20, 15, direction=3, v=0x42),
              passive("R1", 26, 20, 1000, v=0x42)]
    common = [ground(26, 25), wire(26, 25, 31, 25)]
    save("socket", *supply, *common)
    for name, label, value, tag, initial, revision in [
        ("legacy-c", "C2", 2e-6, 0x20b, 0, 0x39),
        ("legacy-l", "L2", 0.125, 0x20c, 0, 0x39),
        ("charged", "C1", 1e-6, 0x226, 6, 0x42),
        ("magnetized", "L2", 0.52, 0x227, 0.1, 0x42),
    ]:
        element = passive(label, 31, 20, value, v=revision, tag=tag, startup=initial, direction=3)
        save(name, *supply, element, *common)

    # A decaying offset on an AC input exercises Fourier DC extraction.
    save("decay", source("VG1", 26, 20, 0, tag=0x211, direction=3, v=0x42,
                         wave=signal(7, 1, 50, 0, v=0x42)),
         passive("R1", 26, 20, 1000, v=0x42),
         passive("C1", 31, 20, 1e-6, v=0x42, startup=-0.75, direction=3), *common)

    save("revisions", startup(0x252, "IC2", 4, 4, 0x42, 0),
         startup(0x252, "IC3", 9, 4, 0x47, 0),
         startup(0x254, "NS2", 4, 12, 0x39, -0.5),
         startup(0x254, "NS3", 9, 12, 0x42, 3.75),
         startup(0x254, "NS4", 14, 12, 0x43, 0.625, "625m"),
         startup(0x254, "NS5", 19, 12, 0x47, 0.875, "875m"))
