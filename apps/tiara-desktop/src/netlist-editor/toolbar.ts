import type { IconName } from "../Icon.tsx";
import type { NetlistEditorController } from "./controller.ts";

export interface NetlistToolbarButton
{
  id: "OpenButton" | "SaveButton" | "ToolClose" | "CopyButton" | "PasteButton" | "CompileButton";
  label: string;
  icon: IconName;
  title: string;
  disabled: boolean;
  run?: () => void;
}

/** The recovered BtnPanel, ordered by Left; commands share menu ownership rules. */
export function netlistToolbar(controller: NetlistEditorController, copy: () => void, paste: () => void): NetlistToolbarButton[]
{
  const available = () => controller.canSelectAll;
  const guarded = (enabled: () => boolean, run: () => void) => () =>
  {
    if (enabled())
    {
      run();
    }
  };
  return [
    { id: "OpenButton", label: "Open", icon: "open", title: "Open (Ctrl+O)", disabled: !available(),
      run: guarded(available, () => controller.command({ type: "openFile" })) },
    { id: "SaveButton", label: "Save", icon: "save", title: "Save (Ctrl+S)", disabled: !available(),
      run: guarded(available, () => controller.command({ type: "save" })) },
    { id: "ToolClose", label: "Close Netlist Editor", icon: "close", title: "Close (Ctrl+F4)", disabled: !controller.canClose,
      run: () => controller.close() },
    { id: "CopyButton", label: "Copy", icon: "copy", title: "Copy (Ctrl+C)", disabled: !controller.canCopy,
      run: guarded(() => controller.canCopy, copy) },
    { id: "PasteButton", label: "Paste", icon: "paste", title: "Paste (Ctrl+V)", disabled: !controller.canPaste,
      run: guarded(() => controller.canPaste, paste) },
    { id: "CompileButton", label: "Compile", icon: "compile", disabled: !available(),
      title: "Compile the edited netlist", run: guarded(available, () => controller.compile()) },
  ];
}
