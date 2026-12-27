import type { MenuActions } from "../referenceMenus";

export const serviceNames: Record<string, string> = {
  mnFGReal: "Function Generator",
  mnDMMReal: "Multimeter",
  mnXYRecReal: "XY Recorder",
  mnSCPReal: "Oscilloscope",
  mnSAReal: "Signal Analyzer",
  mnSPAReal: "Spectrum Analyzer",
  Real1: "Network Analyzer",
  mnLAReal: "Logic Analyzer",
  mnDSGReal: "Digital Signal Generator",
};

// A provider may advertise a service before TIARA has its live instrument
// handler. Discovery and reservation must never turn on a simulated substitute.
export const realTimeMenuActions: MenuActions = Object.fromEntries(
  Object.keys(serviceNames).map(id => [id, {
    disabled: true, reason: "Live measurement is unavailable. Check T&M Options → HW Setup for device status.",
  }]),
);
