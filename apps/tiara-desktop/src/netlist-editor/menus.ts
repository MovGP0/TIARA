import type { Menu, MenuItem } from "../MenuBar.tsx";
import type { NetlistEditorController } from "./controller.ts";
import { netlistMenuReference } from "./menuReference.ts";
import type { NetlistMenuReference } from "./menuReference.ts";
import type { AnalysisRequest, NetlistPrintRequest, NetlistPrinterSetupRequest } from "./types.ts";

interface Action
{
  enabled: () => boolean;
  run: () => void;
  reason?: () => string;
  checked?: () => boolean;
  shortcut?: string;
}
export interface NetlistMenuBindings
{
  controller: NetlistEditorController;
  acNodal: () => void;
  copy: () => void;
  cut: () => void;
  paste: () => void;
  search: (mode: "find" | "replace") => void;
  options: () => Promise<void>;
  mode: () => Promise<void>;
  printerSetup: (request: NetlistPrinterSetupRequest) => Promise<void>;
  print: (request: NetlistPrintRequest) => Promise<void>;
}

function unavailable(entry: NetlistMenuReference): string
{
  return `${entry.label.replace(/\.\.\.$/, "")} is not available for netlist text yet.`;
}

/** The full reference menu; active entries share the controller's live guards. */
export function netlistMenus(bindings: NetlistMenuBindings): Menu[]
{
  const { controller } = bindings;
  const available = () => controller.canSelectAll;
  const undo = () =>
  {
    const state = controller.getSnapshot();
    return available() && !state.info.readOnly && (state.info.canUndo || state.pendingEdits > 0 || state.body !== state.info.text);
  };
  const analyze = (request: AnalysisRequest): Action => ({
    enabled: available, run: () => { void controller.analyze(request); },
  });
  const actions: Record<string, Action> = {
    MIACMultisineAnalysis: analyze({ family: "harmonic", settings: { kind: "acMultisine" } }),
    MIACVectorDiagram: analyze({ family: "harmonic", settings: { kind: "acVectorDiagram" } }),
    MIACTimeFunction: analyze({ family: "harmonic", settings: { kind: "acTimeFunction" } }),
    MISteadyStateSolver: analyze({ family: "periodic", settings: { kind: "steadyState" } }),
    MIFourierSeries: analyze({ family: "periodic", settings: { kind: "fourierSeries" } }),
    MIFourierSpectrum: analyze({ family: "periodic", settings: { kind: "fourierSpectrum" } }),
    MIDigitalTransient: analyze({ family: "digital", settings: { kind: "digitalTransient" } }),
    MIDCResult: analyze({ family: "symbolic", settings: { kind: "dcSymbolicResult" } }),
    MISemisymbolicDCResult: analyze({ family: "symbolic", settings: { kind: "dcSemiSymbolicResult" } }),
    MIACResult: analyze({ family: "symbolic", settings: { kind: "acSymbolicResult" } }),
    MISemisymbolicACResult: analyze({ family: "symbolic", settings: { kind: "acSemiSymbolicResult" } }),
    MIACTransfer: analyze({ family: "symbolic", settings: { kind: "acTransfer" } }),
    MISemisymbolicACTransfer: analyze({ family: "symbolic", settings: { kind: "acSemiSymbolicTransfer" } }),
    MIPolesandZeros: analyze({ family: "symbolic", settings: { kind: "polesAndZeros" } }),
    MISemisymbolicTransient: analyze({ family: "symbolic", settings: { kind: "semiSymbolicTransient" } }),
    MINew: { enabled: available, run: () => controller.command({ type: "new" }) },
    MIOpen: { enabled: available, run: () => controller.command({ type: "openFile" }) },
    MISave: { enabled: available, run: () => controller.command({ type: "save" }) },
    MISaveAs: { enabled: available, run: () => controller.command({ type: "saveAs" }) },
    MIPrinterSetup: { enabled: () => controller.canPrinterSetup, run: () => controller.openPrinterSetup(bindings.printerSetup),
      reason: () => controller.getSnapshot().info.printerSetupAvailable ? "Finish the current editor operation first." : "Printer Setup requires Windows." },
    MIPrint: { enabled: () => controller.canPrint, run: () => controller.openPrint(bindings.print),
      reason: () => controller.getSnapshot().info.printAvailable ? "Finish the current editor operation first." : "Netlist printing requires Windows." },
    MIExit: { enabled: () => controller.canClose, run: () => controller.close(), shortcut: "Ctrl+F4" },
    MIUndo: { enabled: undo, run: () => controller.command({ type: "undo" }) },
    MICut: { enabled: () => controller.canCut, run: bindings.cut },
    MICopy: { enabled: () => controller.canCopy, run: bindings.copy },
    MIPaste: { enabled: () => controller.canPaste, run: bindings.paste,
      reason: () => controller.getSnapshot().info.pasteAvailable === false ? "The clipboard does not contain text." : "Paste requires available text and editable source." },
    MIDelete: { enabled: () => controller.canDelete, run: () => controller.deleteSelection() },
    MIACCalculateNodalVoltages: { enabled: available, run: bindings.acNodal },
    MINoiseAnalysis: { enabled: available, run: () => controller.noise() },
    MITransient: { enabled: available, run: () => { void controller.transient(); } },
    MIACTransferCharacteristic: { enabled: available, run: () => { void controller.acTransfer(); } },
    MITemperatureAnalysis: { enabled: available, run: () => { void controller.temperature(); } },
    MIDCTransferCharacteristic: { enabled: available, run: () => { void controller.dcTransfer(); } },
    MIDCCalculateNodalVoltages: { enabled: available, run: () => controller.calculateDcVoltages() },
    MIERC: { enabled: available, run: () => controller.checkRules() },
    MISetParameters: { enabled: () => available() && !controller.getSnapshot().info.readOnly,
      run: () => controller.openParameters(), reason: () => "Set Parameters requires editable source." },
    MICompile: { enabled: available, run: () => controller.compile() },
    MISelectAll: { enabled: available, run: () => controller.selectAll() },
    MIFind: { enabled: available, run: () => bindings.search("find") },
    MIReplace: { enabled: available, run: () => bindings.search("replace") },
    MISearchAgain: { enabled: () => controller.canSearchAgain, run: () => controller.searchAgain() },
    MIMode: { enabled: available, run: () => controller.openMode(bindings.mode) },
    MIOption: { enabled: available, run: () => controller.openOptions(bindings.options) },
    MIShowWarnings: { enabled: available, run: () => controller.toggleWarnings(), checked: () => !!controller.getSnapshot().info.warningsVisible },
    MINetlistEditor: { enabled: () => controller.canHelp, run: () => controller.help(),
      reason: () => controller.getSnapshot().info.helpAvailable ? "Finish the current editor operation first." : "No installed Windows help file was found." },
  };
  const known = new Set<string>();
  function build(entry: NetlistMenuReference): MenuItem
  {
    known.add(entry.id);
    if (entry.separator)
    {
      return { id: entry.id, label: "-", separator: true };
    }
    if (entry.children)
    {
      return { id: entry.id, label: entry.label, accelerator: entry.accelerator,
        disabled: !available(), children: entry.children.map(build) };
    }
    const action = actions[entry.id];
    if (!action)
    {
      return { id: entry.id, label: entry.label, accelerator: entry.accelerator, shortcut: entry.shortcut,
        disabled: true, reason: unavailable(entry) };
    }
    return { id: entry.id, label: entry.label, accelerator: entry.accelerator,
      shortcut: action.shortcut ?? entry.shortcut, disabled: !action.enabled(), checked: action.checked?.(), reason: action.reason?.(),
      run: () =>
      {
        if (action.enabled())
        {
          action.run();
        }
      } };
  }
  const menus = netlistMenuReference.map((root) =>
  {
    known.add(root.id);
    return { id: root.id, label: root.label, accelerator: root.accelerator, items: root.children!.map(build) };
  });
  for (const id of Object.keys(actions))
  {
    if (!known.has(id))
    {
      throw new Error(`Unknown Netlist Editor menu action: ${id}`);
    }
  }
  return menus;
}
