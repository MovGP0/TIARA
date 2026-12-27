import { expect, type Page } from "@playwright/test";
import { join } from "node:path";
import { fixture } from "./measurementOptions";
import type { HardwareAction, HardwareInfo } from "../../src/measurement-options/types";

export const commands = [
  ["FunctionGenerator", "mnFGReal"], ["Voltmeter", "mnDMMReal"], ["XYRecorder", "mnXYRecReal"],
  ["Oscilloscope", "mnSCPReal"], ["SignalAnalyzer", "mnSAReal"], ["SpectrumAnalyzer", "mnSPAReal"],
  ["NetworkAnalyzer", "Real1"], ["LogicAnalyzer", "mnLAReal"], ["DigitalSignalGenerator", "mnDSGReal"],
];

export const first = "USB\\EXAMPLE\\LAB-A";
export const second = "USB\\EXAMPLE\\LAB-B";
export const name = "TINALab II Multifunction PC Instrument";
export const empty = "No TINALab II or LabXplorer USB device was found.";
export const lost = "The reserved device is no longer available. Its reservation was released.";
export const stale = "The hardware reservation changed. Refresh the device list.";
export const staleCard = "The active testcard changed. Refresh HW Setup.";

// Test double for the Windows hardware commands. Neither discovery nor
// reservation contacts Windows or a physical instrument in the browser suite.
export class Hardware
{
  devices: HardwareInfo["devices"] = [first, second].map(id => ({ id, name, unavailable: null }));
  calls: HardwareAction[] = [];
  session: HardwareInfo["session"] = null;
  testcardName = "";
  activeCard: NonNullable<HardwareInfo["testcard"]>["active"] = null;
  openError = "";
  closeError = "";
  wrongCard = false;
  private cardGeneration = 0;
  wrongOwner = false;
  wrongReservation = false;
  discoveryError = "";
  advertised = "";
  hold = Promise.resolve();
  private generation = 0;
  private owner = "";

  release() { this.session = null; this.activeCard = null; }

  private status(owner: string, notice: string | null = null): HardwareInfo
  {
    if (this.discoveryError)
    {
      this.release();
      notice = "Hardware discovery failed. " + this.discoveryError;
    }
    if (this.session && !this.devices.some(d => d.id === this.session?.id && !d.unavailable))
    {
      this.release();
      notice = lost;
    }
    const unavailable = this.session ? "No compatible measurement service is installed." : "No device is reserved.";
    const session = this.wrongReservation && this.session ? { ...this.session, token: "other-token" } : this.session;
    return { owner: this.wrongOwner ? "99:[]" : owner, session, devices: this.discoveryError ? [] : this.devices,
      testcard: this.session && this.testcardName ? { active: this.activeCard } : null,
      notice: notice ?? (this.devices.length ? null : empty), services: commands.map(([, command]) =>
        ({ command, unavailable: this.session && command === this.advertised ? null : unavailable })) };
  }

  setup(owner: string)
  {
    this.owner = owner;
    return this.status(owner);
  }

  async command(action: HardwareAction)
  {
    this.calls.push(action);
    const { owner } = action;
    if (owner !== this.owner) { throw new Error("Missing hardware setup for this owner."); }
    await this.hold;
    if (this.discoveryError || action.type === "refresh") { return this.status(owner); }
    if (action.type === "connect")
    {
      const device = this.devices.find(d => d.id === action.id);
      if (this.session) { throw new Error("Release the reserved device before selecting another one."); }
      if (!device || device.unavailable) { throw new Error(device?.unavailable ?? "Device not found. Refresh the device list."); }
      this.session = { id: device.id, token: "fixture-" + ++this.generation };
      return this.status(owner);
    }
    if (!this.session || this.session.token !== action.token) { throw new Error(stale); }
    if (action.type === "information")
    { return this.status(owner, name + " · " + this.session.id + " · Windows reports the USB driver is running."); }
    if (action.type === "openTestcard")
    {
      if (!this.testcardName) { throw new Error("The reserved device has no testcard service."); }
      if (this.activeCard) { throw new Error("A testcard is already open for this schematic."); }
      if (this.openError) { throw new Error(this.openError); }
      if (this.devices.some(d => d.id === this.session?.id && !d.unavailable))
      { this.activeCard = { name: this.testcardName, token: "card-" + ++this.cardGeneration }; }
      return this.status(owner);
    }
    if (action.type === "closeTestcard")
    {
      if (!this.activeCard || this.activeCard.token !== action.cardToken) { throw new Error(staleCard); }
      if (this.closeError) { throw new Error(this.closeError); }
      this.activeCard = this.wrongCard ? { token: "other-card", name: "Unexpected replacement" } : null;
      return this.status(owner);
    }
    this.release();
    return this.status(owner, "Reservation released.");
  }
}

export async function setup(page: Page, openOptions = true)
{
  const driver = new Hardware();
  const options = await fixture(page, driver);
  const { open, dialog } = options;
  if (openOptions) { await open(); }
  const region = dialog.getByRole("region", { name: "Hardware setup" });
  const button = (label: string) => region.getByRole("button", { name: label, exact: true });
  const device = region.getByRole("combobox", { name: "USB device" });
  const status = region.getByLabel("Reservation", { exact: true });
  const reserve = button("Reserve for this schematic");
  const release = button("Release");
  const refresh = button("Refresh");
  const information = button("HW Information");
  const discover = async () =>
  {
    await options.setup.click();
    await expect(region).toBeVisible();
  };
  const connect = async (id: string) =>
  {
    await device.selectOption(id);
    await reserve.click();
    await expect(status).toHaveText("Reserved for this schematic");
  };
  const capture = async (file: string) =>
  {
    const directory = process.env.TIARA_HW_SCREENSHOTS;
    if (!directory) { return; }
    await page.mouse.move(0, 0);
    await dialog.screenshot({ path: join(directory, file + ".png") });
  };
  return { ...options, driver, region, device, status, reserve, release, refresh, information, discover, connect, capture };
}
