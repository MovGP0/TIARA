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

// Test double for the Windows hardware commands. Neither discovery nor
// reservation contacts Windows or a physical instrument in the browser suite.
export class Hardware
{
  devices: HardwareInfo["devices"] = [first, second].map(id => ({ id, name, unavailable: null }));
  calls: HardwareAction[] = [];
  session: HardwareInfo["session"] = null;
  wrongOwner = false;
  discoveryError = "";
  advertised = "";
  hold = Promise.resolve();
  private generation = 0;
  private owner = "";

  release() { this.session = null; }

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
    return { owner: this.wrongOwner ? "99:[]" : owner, session: this.session, devices: this.discoveryError ? [] : this.devices,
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
    this.release();
    return this.status(owner, "Reservation released.");
  }
}
