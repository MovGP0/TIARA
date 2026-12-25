"""Build the meter tests from the checkout root with python tests/fixtures/meters/generate.py.

The symbol offsets in symbols.rs and the stock TIARA pin spans define the
connections. Only TIARA's public analog test writer is needed.
"""
from pathlib import Path
import sys

ROOT = Path("tests/fixtures")
sys.path.insert(0, str(ROOT))
from analog.build import circuit, component, ground, header, passive, signal, source, wire


def save(name, *records):
    (ROOT / "meters" / (name + ".tsc")).write_bytes(circuit(*records))


def meter(tag, name, x, y, direction=0):
    return component(tag, name, x, y, header(direction=direction, uid=name) + bytes(6))


def power():
    # Supply 2 A from ground. Sense the load voltage across the resistor.
    save("dc-power", source("", 23, 23, 2, tag=0x20e, direction=1, uid="supply"),
         passive("R1", 23, 18, 2000), ground(23, 23),
         meter(0x208, "P", 29, 15), wire(23, 18, 29, 15), wire(28, 18, 29, 20),
         wire(29, 20, 33, 20), wire(33, 25, 23, 23))

    # RL series load, with a removable sense wire to the top of the coil.
    save("ac-power", source("Vin", 39, 20, 0, tag=0x211, direction=3,
                            wave=signal(7, 1, 1000, 0)),
         passive("R1", 39, 20, 1000, direction=1), passive("L1", 39, 15, 1),
         ground(39, 25), meter(0x208, "P", 47, 20),
         wire(39, 15, 47, 20), wire(44, 15, 47, 25), wire(47, 25, 51, 25),
         wire(51, 30, 39, 25))


def divider():
    # Exercise the numeric-only generator card and measure the 20 kΩ branch.
    save("divider", source("Ig, ", 23, 25, .03, tag=0x210, direction=1, v=0x42,
                           wave=signal(4, 1, 50, 0, v=0x42)),
         passive("R1", 23, 20, 10000, direction=3), ground(23, 25),
         wire(23, 20, 33, 15), meter(0x207, "I2", 33, 15),
         passive("R2", 33, 20, 20000, direction=3), wire(33, 25, 23, 25))


def phasors():
    # One voltmeter across each element of a series RC loop.
    save("phasors", source("Vin", 10, 10, 0, tag=0x211, direction=3,
                           wave=signal(7, 5, 250, 0)),
         passive("R1", 10, 10, 2200), passive("C1", 15, 10, 220e-9, direction=3),
         ground(10, 15), wire(15, 15, 10, 15),
         meter(0x206, "Vinm", 10, 10), meter(0x206, "VR", 10, 10, 1),
         meter(0x206, "VC", 15, 10))


if __name__ == "__main__":
    power()
    divider()
    phasors()
