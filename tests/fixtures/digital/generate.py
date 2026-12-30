"""Rebuild TIARA's digital test circuits with Python 3, from the checkout root.

    python tests/fixtures/digital/generate.py

No input files, installed symbols or third-party libraries are used. These are
small parser and simulation test cases, not component artwork or example designs.
Native layout is specified by crates/formats/tsc and tiara-circuit's
schematic_file_{header,properties,digital}.rs. Pin geometry is local to these
tests. The generated inputs are checked in so cargo test needs no Python.
"""
import json
from pathlib import Path
from struct import pack
from zlib import compress

OUT = Path("tests/fixtures/digital")
OBSS = b"OBSS\x1a\x01\x00" + bytes(4)


def short(text):
    return bytes([len(text) + 1]) + text.encode("ascii") + b"\0"


def wide(text):
    raw = text.encode("utf-16-le")
    return pack("<I", len(raw) // 2) + raw


def record(tag, version, data=b""):
    return pack("<HHI", tag, version, len(data)) + data


def point(pos):
    return pack("<hh", pos[0] * 8, pos[1] * 8)


def wire(a, b, *, name="", bus=False, version=0x17):
    ends = point(a) + point(b)
    tail = bytes(6) + b"\xff\xff" + short("") + short(name)
    tail += bytes([1, 0, 0, bus, 0])  # Show ID and bus are separate flags.
    if version >= 0x17:
        tail += bytes(2)
    return record(0x100, version, ends + pack("<H", 2) + ends + tail)


def component(tag, version, at, label, props, count, identity, turns, mirror, package, unit, swaps,
              *, property_state=1):
    caption = wide(label) if version >= 0x44 else short(label)
    pose = pack("<BBI", -turns % 4, mirror, count)
    head = point(at)
    if tag != 0x203:
        head += point(at) + b"\0" + caption
    # Empty property index lists, followed by unit and optional pin permutations.
    body = pose + short(identity) + short(package) + bytes(13) + pack("<I", unit)
    body += pack("<BI", 0, len(swaps))
    for row in swaps:
        body += short(row) + bytes(4)
    body += bytes(21) + short("") + bytes(6)
    if version >= 0x40:
        body += short("")
    if version >= 0x46:
        body += b"\0"
    if version >= 0x47:
        body += b"\0" + wide("test")
    return record(tag, version, head + body + bytes([property_state]) + props)


# Test-only pin positions in grid squares. A pin on a single-terminal part
# lies at the part origin. For a two-terminal source pin 1 is its reference.
GATES = {
    "04": (0x5EA, 1), "08": (0x5EB, 2), "32": (0x5EC, 2),
    "00": (0x5EE, 2), "02": (0x5F2, 2), "11": (0x5F3, 3),
    "10": (0x5F4, 3), "20": (0x5F9, 4), "86": (0x5FA, 2),
    "21": (0xAEE, 4),
}
PINS = {tag: [("1", 0, 0)] for tag in
        (0x203, 0x204, 0x205, 0x228, 0x660, 0x661, 0x662, 0x6B1, 0x6B2, 0x2B03)}
PINS[0x291] = [("1", 0, 0)]
PINS[0x2B02] = [("1", 2, 0)]
PINS[0x2B01] = [("3", 0, 0)]
PINS[0x222] = [("+", 0, 0), ("-", 0, 5)]
PINS[0x223] = [("1", 0, 0), ("2", 5, 0)]
PINS[0x256] = [("In+", 0, -2), ("In-", 0, 2), ("Out", 8, 0), ("V+", 3, -3), ("V-", 3, 3)]
PINS[0x5ED] = PINS[0x5FF] = [("1", 0, 5), ("2", 0, 0)]
for tag, size in GATES.values():
    rows = {1: [2], 2: [1, 3], 3: [0, 2, 4], 4: [0, 1, 3, 4]}[size]
    PINS[tag] = [(str(i), 0, y) for i, y in enumerate(rows)] + [(str(size), 6, 2)]
PINS[0x5F0] = [("D", 0, 1), ("E", 0, 3), ("Q", 6, 2)]
PINS[0x5F8] = [("D", 0, 1), (">", 0, 3), ("~C~", 4, 6),
               ("~Q~", 8, 4), ("Q", 8, 1), ("~P~", 4, -1)]
PINS[0x5F7] = [("J", 0, 1), (">", 0, 3), ("K", 0, 5), ("~C~", 4, 7),
               ("~Q~", 8, 5), ("Q", 8, 1), ("~P~", 4, -1)]


def save_pins():
    # Native tag encodes the registry code plus the component offset.
    pins = {}
    for tag, terminals in PINS.items():
        code = tag - 0x201
        pins[str(code)] = [
            dict(name=name, offset=dict(x=x, y=y), facing="Right" if x else "Left")
            for name, x, y in terminals
        ]
    (OUT / "pins.json").write_bytes((json.dumps(pins, sort_keys=True, indent=2) + "\n").encode())


class Circuit:
    def __init__(self, version):
        self.version = version
        self.records = []
        self.nets = {}

    def add(self, tag, label, props=b"", nets=(), at=None, turns=0, mirror=False,
            package="", unit=1, swaps=()):
        index = len(self.records)
        if at is None:
            at = (60 + 16 * (index % 8), 10 + 12 * (index // 8))
        pins = PINS.get(tag, [])
        self.records.append(component(tag, self.version, at, label, props, len(pins),
                                      f"test{index}", turns, mirror, package, unit, swaps))
        if nets:
            for (_, x, y), net in zip(pins, nets, strict=True):
                if net is None:
                    continue
                for _ in range(turns):
                    x, y = -y, x
                pos = (at[0] + x, at[1] + y)
                self.nets.setdefault(net, []).append(pos)

    def number(self, value, text=None):
        data = pack("<d", value)
        if self.version >= 0x43:
            expression = (text or str(value)).encode("ascii") + b"\0"
            data += pack("<H", len(expression)) + expression
        return data

    def pulse(self, name, rows, *, label=None, repeat=0, flag=0, at=None, reference=None):
        payload = self.number(1e-6, "1u") + pack("<BBII", flag, 1, repeat, len(rows))
        payload += b"".join(pack("<dB", t, state) for t, state in rows) + b"\0" + self.number(5)
        self.source(name, label or name, payload, at, reference, 0x5ED, 0x6B1)

    def clock(self, name, hz, *, duty=0.5, start=0, end=1e8, after=0, at=None, reference=None):
        fields = [self.number(hz), self.number(duty), b"\0", b"\1", self.number(start),
                  self.number(end), b"\0", bytes([after]), self.number(0), self.number(5)]
        self.source(name, name, b"\0".join(fields), at, reference, 0x5FF, 0x6B2)

    def source(self, name, label, data, at, reference, pair, single):
        if reference is not None:
            self.add(single, label, data + b"\0" + short(reference), [name], at)
        else:
            if at is None:
                at = (4, 8 + 5 * len(self.records))
            self.add(pair, label, data, [None, name], at)
            self.add(0x203, "", at=(at[0], at[1] + 5))

    def level(self, name, volts=5, *, supply=False, **kwargs):
        self.add(0x660 if supply else 0x2B03, name, self.number(volts) + b"\0" + short(""),
                 [name], **kwargs)

    def switch(self, name, high, at=None):
        data = bytes([not high, 0]) + self.number(5) + b"\0" + self.number(0) + b"\0" + short("")
        self.add(0x2B01, name, data, [name], at)

    def probe(self, *names, tag=0x205, option=0, **kwargs):
        for name in names:
            data = b"" if tag == 0x205 else bytes([option]) + bytes(5) + short("")
            self.add(tag, name, data, [name], **kwargs)

    def chip(self, tag, number, name, nets, **kwargs):
        family = ("High Speed CMOS" if "HC" in number else "LS" if "LS" in number
                  else "CMOS" if number == "4082" else "TTL")
        self.add(tag, name, short(number) + short(family), nets, **kwargs)

    def gate(self, part, out, *inputs, label=None, **kwargs):
        tag = GATES["21" if part == "4082" else part[-2:]][0]
        self.chip(tag, "4082" if part == "4082" else "SN74" + part,
                  label if label is not None else f"U{len(self.records)}",
                  [*inputs, out] if inputs else [], **kwargs)

    def flip(self, name, data, clk, clear, q, preset, nq=None, part="SN7474", **kwargs):
        self.chip(0x5F8, part, name, [data, clk, clear, nq, q, preset], **kwargs)

    def jk(self, name, j, clk, k, clear, q, preset, nq=None):
        self.chip(0x5F7, "SN74LS112", name, [j, clk, k, clear, nq, q, preset])

    def embed(self, circuit):
        body = OBSS + circuit.group()
        self.add(0x23A, "Macro", pack("<I", len(body)) + body)

    def group(self):
        header = short("$Circuit$") + pack("<HHIId", 0, 65535, 0, 0, -1) + short("") + bytes(16)
        payload = record(0x200, 0x18, header) + b"".join(self.records)
        # Native netlist connectivity is defined by shared endpoints.
        used = {}
        for net, positions in self.nets.items():
            for pos in positions:
                assert used.setdefault(pos, net) == net, (pos, net, used[pos])
            a, *others = dict.fromkeys(positions)
            if not others and len(positions) == 1:
                others = [(a[0] + 1, a[1])]
            for b in others:
                payload += wire(a, b)
        return payload + record(0xFF, 0)

    def save(self, name):
        fields = ("Circuit Description", "V1.10", "", "", "TIARA test", "")
        descriptor = b"".join(map(short, fields)) + pack("<I", 1)
        (OUT / (name + ".tsc")).write_bytes(OBSS + record(2, 0, descriptor) + compress(self.group()))


def adder(name, version, tech="", *, fixed_low=False):
    c = Circuit(version)
    c.gate(tech + "08", "Carry", "Input_A", "Input_B", at=(24, 30))
    c.gate(tech + "32", "any", "Input_A", "Input_B", at=(24, 16))
    c.gate(tech + "04", "no carry", "Carry", at=(36, 30))
    c.gate(tech + "08", "Sum", "any", "no carry", at=(48, 20))
    c.pulse("Input_B", [(0, 0), (400e-6, 1)], label="PSG0", at=(10, 32))
    if fixed_low:
        c.add(0x2B02, "LO", c.number(0) + b"\0" + short(""), ["Input_A"], at=(8, 19))
    else:
        c.pulse("Input_A", [(0, 0), (200e-6, 1), (600e-6, 0)], label="PSG1", at=(10, 19))
    c.probe("Input_A", "Input_B", "Sum", "Carry")
    if tech == "HC":
        c.level("VCC", 12, supply=True, at=(15, 15))
    c.save(name)


def q_display(version, at):
    # Display mode 0, empty member filter, enabled. Each field has a state byte.
    props = b"\0\0" + short("") + b"\0\0"
    return component(0x287, version, at, "Q", props, 1, "T_BUS_OUTPUT_FOR_TESTING",
                     0, False, "NOPCB (IO)", 1, (), property_state=0)


def bus_output():
    # Walk a high bit from Q0 to Q3, then show all four levels simultaneously.
    # The display reads Q3..Q0. Neither record order nor height orders the bits.
    words = ("0001", "0010", "0100", "1000", "ZX01")
    c = Circuit(0x42)
    for row, bit in enumerate((2, 0, 3, 1)):
        levels = [word[3 - bit] for word in words]
        edges = [(i * 10e-9, "01XZ".index(level)) for i, level in enumerate(levels)
                 if i == 0 or level != levels[i - 1]]
        c.pulse(f"Q{bit}", edges, label=f"Drive{bit}", at=(10, 10 + 4 * row), reference="")

    display = (40, 30)
    c.records.append(q_display(c.version, display))
    # Explicit native wires replace the generator's automatic one-pin stubs.
    # Records 6, 7..10 and 11 are the bus, four independent nets and the tap.
    c.records.append(wire((30, 6), (30, 34), name="Q[0-3]", bus=True, version=0x16))
    for name, (source,) in c.nets.items():
        c.records.append(wire(source, (30, source[1]), name=name, version=0x16))
    c.nets.clear()
    c.records.append(wire(display, (30, 30), version=0x16))
    c.save("bus-output")


def sn74190_bus():
    # Times in ns. Preset 8 off-clock. Rising edges at multiples of 300
    # produce 9, hold 9 while disabled, wrap to 0, then count down to 9, 8.
    c = Circuit(0x42)
    schedules = [
        ("/CTEN", [(0, 0), (375, 1), (675, 0)]),
        ("D/U", [(0, 0), (975, 1)]),
        ("CLK", [(0, 0)] + [(300 + 150 * i, 1 - i % 2) for i in range(10)]),
        ("/LOAD", [(0, 1), (100, 0), (200, 1)]),
        ("A", [(0, 0)]),
        ("B", [(0, 0)]),
        ("C", [(0, 0)]),
        ("D", [(0, 1)]),
    ]
    x, y = 24, 8
    for row, (name, edges) in enumerate(schedules):
        pin_y = y + 2 + 2 * row
        # Stagger the pulse drawings, which are taller than the pin pitch.
        c.pulse(name, [(ns * 1e-9, level) for ns, level in edges],
                at=(8 + 8 * (row % 2), pin_y), reference="")
        c.nets[name].append((x - 1, pin_y))

    # Keep the counter out of pins.json to exercise native pin resolution.
    props = short("SN74190") + short("TTL") + bytes(7) + pack("<BxxBxxB", 1, 1, 2)
    for count in (8, 6):
        props += bytes([count]) + pack("<I", 4) * count
    c.records.append(component(0x32D9, c.version, (x, y), "U1", props, 14,
                               "testU1", 0, False, "DIP16 (74190)", 1, ()))
    for name, offset in (("MAX/MIN", 2), ("/RCO", 4)):
        c.probe(name, at=(44, y + offset))
        c.nets[name].append((x + 11, y + offset))

    display = (54, 24)
    c.records.append(q_display(c.version, display))
    c.records.append(wire((44, 13), (44, 26), name="Q[0-3]", bus=True, version=0x16))
    for bit in range(4):
        pin_y = y + 6 + 2 * bit
        c.records.append(wire((x + 11, pin_y), (44, pin_y), name=f"Q{bit}", version=0x16))
    c.records.append(wire(display, (44, 24), version=0x16))
    c.save("sn74190-bus")


def native_half_adder(revised=False):
    # A self-contained 0x0108 macro. The 0x023B records deliberately do not
    # follow the DDB drawing order. The contact names alone identify the nets.
    inner = Circuit(0x42)
    inner.gate("86", "Y", "A", "B", label="Sum2" if revised else "Sum", at=(22, 8))
    inner.gate("08", "C", "A", "B", label="Carry", at=(22, 18))
    for name in ("Y", "C", "B", "A"):
        x, y = inner.nets[name][0]
        pos = (x + (6 if x == 28 else -6), y)
        inner.records.append(component(0x23B, inner.version, pos, name, b"", 1,
                                       "port" + name, 0, False, "", 1, ()))
        inner.nets[name].append(pos)
    circuit = OBSS + inner.group()

    outer = Circuit(0x42)
    outer.switch("A", True, (10, 10))
    outer.switch("B", False, (10, 16))
    outer.probe("Y", tag=0x661, at=(38, 10))
    outer.probe("C", tag=0x661, at=(38, 16))
    # DDB 0x0105 device with one unrotated element and four named contacts.
    shape = pack("<IBB", 3, 1, 0) + short("Pair") + short("U") + pack("<HII", 0, 0, 1)
    shape += bytes(40) + pack("<I", 4)
    origin = (24, 13)
    for name, x, y in (("A", -6, -3), ("B", -6, 3), ("Y", 6, -3), ("C", 6, 3)):
        pin = pack("<B16s2xBB", 1, name.encode(), 0x20, 2 if x > 0 else 0)
        shape += pack("<III", 100, 0x105, 46) + pin + point((x, y)) + bytes(21)
        outer.nets[name].append((origin[0] + x, origin[1] + y))
    shape += bytes(4)  # No artwork.
    macro = short("HalfAdder") + short("Pair") + bytes(12) + pack("<BBH", 1, 1, 0x105)
    macro += shape + short("") + pack("<ddBI", 41000, 42000 + revised, 1, 0)
    macro += pack("<I", len(circuit)) + circuit + b"\0"
    instance = point(origin) * 2 + b"\0" + short("HA") + pack("<BBI", 0, 0, 4)
    instance += short("testHA") + short("DIP8 (Pair)") + pack("<BHH", 0, 0x108, 0x17)
    instance += macro + bytes(12) + pack("<I", 1) + bytes(26) + short("") + bytes(6) + short("")
    outer.records.append(record(0x23A, outer.version, instance))
    outer.save("native-half-adder-revised" if revised else "native-half-adder")


def switches():
    for high in [False, True]:
        c = Circuit(0x46)
        c.switch("A", high, (28, 21))
        c.switch("B", high, (28, 34))
        if high:
            c.gate("04", "NOT A", "A")
            c.gate("08", "A AND B", "A", "B")
            c.gate("32", "A OR B", "A", "B")
            c.probe("NOT A", "A AND B", "A OR B", tag=0x662)
        else:
            c.gate("86", "L1", "A", "B")
            c.gate("08", "L3", "A", "B")
            c.probe("L1", tag=0x662)
            c.probe("L3", tag=0x662, option=1)
        c.save("gates" if high else "indicators")
        for i, net in enumerate(["A", "B"]):
            c.add(0x291, f"SW{i}", pack("<III", 0, 1, i), [net])
        outputs = ["NOT A", "A AND B", "A OR B"] if high else ["L1", "L3"]
        for i, net in enumerate(outputs):
            c.add(0x291, f"LED{i}", pack("<III", 0, 3, i), [net])
        c.save("board-gates" if high else "board-adder")


def shift(inverted):
    c = Circuit(0x42 if inverted else 0x44)
    if inverted:
        c.clock("CLK", 10)
        c.gate("LS04", "edge", "CLK", turns=2)
        c.level("U1", turns=3)
        c.pulse("D", [(0, 0), (0.25, 1), (0.75, 0), (1.35, 1)])
        c.pulse("CLR", [(0, 0), (0.1, 1), (0.4, 0), (0.42, 1)])
        c.probe("D", "CLK")
        c.add(0x205, "PRE", nets=["U1"])
        c.probe("CLR")
    else:
        c.clock("CLK", 50)
        c.pulse("D", [(0, 0), (0.06, 1), (0.16, 0)])
        c.pulse("CLR", [(0, 0), (0.005, 1)])
        c.pulse("U1", [(0, 1)])
    bit = "D"
    for stage in range(1, 5):
        q = ("Q" if inverted else "QF") + str(stage)
        c.flip(f"D{stage}", bit, "edge" if inverted else "CLK", "CLR", q, "U1",
               part="SN74LS74", package="DIP14 (SN74LS74)" if inverted else "")
        c.probe(q)
        bit = q
    c.save("shift-macro" if inverted else "shift")


def counter():
    c = Circuit(0x46)
    c.clock("clock", 1, reference="")
    c.pulse("PS", [(0, 0), (100 * 1e-9, 1)], reference="")
    c.level("VCC")
    c.add(0x661, "CLK", bytes(6) + short(""), ["clock"])
    clk = "clock"
    for q in ["QA", "QB", "QC", "QD"]:
        c.flip("FF" + q, "!" + q, clk, "PS", q, "VCC", "!" + q)
        c.probe(q, tag=0x661)
        clk = "!" + q
    c.save("counter")


def synchronous():
    c = Circuit(0x44)
    c.clock("CLK", 100, at=(10, 45))
    c.pulse("ENP", [(0, 1), (0.3, 0)])
    c.pulse("ENT", [(0, 1)])
    c.pulse("CLR", [(0, 0), (0.005, 1)])
    c.gate("08", "enable", "ENP", "ENT", label="", turns=1, at=(26, 21))
    c.gate("08", "TF2", "enable", "QF1")
    c.gate("11", "TF3", "enable", "QF1", "QF2")
    c.gate("4082", "TF4", "enable", "QF1", "QF2", "QF3", turns=1, at=(48, 21))
    c.gate("08", "lo", "QF1", "QF2")
    c.gate("08", "hi", "QF3", "QF4")
    c.gate("11", "RCO", "lo", "hi", "ENT")
    for i, t in enumerate(["enable", "TF2", "TF3", "TF4"], 1):
        c.jk(f"F{i}", t, "CLK", t, "CLR", f"QF{i}", "ENT")
    c.probe("QF1", "QF2", "QF3", "QF4", "RCO", "TF2", "TF3", "TF4", "CLR", "ENP", "ENT", "CLK")
    c.save("synchronous")


def ripple(name, modulus, buffered):
    c = Circuit(0x44)
    c.clock("CLK", 10)
    c.pulse("H", [(0, 1)])
    c.pulse("reset", [(0, 1), (0.1, 0)])
    c.pulse("PR", [(0, 0), (1.9, 1)])
    c.gate("00", "preset", "PR", "PR")
    c.gate("00", "clear", "reset", "H")
    if buffered:
        c.gate("08", "toggle", "H", "H", label="", turns=3, at=(24, 37))
    if modulus == 10:
        c.gate("00", "carry", "QF2", "QF4")
        c.gate("08", "CLR", "carry", "clear")
    clock = "CLK"
    t = "toggle" if buffered else "H"
    for i in range(1, 5):
        c.jk(f"F{i}", t, clock, t, "CLR" if modulus == 10 else "clear", f"QF{i}", "preset")
        clock = f"QF{i}"
    c.probe("QF1", "QF2", "QF3", "QF4", "PR")
    c.save(name)


def mixed_storage():
    c = Circuit(0x44)
    c.clock("CLK", 1 / 0.049)
    c.pulse("A", [(0, 0), (0.1, 1), (0.5, 0)])
    c.pulse("B", [(0, 0), (0.3, 1), (0.6, 0)])
    c.pulse("PRE", [(0, 1), (1, 0), (1.1, 1)])
    c.pulse("CLR", [(0, 0), (0.01, 1), (1.2, 0)])
    c.gate("LS00", "RS_Q", "A", "~RS_Q~")
    c.gate("LS00", "~RS_Q~", "B", "RS_Q")
    c.chip(0x5F0, "SN74100", "", ["A", "CLK", "DG_Q"])
    c.flip("D", "A", "CLK", "CLR", "D_Q", "PRE", "~D_Q~")
    c.jk("JK", "A", "CLK", "B", "CLR", "JK_Q", "PRE", "~JK_Q~")
    c.jk("T", "A", "CLK", "A", "CLR", "T_Q", "PRE")
    c.probe("DG_Q", "D_Q", "~D_Q~", "JK_Q", "~JK_Q~", "T_Q", "RS_Q", "~RS_Q~", "A")
    c.save("flip-flops")


def binary_inputs(c, names, step=50, count=16):
    for bit, name in enumerate(names):
        c.pulse(name, [(i * step / 1000, (i >> bit) & 1)
                       for i in range(0, count, 1 << bit)])


def gates():
    c = Circuit(0x44)
    binary_inputs(c, "ABCD")
    for number, name in [("08", "AND"), ("00", "NAND"), ("32", "OR"),
                         ("02", "NOR"), ("86", "XOR")]:
        c.gate(number, name, "A", "B")
    c.gate("04", "NOT", "A")
    c.gate("04", "XNOR", "XOR")
    c.gate("08", "cd", "C", "D")
    c.gate("02", "AND-OR-INVERT", "AND", "cd")
    c.probe("AND", "NAND", "OR", "NOR", "NOT", "XOR", "XNOR",
            "AND-OR-INVERT", "A", "B", "C", "D")
    c.save("logic")

    c = Circuit(0x44)
    binary_inputs(c, ["A0", "B0", "A1", "B1"])
    for i in [0, 1]:
        a, b = f"A{i}", f"B{i}"
        c.gate("86", f"ne{i}", a, b)
        c.gate("04", f"eq{i}", f"ne{i}")
        c.gate("08", f"gt{i}", a, f"ne{i}")
    c.gate("08", "Ya=b", "eq0", "eq1")
    c.gate("08", "low", "eq1", "gt0")
    c.gate("32", "Ya>b", "gt1", "low")
    c.gate("02", "Ya<b", "Ya=b", "Ya>b")
    c.probe("Ya=b", "Ya>b", "Ya<b")
    c.save("comparator")

    c = Circuit(0x44)
    binary_inputs(c, ["A0", "B0"])
    c.pulse("C0", [(0, 1), (0.2, 0), (0.4, 1), (0.6, 0)])
    c.pulse("A1", [(0, 0), (0.4, 1)])
    c.pulse("B1", [(0, 1), (0.25, 0), (0.55, 1)])
    c.pulse("ADD/SUB", [(0, 0), (0.45, 1)])
    for i, carry in enumerate(["C0", "Carry_F0"]):
        a, b = f"A{i}", f"B{i}"
        c.gate("86", f"Sum_H{i}", a, b)
        c.gate("08", f"Carry_H{i}", a, b)
        c.gate("86", f"Sum_F{i}", f"Sum_H{i}", carry)
        c.gate("08", f"extra{i}", carry, f"Sum_H{i}")
        c.gate("32", f"Carry_F{i}", f"extra{i}", f"Carry_H{i}")
    c.probe("Sum_H0", "Carry_H0", "Carry_H1", "Sum_F0", "Carry_F0", "Sum_F1", "Carry_F1",
            "Sum_H1", "A0", "B0", "C0", "A1", "B1", "ADD/SUB")
    c.save("full-adder")


def selector(mux):
    c = Circuit(0x44)
    binary_inputs(c, "AB", 100, 9)
    c.pulse("~G~", [(0, 0), (0.4, 1)], flag=1, label="#03,~G~")
    for pin in ["A", "B", "~G~"]:
        c.gate("04", "!" + pin, pin)
    for pin in ["A", "B"]:
        c.gate("04", "+" + pin, "!" + pin)
    for i in range(4):
        channel = f"C{i}"
        if mux:
            c.pulse(channel, [(0, 1), ((i + 1) / 10, 0)], label=f"PSG,{channel}")
        else:
            c.pulse(channel, [(0, i % 2)])
        pins = ["+A" if i & 1 else "!A", "+B" if i & 2 else "!B", "!~G~"]
        if mux:
            pins.append(channel)
        c.gate("20" if mux else "10", f"Y{i}", *pins)
    if mux:
        c.gate("20", "Y", "Y0", "Y1", "Y2", "Y3")
        c.probe("Y")
    c.probe("Y0", "Y1", "Y2", "Y3", "A", "B", "~G~", "C0", "C1", "C2", "C3")
    c.save("mux" if mux else "demux")


def feedback():
    c = Circuit(0x42)
    c.pulse("Set", [(0, 1), (0.1, 0), (0.3, 1), (0.5, 0), (0.6, 1)])
    c.pulse("Reset", [(0, 0), (0.01, 1), (0.3, 0), (0.6, 1)])
    c.gate("00", "Q1", "Set", "~Q1~")
    c.gate("00", "~Q1~", "Reset", "Q1")
    c.probe("Q1", "~Q1~")
    c.save("rs")

    c = Circuit(0x42)
    c.clock("#16", 53, at=(13, 40))
    c.add(0x204, "CK", nets=["#16"])
    c.add(0x204, "CK", nets=["clock"], at=(30, 18))
    c.gate("10", "inv", "clock", "clock", "clock", at=(17, 42))
    c.add(0x204, "~CK~", nets=["inv"], at=(23, 44))
    c.add(0x204, "~CK~", nets=["remote"], at=(30, 43))
    c.add(0x205, "CK", nets=["clock"])
    c.pulse("pattern", [(0, 0)] + [(i / 10, i % 2) for i in range(16)], repeat=0x80000006)
    c.pulse("repeat", [(0, 0)] + [(i / 10, i % 2) for i in range(8)], repeat=1)
    c.pulse("H", [(0, 1)])
    c.pulse("Enable", [(0, 0), (0.2, 1)])
    c.gate("00", "~R1~", "Q2", "Enable")
    c.gate("00", "Q1", "~Q1~", "H")
    c.gate("00", "~Q1~", "Q1", "~R1~")
    c.gate("00", "Q2", "~Q2~", "H")
    c.gate("00", "~Q2~", "Q2", "H")
    c.gate("00", "pattern_off", "pattern", "H")
    c.gate("00", "repeat_off", "repeat", "H")
    c.gate("10", "sense", "remote", "pattern_off", "repeat_off")
    c.gate("10", "mask", "sense", "H", "clock")
    for channel in ["Q1", "~Q1~", "Q2", "~Q2~", "pattern", "repeat"]:
        c.add(0x204, channel, nets=[channel])
        c.add(0x204, channel, nets=["copy" + channel])
    c.add(0x204, "H", nets=["H"])
    c.add(0x204, "mask", nets=["mask"])
    c.probe("Q1", "~Q1~", "Q2", "~Q2~", "~R1~")
    c.save("feedback")


def records():
    # Parser-only coverage: vary revisions separately from logical operation.
    for version in [0x39, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47]:
        c = Circuit(version)
        if version != 0x43:
            c.level("High")
        if version not in [0x39, 0x43]:
            c.switch("Select", True)
        if version in [0x42, 0x44, 0x45]:
            c.level("Rail", {0x42: 5, 0x44: 10, 0x45: 3.3}[version], supply=True)
        if version >= 0x41:
            c.pulse("Data", [(0, 0), (0.25, 1)], reference="")
            if version != 0x47:
                c.clock("Time", 8, reference="")
        if version in [0x42, 0x44, 0x46]:
            c.probe("Monitor", tag=0x661)
        if version >= 0x44:
            c.probe("Sample", tag=0x662, option=version & 1)
        c.save(f"rev-{version:x}")

    for version in [0x46, 0x47]:
        c = Circuit(version)
        inner = Circuit(version)
        for part in ["HC" + suffix for suffix in GATES] + ["LS08", "21"]:
            inner.gate(part, "", turns=1 + len(inner.records) % 3, mirror=len(inner.records) % 2)
        for i in range(4):
            inner.chip(0x5F8, "SN74HC74", f"FF{i}", [])
        inner.chip(0x5F8, "SN7474", "TTL", [])
        if version == 0x46:
            inner.chip(0x5F0, "SN74100", "Latch", [])
        c.embed(inner)
        c.save(f"nested-{version:x}")

    for version, reference in [(0x44, "GND"), (0x46, "GND"), (0x47, "Gnd"), (0x46, "DGND")]:
        c = Circuit(version)
        inner = Circuit(version)
        inner.pulse("Data", [(0, 0), (0.25, 1)], reference=reference)
        if version == 0x46:
            inner.clock("Time", 9, reference=reference)
        c.embed(inner)
        c.save(f"named-{reference.lower()}-{version:x}")

    for version in [0x42, 0x44]:
        c = Circuit(version)
        c.pulse("Edge", [(0, 1), (1e-8, 0), (1e-8, 1)])
        c.save(f"coincident-{version:x}")

    c = Circuit(0x42)
    c.clock("Clock 1", 200000, start=1e-5, end=1e-4, at=(19, 51))
    c.clock("Clock2", 300000, start=110e-6, end=210e-6, duty=0.3, at=(24, 51))
    for label, net, x in [("Clk2", "Clock2", 24), ("Clk1", "Clock 1", 19)]:
        c.add(0x662, label, bytes(6) + short(""), [net], at=(x, 51), turns=1)
    c.pulse("Legacy", [(1, 1), (0.001, 0)])
    c.probe("Legacy", tag=0x662)
    c.save("clocks")

    c = Circuit(0x44)
    c.pulse("Legacy", [(1, 0)])
    c.clock("Clock", 53)
    c.save("placeholder")
    c = Circuit(0x44)
    c.clock("Reverse", 21.11111, after=1)
    c.save("after-high")
    c = Circuit(0x42)
    c.clock("Reference", 103)
    c.gate("11", "a")
    c.gate("11", "b")
    c.save("reference")

    c = Circuit(0x44)
    for i in range(4):
        c.add(0x661, "Invalid", bytes([i + 2]) + bytes(5) + short(""))
    c.save("unsupported")
    c = Circuit(0x44)
    for i in range(4):
        c.chip(0x5F8, "SN74LS74", f"D{i}", [])
        for gate in ["08", "08", "32"]:
            c.gate(gate, "", turns=1)
    c.save("rotated")
    c = Circuit(0x46)
    for i in range(4):
        c.chip(0x5F8, "SN74HC74", f"D{i}", [], package="DIL14 (74HC74)" if i < 2 else "",
               unit=i + 1 if i < 2 else 1)
    c.save("hc-register")


def packages():
    c = Circuit(0x44)
    c.add(0x256, "", turns=2, mirror=True)
    c.save("mirrored-opamp")

    c = Circuit(0x44)
    for swapped in [False, True]:
        assignments = {9: 10, 10: 9} if swapped else {}
        row = "".join(f"{n}:{assignments.get(n, n)}," for n in range(1, 15))
        c.gate("00", "", package="DIP14 (QuadNand)", unit=3, swaps=[row])
    c.save("permutations")

    for packaged in [False, True]:
        c = Circuit(0x46)
        c.add(0x256, "Stage", at=(36, 25), nets=["a", "b", "y", "v+", "v-"],
              package="DIP8 (UA741)" if packaged else "")
        if packaged:
            c.add(0x222, "Vout", at=(51, 19), turns=3, nets=["y", "gnd"],
                  package="PAIR (Volts)")
        c.save("opamp-pads" if packaged else "opamp")
    for n in [1, 3]:
        c = Circuit(0x44)
        for i in range(n):
            c.add(0x223, f"Id{i+1}", at=(16+8*i, 26), turns=i+1,
                  nets=[f"in{i}", f"out{i}"], package="PAIR (Current)")
        c.save(f"current-{n}")


if __name__ == "__main__":
    save_pins()
    records()
    packages()
    adder("adder", 0x42)
    adder("adder-wide", 0x44)
    adder("adder-low", 0x44, fixed_low=True)
    adder("adder-hc", 0x42, "HC")
    bus_output()
    sn74190_bus()
    native_half_adder()
    native_half_adder(True)
    switches()
    shift(False)
    shift(True)
    counter()
    synchronous()
    ripple("ripple", 16, True)
    ripple("binary", 16, False)
    ripple("decade", 10, False)
    mixed_storage()
    gates()
    selector(False)
    selector(True)
    feedback()
