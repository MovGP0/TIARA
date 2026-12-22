import { expect, test } from "@playwright/test";
import { parseQuantity, quantity, readingText } from "../src/instruments/controls/units";

test("readings promote rounded values across SI prefixes without losing the sign", () =>
{
  expect(readingText(0, "A")).toBe("0 A");
  expect(readingText(-0, "V")).toBe("0 V");
  expect(readingText(999.9994, "Ω")).toBe("999.999 Ω");
  expect(readingText(999.9999, "Ω")).toBe("1 kΩ");
  expect(readingText(-0.9999999, "V")).toBe("-1 V");
  expect(readingText(0.0009999999, "A")).toBe("1 mA");
  expect(readingText(-1.234567e-12, "F")).toBe("-1.23457 pF");
  expect(readingText(2.2e-6, "H")).toBe("2.2 µH");
  expect(readingText(3e-18, "F")).toBe("3 aF");
  expect(readingText(5e24, "Ω")).toBe("5 YΩ");
  expect(readingText(1e-8, "")).toBe("1e-8");
  expect(readingText(Number.MIN_VALUE, "V")).toBe("4.94066e-324 V");
  expect(readingText(Number.MAX_VALUE, "A")).toBe("1.79769e+308 A");
  for (const invalid of [NaN, Infinity, -Infinity]) { expect(readingText(invalid, "V")).toBe("—"); }
});

test("editable quantities preserve more precision than their readouts", () =>
{
  const hz = 999.9999999;
  expect(readingText(hz, "Hz")).toBe("1 kHz");
  expect(parseQuantity(quantity(hz, "Hz"), "Hz")).toBe(hz);
  for (const value of [2e-30, 2e-15, 2e-6, 2e3, 2e30])
  {
    expect(parseQuantity(quantity(value, "Hz"), "Hz")).toBe(value);
  }
});
