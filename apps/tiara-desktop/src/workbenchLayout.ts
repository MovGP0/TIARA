export const WORKBENCH_LAYOUT_KEY = "tiara.workbench-layout.v1";

export const panelSizes = {
  left: { min: 180, max: 360, initial: 224 },
  right: { min: 180, max: 360, initial: 236 },
  top: { min: 100, max: 400, initial: 170 },
  bottom: { min: 100, max: 400, initial: 170 },
};

export type PanelSide = keyof typeof panelSizes;

export interface WorkbenchLayout
{
  library: boolean;
  templates: boolean;
  groups: boolean;
  properties: boolean;
  results: boolean;
  showToolbar: boolean;
  sizes: Record<PanelSide, number>;
}

const defaultLayout: WorkbenchLayout = {
  library: true, templates: false, groups: false, properties: true, results: true, showToolbar: true,
  sizes: { top: panelSizes.top.initial, left: panelSizes.left.initial, right: panelSizes.right.initial, bottom: panelSizes.bottom.initial },
};

export function boundPanelSize(side: PanelSide, value: number): number
{
  const { min, max } = panelSizes[side];
  return Math.max(min, Math.min(max, value));
}

export function readWorkbenchLayout(): WorkbenchLayout
{
  try
  {
    const saved: unknown = JSON.parse(window.localStorage.getItem(WORKBENCH_LAYOUT_KEY) ?? "null");
    if (typeof saved !== "object" || saved === null) { return defaultLayout; }
    const fields = saved as Partial<Record<keyof WorkbenchLayout, unknown>>;
    const sizes = typeof fields.sizes === "object" && fields.sizes !== null
      ? fields.sizes as Partial<Record<PanelSide, unknown>> : {};
    function size(side: PanelSide)
    {
      const value = sizes[side];
      return typeof value === "number" && Number.isFinite(value) ? boundPanelSize(side, value) : panelSizes[side].initial;
    }
    return {
      library: typeof fields.library === "boolean" ? fields.library : defaultLayout.library,
      templates: fields.templates === true,
      groups: fields.groups === true,
      properties: typeof fields.properties === "boolean" ? fields.properties : defaultLayout.properties,
      results: typeof fields.results === "boolean" ? fields.results : defaultLayout.results,
      showToolbar: typeof fields.showToolbar === "boolean" ? fields.showToolbar : defaultLayout.showToolbar,
      sizes: { top: size("top"), left: size("left"), right: size("right"), bottom: size("bottom") },
    };
  }
  catch { return defaultLayout; }
}

export function saveWorkbenchLayout(layout: WorkbenchLayout)
{
  try { window.localStorage.setItem(WORKBENCH_LAYOUT_KEY, JSON.stringify(layout)); }
  catch { /* The active workbench still uses its live layout. */ }
}

function displayPreference(key: string, initial: boolean)
{
  return {
    read(): boolean {
      try {
        const value = window.localStorage.getItem(key);
        return value === "true" || (value !== "false" && initial);
      }
      catch { return initial; }
    },
    save(enabled: boolean) {
      try { window.localStorage.setItem(key, String(enabled)); }
      catch { /* Continue with the current session's display setting. */ }
    },
  };
}

export const { read: readTolerancePreference, save: saveTolerancePreference } = displayPreference("tiara.schematic-tolerance.v1", false);
export const packageNumbersPreference = displayPreference("tiara.schematic-package-numbers.v1", true);
