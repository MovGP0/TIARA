import type { Menu, MenuItem } from "../MenuBar.tsx";
import { netlistMenuModel, netlistMenuCommand } from "../wasm.ts";
import type { NetlistEditorController } from "./controller.ts";
import type { AnalysisRequest, NetlistEditorCommand, NetlistPrintRequest, NetlistPrinterSetupRequest } from "./types.ts";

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

function snapshot(controller: NetlistEditorController): string
{
  const { info, body, pendingEdits } = controller.getSnapshot();
  return JSON.stringify({
    available: controller.canSelectAll, pendingEdits, draftChanged: body !== info.text,
    readOnly: info.readOnly, canUndo: info.canUndo, warningsVisible: info.warningsVisible,
    cut: controller.canCut, copy: controller.canCopy, paste: controller.canPaste,
    pasteAvailable: info.pasteAvailable, delete: controller.canDelete, close: controller.canClose,
    searchAgain: controller.canSearchAgain, help: controller.canHelp, helpAvailable: info.helpAvailable,
    printerSetup: controller.canPrinterSetup, printerSetupAvailable: info.printerSetupAvailable,
    print: controller.canPrint, printAvailable: info.printAvailable,
  });
}

export function netlistMenus(bindings: NetlistMenuBindings): Menu[]
{
  const { controller } = bindings;
  const workflows = {
    printerSetup: () => controller.openPrinterSetup(bindings.printerSetup),
    print: () => controller.openPrint(bindings.print),
    close: () => controller.close(),
    cut: bindings.cut, copy: bindings.copy, paste: bindings.paste,
    deleteSelection: () => controller.deleteSelection(),
    acNodal: bindings.acNodal,
    noise: () => controller.noise(),
    transient: () => controller.transient(),
    acTransfer: () => controller.acTransfer(),
    temperature: () => controller.temperature(),
    dcTransfer: () => controller.dcTransfer(),
    calculateDcVoltages: () => controller.calculateDcVoltages(),
    checkRules: () => controller.checkRules(),
    openParameters: () => controller.openParameters(),
    compile: () => controller.compile(),
    selectAll: () => controller.selectAll(),
    find: () => bindings.search("find"),
    replace: () => bindings.search("replace"),
    searchAgain: () => controller.searchAgain(),
    mode: () => controller.openMode(bindings.mode),
    options: () => controller.openOptions(bindings.options),
    toggleWarnings: () => controller.toggleWarnings(),
    help: () => controller.help(),
  };
  type NetlistMenuCommand =
    | { type: "editor"; value: NetlistEditorCommand }
    | { type: "analyze"; value: AnalysisRequest }
    | { type: "invoke"; value: keyof typeof workflows };

  function dispatch(id: string): void
  {
    const command: NetlistMenuCommand | null = JSON.parse(netlistMenuCommand(id, snapshot(controller)));
    if (!command) { return; }
    switch (command.type)
    {
      case "editor": controller.command(command.value); break;
      case "analyze": void controller.analyze(command.value); break;
      case "invoke": void workflows[command.value](); break;
    }
  }

  function bind(items: MenuItem[]): void
  {
    for (const item of items)
    {
      const { id, children, separator } = item;
      if (children) { bind(children); }
      else if (id && !separator) { item.run = () => dispatch(id); }
    }
  }
  const menus: Menu[] = JSON.parse(netlistMenuModel(snapshot(controller)));
  for (const menu of menus) { bind(menu.items); }
  return menus;
}
