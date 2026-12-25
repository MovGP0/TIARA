"""Generate original minimal OBSS examples for TIARA's public regression tests.

Run with Python 3. No installation, repository outside this one, or saved
circuit is consulted. All coordinates below are in editor grid squares.
"""
from pathlib import Path
from struct import pack
import zlib


def record(tag, version, data):
    return pack("<HHI", tag, version, len(data)) + data


def short(value):
    encoded = value.encode("latin1") + b"\0"
    return bytes([len(encoded)]) + encoded


def wide(value):
    encoded = value.encode("utf-16le")
    return pack("<I", len(encoded) // 2) + encoded


def circuit(*records, compressed=False):
    desc = b"".join(map(short, ["Circuit Description", "V1.10", "", "", "TIARA", ""]))
    preamble = b"OBSS\x1a\x01" + bytes(5) + record(2, 0, desc + pack("<I", compressed))
    payload = b"".join(records) + record(0xff, 0, b"")
    return preamble + (zlib.compress(payload) if compressed else payload)


def point(x, y):
    return pack("<hh", x * 8, y * 8)


def wire(x, y, end_x, end_y, name=""):
    ends = point(x, y) + point(end_x, end_y)
    style = bytes(4) + b"\x01\0+\0\xff\xff"
    return record(0x100, 0x16, ends + b"\x02\0" + ends + style
                  + short(f"w{x}_{y}_{end_x}_{end_y}") + short(name) + bytes(5))


def component(tag, label, x, y, body, v=0x44, orientation=0):
    caption = wide(label) if v >= 0x44 else short(label)
    return record(tag, v, point(x, y) + bytes(4) + bytes([orientation]) + caption + body)


def ground(x, y, v=0x44):
    return record(0x203, v, point(x, y) + bytes(5) + bytes([int(v == 0x34)]) + short("common").ljust(81, b"\0"))


def header(v=0x44, direction=0, package="", uid="sample", mirror=False, unit=1):
    """Common property block, ending with the first parameter state."""
    data = bytes([direction, mirror]) + bytes(1 if v < 0x36 else 4)
    if v >= 0x34:
        data += short(uid)
    data += short(package) + bytes(v >= 0x35)
    data += bytes(5) + bytes(22 if v < 0x2a else 2)
    if v >= 0x24:
        data += bytes(4) + bytes(v >= 0x35)
    if v >= 0x25:
        data += pack("<I", unit)
    if v >= 0x34:
        data += bytes(5)
    if v >= 0x27:
        data += bytes(21)
    if v >= 0x28:
        data += short("")
    if v >= 0x2b:
        data += bytes(4)
    if v >= 0x2c:
        data += bytes(2)
    if v >= 0x40:
        data += short("")
    if v >= 0x46:
        data += bytes(1)
    if v >= 0x47:
        data += bytes(5)
    return data + bytes([1]) * int(v >= 0x35)


def scalar(n, text=None, v=0x44, option=None):
    raw = pack("<d", n)
    if option is not None:
        raw += bytes([option])
    if v >= 0x43:
        value = (str(n) if text is None else text).encode("ascii") + b"\0"
        raw += pack("<H", len(value)) + value
    return raw


def passive(label, x, y, n, text=None, *, v=0x44, direction=0, package="", tag=None,
            startup=0, disabled=False, tolerance=0, loss=0, uid=None, fault=0, temp=0):
    tag = tag or {"R": 0x20a, "C": 0x20b, "L": 0x20c}[label[0]]
    state = bytes(v >= 0x35)
    zero = state + scalar(0, v=v)
    data = header(v, direction, package, uid or label)
    data += scalar(n, text, v) + pack("<fB", tolerance, 0)
    if tag == 0x20a and v >= 0x2d:
        data += state + scalar(100, v=v)
    if tag == 0x20b:
        data += state + scalar(loss or 1e6, '0' if not loss else None, v, int(loss == 0))
    if tag == 0x20c:
        data += state + scalar(loss, None, v)
    if tag != 0x20a and v >= 0x34:
        data += state + scalar(startup, None, v, int(disabled) if v >= 0x40 else None)
    if tag not in (0x226, 0x227):
        data += state + bytes([temp]) + zero * (4 if tag == 0x20a else 3)
        if v >= 0x34:
            data += zero * (1 if tag == 0x20a else 2)
    return component(tag, label, x, y, data + state + bytes([fault]), v)


def save(name, *records, compressed=False):
    path = Path(__file__).with_name(name + ".tsc")
    path.write_bytes(circuit(*records, compressed=compressed))


def signal(mode, *params, v=0x44):
    data = bytes([mode]) + pack("<" + "d" * len(params), *params)
    if v >= 0x43:
        data += b"".join(scalar(n)[8:] for n in params)
    return data


def source(label, x, y, dc, *, tag=0x20f, direction=0, v=0x44, wave=None, resistance=0,
           uid=None, orientation=0, enabled=True):
    state = bytes(v >= 0x35)
    data = header(v, direction, uid=uid or label) + scalar(dc, v=v)
    if wave is not None:
        data += state + wave
    if wave is None or v >= 0x34:
        option = int(resistance == 0) if tag in (0x20e, 0x210) else None
        data += state + scalar(resistance, None, v, option)
    data += state + bytes([not enabled])
    if wave is not None and v >= 0x45:
        data += bytes(2)
    return component(tag, label, x, y, data + state + b"\0", v, orientation)


def marker(x, y, end_x, end_y, label, output=True):
    data = point(x, y) + bytes(5) + wide(label)
    data += pack("<h", 0 if output else -1) + point(end_x, end_y)
    return record(0x102 if output else 0x101, 0x11 if output else 0x12, data)


def sweep(points=40, start=1e4, stop=1e6, v=0x15):
    length, a, b, spacing = {0x15: (91, 8, 40, 89), 0x14: (83, 8, 40, 81),
                             0x12: (63, 6, 30, None)}[v]
    data = bytearray(length)
    data[:2] = pack("<H", points)
    data[a:a+8] = pack("<d", start)
    data[b:b+8] = pack("<d", stop)
    if spacing:
        data[spacing] = 1
    return record(0xf282, v, data)


def designer(v=0x15, populated=True):
    entries = bytes(4)
    if populated:
        name = (wide if v >= 0x15 else short)("Gain")
        entries = pack("<I", 1) + name + bytes(4)
    data = entries + bytes(4) + wide("Test") + bytes(5)
    return record(0xf401, v, data + (wide("") if v >= 0x15 else b""))


def description(single_variant=False):
    return record(0x200, 0x18, short("$Circuit$") + pack("<HhI", 0, -1, single_variant)
                  + bytes(18 if single_variant else 0) + bytes(4)
                  + pack("<d", -1.0) + short("") + bytes(16))


def settings(v=0x24, temperature=27, shunt=0, initial=False, step=0):
    width = {0x14: 216, 0x15: 232, 0x19: 248, 0x20: 264, 0x22: 280, 0x23: 400, 0x24: 400}
    values = [0.0] * (width[v] // 8)
    values[0] = temperature
    values[5] = 1e-12
    values[22] = step
    if len(values) > 29:
        values[29] = shunt
    if len(values) > 40:
        values[40] = int(initial)
    return record(0xf28c, v, pack(f"<{len(values)}d", *values) + bytes(4 if v >= 0x22 else 0))


def transient(stop, initial=1, draw=True, method=2, order=2):
    data = bytes([1, 2, draw, initial])
    if method:
        data += bytes([method, order])
    return record(0xf283, 0x12 if method else 0x11, data + pack("<ddd", 0, stop, stop))


def steps(style):
    parallel = style in ("parallel", "separate")
    mode = bytearray(57)
    mode[0], mode[10], mode[12] = 2, parallel, style == "separate"

    def axis(index, unit, start, stop, count):
        return pack("<iB3xddHB", index, 1, start, stop, count, 0) + short(unit) + bytes(2)

    axes = [axis(4, "Ohm", 100, 300 if parallel else 1100, 3)]
    if parallel:
        axes.append(axis(2, "F", 500e-12, 2e-9, 3))
    elif style == "combined":
        axes.append(axis(2, "F", 100e-12, 1e-9, 2))
    return record(0xf280, 0x19, mode), record(0xf287, 0x12, pack("<H", len(axes)) + b"".join(axes))


def subcircuit():
    # Two instances of a ladder test ownership of independently edited children.
    body = b"OBSS\x1a\x01" + bytes(5) + description()
    body += b"".join(passive(f"R{i}", 5*i, 3, 10*i) for i in range(1, 13))
    body += record(0xff, 0, b"")
    return pack("<I", len(body)) + body


def pwl(rows):
    return b"\x09" + pack("<ii", 0, len(rows)) + b"".join(short(row) + bytes(4) for row in rows)


def identity(width, v=0x44, package=""):
    """Use different identifier lengths to exercise nonuniform property offsets."""
    return "T_".ljust(width - len(header(v, package=package, uid="")), "x")


def networks():
    for style in ["rlc", "rlc-compressed", "parallel", "combined", "separate", "numeric"]:
        v = 0x42 if style == "numeric" else 0x44

        def part(label, x, value, text, width, direction=0):
            package = f"{label}0805 ({label})"
            return passive(label, x, 19, value, text, direction=direction, v=v,
                           tolerance=10, package=package, uid=identity(width, v, package))

        # Axis indices count components backwards, independently of wires.
        save(style, description(),
             source("Source", 19, 19, 0, tag=0x211, direction=3, wave=signal(4, 1, 1e5, 0)),
             part("R", 19, 300 if style == "numeric" else 100, "100", 104),
             part("L", 26, 1e-3, "1m", 105), part("C", 33, 1e-9, "1n", 110, 3),
             ground(19, 24),
             component(0x205, "Out", 33, 19, header(uid="tap") + bytes(3)),
             wire(24, 19, 26, 19), wire(31, 19, 33, 19), wire(19, 24, 33, 24),
             sweep(), *steps(style), settings(step=100 * 1e-9), transient(2e-3),
             compressed=style in ("combined", "rlc-compressed"))

    save("divider", description(True),
         source("VS1", 10, 15, 10, direction=3, orientation=3, uid=identity(97)),
         passive("R1", 15, 12, 2), passive("R2", 22, 12, 8),
         wire(10, 15, 10, 12), wire(10, 12, 15, 12), wire(20, 12, 22, 12),
         wire(22, 9, 22, 12), wire(27, 12, 33, 12),
         ground(10, 20), ground(33, 12), record(0xf280, 0x19, bytes(57)), settings(), designer(populated=False))
    save("active", source("Vs", 10, 10, 5, v=0x47, uid=identity(106, 0x47)),
         passive("R2", 15, 10, 330, v=0x47, uid=identity(110, 0x47)),
         sweep(), record(0xf407, 0x10, wide('<storage><config acview="2," extra="A&amp;B"/></storage>')))
    save("views", ground(3, 5), record(0xf407, 0x10, wide('<storage><config acview="0,2,"/></storage>')))
    save("tap", ground(49, 30), passive("R", 49, 25, 1000, direction=3),
         component(0x222, "Out", 49, 25, header() + bytes(3)), sweep(20, 100, 1e6))
    save("step", description(), source("U", 23, 20, 0, tag=0x211, direction=3, v=0x47,
                                      wave=signal(2, 1, 0, v=0x47)),
         passive("L", 23, 20, 1e-3, "1m"), passive("R", 28, 20, 1000, "1k", direction=3),
         ground(23, 25), wire(23, 25, 28, 25),
         marker(23, 20, 23, 25, "In", False), marker(28, 20, 28, 25, ""),
         transient(1.9999999999999998e-5), settings(step=1e10))
    save("legacy", source("U", 23, 30, 0, tag=0x211, v=0x32, wave=signal(7, 5, 1000, 0, v=0x32)),
         passive("R", 18, 20, 250, v=0x32), passive("C", 18, 20, 5e-7, v=0x32, direction=3),
         passive("L", 23, 20, 0.0625, v=0x32, direction=3),
         wire(23, 20, 26, 20), wire(26, 20, 26, 22), wire(18, 20, 16, 20),
         wire(16, 20, 16, 30), wire(16, 30, 23, 30), wire(28, 30, 33, 30), ground(33, 30),
         marker(23, 30, 28, 30, "", False), marker(18, 20, 23, 20, ""),
         sweep(v=0x12), transient(2e-3, method=None), settings(0x14, step=2))
    save("filter", source("Vin", 16, 29, 0, tag=0x211, direction=3, wave=signal(4, 1, 200, -90)),
         passive("R1", 16, 29, 159.23), passive("C1", 21, 34, 1e-6, "1u", direction=1),
         wire(16, 34, 21, 34), ground(16, 34), component(0x205, "Vout", 21, 29, header()), transient(0.01))
    save("rc", source("VG1", 26, 20, 0, tag=0x211, direction=3, v=0x42,
                      wave=signal(7, 1, 50, 0, v=0x42)),
         passive("R1", 26, 20, 1000, v=0x42),
         passive("C1", 31, 20, 1e-6, direction=3, v=0x42),
         component(0x206, "ROut", 26, 20, header(0x42, 1) + bytes(6), 0x42),
         component(0x206, "COut", 31, 20, header(0x42, 0) + bytes(6), 0x42),
         ground(26, 25), wire(26, 25, 31, 25), sweep(20, 1, 1e4), transient(.02))
    save("macro", description(), component(0x23a, "M1", 2, 2, subcircuit()),
         component(0x23a, "M2", 2, 8, subcircuit()))
    save("unsupported", component(0x20d, "K1", 10, 10, header()))


def storage():
    save("charged", passive("C1", 1, 2, 160e-9, tag=0x226, startup=1e-6),
         source("V1", 2, 8, 15, v=0x42))
    save("energy-c", passive("C1", 5, 5, 1e-6, v=0x42, tag=0x226, startup=6))
    save("energy-l", passive("L2", 5, 5, 0.52, v=0x42, tag=0x227, startup=0.1))
    save("preset", passive("L1", 5, 5, 12.7, tag=0x227, startup=0.1),
         settings(0x23, shunt=1e-12))
    save("disabled", passive("C1", 2, 2, 220e-6, tag=0x226, disabled=True))
    save("secondary", passive("C3", 5, 5, 1e-6, loss=1000),
         passive("L1", 5, 10, 0.01, loss=2))
    save("temperature", passive("C18", 1, 5, 1e-6, temp=1), passive("Linj", 5, 5, 1, temp=1))
    save("fault", passive("C1", 1, 5, 1e-6, fault=1))
    save("tolerance", passive("R1", 5, 10, 5100, "5.1k", tolerance=5))
    for label, v, initial in [("C2", 0x34, 0), ("Cf", 0x35, 12), ("Cc1", 0x36, .42),
                              ("L1", 0x37, .25), ("C14", 0x39, 5), ("L1", 0x39, 9.5)]:
        save(f"legacy-{v:x}-{label.lower()}", passive(label, 3, 5, .001, v=v, startup=initial),
             ground(3, 10, v=0x34))

    def catalog(tag, part, vendor=None, params=False):
        data = short(part) + short("Standard") + bytes([vendor is not None])
        if vendor:
            data += pack("<I", 1) + short("Lab") + bytes(4) + short(vendor)
        data += bytes([params]) + (b"\x02\0AB" if params else b"") + bytes(1)
        return component(tag, "DUT", 1, 1, header() + data + b"suffix")
    save("catalog", catalog(0x22e, "Timer"), catalog(0x241, "Diode", "Devices"),
         catalog(0x22d, "LED"), catalog(0x22d, "LED", params=True))


def configurations():
    for v in [0x15, 0x19, 0x20, 0x22]:
        save(f"settings-{v:x}", ground(10, 10, 0x34), settings(v))
    save("cold", ground(0, 0), settings(temperature=-55))
    save("initial", ground(0, 0), settings(initial=True))
    save("design", passive("R", 5, 5, 1000), designer(0x14))
    save("zero", passive("R", 1, 1, 1), transient(.002, 0), compressed=True)
    save("saved", ground(1, 1), transient(10e-6, 2))
    save("trap", ground(1, 1), transient(500e-6, draw=False, method=1))
    save("gear", ground(1, 1), transient(50e-6, order=3))


def generators():
    def vg(label, wave, dc=0, v=0x44, resistance=0):
        return source(label, 6, 8, dc, tag=0x211, direction=3, v=v, wave=wave, resistance=resistance)

    def ig(label, wave, dc=0, v=0x44, direction=3):
        return source(label, 14, 8, dc, tag=0x210, direction=direction, v=v, wave=wave)

    def loaded(name, generator, *extra):
        save(name, generator, passive("R1", 10, 8, 1000, direction=3), ground(6, 13),
             wire(6, 8, 10, 8), wire(6, 13, 10, 13), *extra)

    save("current", source("I1", 1, 2, 2, v=0x42, tag=0x20e, direction=1, uid=identity(98, 0x42)),
         ig("Ig, ", signal(4, 1, 50, 0, v=0x42), .03, v=0x42),
         ig("IB", signal(2, 1, 0), 1e-4, direction=1), source("V", 2, 3, 5, direction=2))
    save("pulse", vg("", signal(1, 1, 1e-9)), transient(1e-8, 0, False))
    save("pulses", ig("Is", signal(1, .01, 1e-8)), vg("Vsw2", signal(1, -4, 10e-6)),
         vg("Vin", signal(1, 0, 0)))
    loaded("pulse-width", vg("Source:1", signal(1, 1, 10e-6)), transient(20e-6))
    loaded("pulse-load", vg("Source", signal(1, 1, 10e-6)), transient(20e-6))
    loaded("square", vg("", signal(5, 1, 1000, 0, v=0x42), v=0x42), transient(.003))
    loaded("square-edge", vg("VG", signal(5, 2.5, 10, .001, v=0x42), 2.5, v=0x42))
    loaded("triangle", vg("IN", signal(6, 2, 50, v=0x42), 2, v=0x42),
           component(0x5ef, "G", 22, 3, header()), transient(.055))
    save("input-step", vg("VG1", signal(3, -.4, 0, 1e-8, .001, 1e-8, 1e-8, .002, 1e-8, .0005), 1.2))
    save("load-step", ig("ILoad", signal(3, .045, 0, 1e-6, .001, 1e-6, 1e-6, .005, 1e-6, .001), .005))
    save("general", vg("VG", signal(3, 1, 0, 1e-6, 9e-6, 1e-6, 1e-6, 17e-6, 1e-6, 1e-6,
                                  v=0x42), v=0x42), ground(6, 13),
         component(0x23a, "M1", 20, 20, subcircuit()), wire(6, 8, 10, 8),
         passive("R1", 10, 8, 1000, direction=3), transient(50e-6))
    save("sine", vg("U1(IN)", signal(4, .5, 1000, -90, v=0x42), v=0x42))
    save("resistive", vg("VG1", signal(5, 1, 1000, 0), resistance=100))
    save("noise", vg("VG2", b"\x0b\0\1" + pack("<dd", 10, 5000), v=0x47))
    noise = b"\x0b\0\1" + pack("<dd", 8.628e-7, 1e9)
    save("dual-noise", ig("I1", noise, v=0x47), ig("I2", noise, v=0x47))
    save("envelopes", vg("Trigger", signal(2, 1, .002)), vg("Triangle", signal(6, 2, 50)),
         vg("1V,1kHz", signal(7, 1, 1000, 0)), vg("Vg", b"\x08" + bytes(20)),
         vg("Vin", b"\x0a\0" + wide("example.wav") + pack("<d", 1)))
    rows = ["TIME_SCALE_FACTOR=1", "0 0"] + [f"{i*1000+t}u {y}m" for i in range(3)
                      for t, y in [(250, 1), (750, -1), (1000, 0)]]
    loaded("ramp", vg("VG1", pwl(rows), v=0x43), transient(.004))
    points = ["TIME_SCALE_FACTOR=5e-7", "VALUE_SCALE_FACTOR=1e-3"]
    points += [f"{i - int(i >= 100)} {i%101}" for i in range(3990)]
    save("scaled", vg("VG1:1", pwl(points)))


if __name__ == "__main__":
    networks()
    storage()
    configurations()
    generators()
