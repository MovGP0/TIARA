import type { Menu } from "../MenuBar";
import { interactive_mode_menu } from "../wasm.ts";

export const interactiveModeMenu: (menus: Menu[]) => Menu = interactive_mode_menu;
