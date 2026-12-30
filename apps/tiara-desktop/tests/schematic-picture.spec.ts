import { expect, test } from "@playwright/test";
import tauriConfig from "../src-tauri/tauri.conf.json" with { type: "json" };
import { emptySnapshot } from "../src/types";
import type { PictureProperties, SheetPicture } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("the workbench renders native picture previews in sheet order and scopes them to the active circuit", async ({ page }) =>
{
  const packaged = "http://127.0.0.1:1422/";
  await page.route(packaged, async (route) =>
  {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.csp } });
  });
  await mockTauri(page, (empty) =>
  {
    const tabs = [
      { id: "document-1", name: "Picture sheet", modified: false },
      { id: "document-2", name: "Other pictures", modified: false },
    ];
    const first: SheetPicture = { id: 4, x: 68.375, y: 17.5, width: 15.5, height: 12.5,
      inset: .25, borderWidth: .125, background: "#ffffff", border: "#123456", media: "metafile" };
    const second: SheetPicture = { id: 2, x: 73, y: 18, width: 5, height: 5,
      inset: 0, borderWidth: 0, background: null, border: null, media: "gif" };
    const third = { ...second, id: 5, x: 90 };
    let active = 0;
    const requests: string[] = [];
    const snapshot = () => ({ ...empty, format: "tsc", name: tabs[active].name, documentId: tabs[active].id,
      interactiveOwner: `${tabs[active].id}:[]`, documents: tabs,
      pictures: active === 0 ? [first, second, third] : [{ ...second, id: 4, x: 6 }] });
    const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jC90AAAAASUVORK5CYII=";
    const gif = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    Object.assign(window, { isTauri: true, __pictureRequests: requests, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "activate_document": active = tabs.findIndex((tab) => tab.id === args.id); return snapshot();
          case "schematic_picture_preview":
          {
            const { owner, id } = args;
            if (owner !== snapshot().interactiveOwner) { throw new Error("The schematic picture view changed."); }
            requests.push(`${owner}:${id}`);
            if (id === 5) { throw new Error("The picture could not be decoded."); }
            return Uint8Array.from(atob(active === 0 && id === 4 ? png : gif), (byte) => byte.charCodeAt(0)).buffer;
          }
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      },
    } });
  }, emptySnapshot);
  await page.goto(packaged);
  const world = page.getByTestId("world");
  const first = world.locator("[data-picture-id='4']");
  const second = world.locator("[data-picture-id='2']");
  const third = world.locator("[data-picture-id='5']");
  await expect(first).toHaveAttribute("transform", "translate(820.5 210)");
  await expect(first.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await expect(first.locator("image")).toHaveAttribute("x", "3");
  await expect(first.locator("image")).toHaveAttribute("width", "180");
  await expect(first.locator("rect[stroke='#123456']")).toHaveAttribute("stroke-width", "1.5");
  await expect(first.locator("rect[fill='#ffffff']")).toBeVisible();
  await expect(second.locator("image")).toHaveAttribute("href", /^data:image\/gif;base64,/);
  await expect(third.getByText("Picture unavailable")).toBeVisible();
  await expect(world.locator("[data-picture-id]")).toHaveCount(3);
  expect(await world.locator("[data-picture-id]").evaluateAll((pictures) => pictures.map((picture) => picture.getAttribute("data-picture-id")))).toEqual(["4", "2", "5"]);
  await expect(page.getByText("A clear space for your next circuit")).toHaveCount(0);

  const before = await world.getAttribute("transform");
  await page.getByTitle("Fit circuit (Home)", { exact: true }).click();
  await expect(world).not.toHaveAttribute("transform", before ?? "");
  const requests = () => page.evaluate(() => (window as unknown as { __pictureRequests: string[] }).__pictureRequests);
  expect((await requests()).sort()).toEqual(["document-1:[]:2", "document-1:[]:4", "document-1:[]:5"]);

  await page.getByRole("tab", { name: "Other pictures" }).click();
  await expect(second).toHaveCount(0);
  await expect(first).toHaveAttribute("transform", "translate(72 216)");
  await expect(first.locator("image")).toHaveAttribute("href", /^data:image\/gif;base64,/);
  expect(await requests()).toContain("document-2:[]:4");
});

test("picture properties, selection and dragging keep links inert until an explicit double-click", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const owner = "picture-circuit:[]";
    const picture: SheetPicture = { id: 8, x: 8.375, y: 5.5, width: 8, height: 6,
      inset: .25, borderWidth: .125, border: "#000000", background: "#ffffff", media: "metafile" };
    let properties: PictureProperties = { scale: [1, 1], appearance: { border: 0, borderWidth: 1, background: 0xffffff }, actionLink: "" };
    let changeDestination = false;
    let selected: number[] = [];
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const snapshot = () => ({ ...empty, format: "tsc", name: "Picture circuit", documentId: "picture-circuit", interactiveOwner: owner,
      pictures: [{ ...picture }], selected });
    const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jC90AAAAASUVORK5CYII=";
    Object.assign(window, { isTauri: true, __pictureCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "edit":
          {
            const action = args.edit as { type: string; id: number | null; dx: number; dy: number; ids: number[] };
            calls.push({ command, args });
            if (action.type === "select")
            {
              if (!selected.length && action.id === picture.id) { await new Promise((resolve) => setTimeout(resolve, 150)); }
              selected = action.id == null ? [] : [action.id];
              if (changeDestination && action.id === picture.id) { picture.actionLink = "https://example.com/changed"; }
            }
            if (action.type === "selectMany") { selected = action.ids; }
            if (action.type === "dragPicture") { picture.x += action.dx; picture.y += action.dy; }
            return snapshot();
          }
          case "schematic_picture_preview":
            calls.push({ command, args });
            return Uint8Array.from(atob(png), (byte) => byte.charCodeAt(0)).buffer;
          case "schematic_picture_properties": return { properties, canScale: true, helpAvailable: true, borderColor: picture.border, backgroundColor: picture.background };
          case "open_schematic_link": calls.push({ command, args }); changeDestination = true; return;
          case "help_picture_properties": calls.push({ command, args }); return;
          case "apply_schematic_picture_properties":
            calls.push({ command, args });
            if (args.owner !== owner || args.id !== picture.id) { throw new Error("Stale picture"); }
            properties = args.properties as PictureProperties;
            picture.actionLink = properties.actionLink || undefined;
            picture.width = 8 * properties.scale[0];
            picture.height = 6 * properties.scale[1];
            picture.border = properties.appearance.border === null ? null : "#123456";
            picture.background = null;
            return snapshot();
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const picture = page.locator("[data-picture-id='8']");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const calls = () => page.evaluate(() => (window as unknown as { __pictureCalls: { command: string; args: Record<string, unknown> }[] }).__pictureCalls);
  await expect(picture).toHaveAttribute("transform", "translate(100.5 66)");
  const dialog = page.getByRole("dialog", { name: "Picture Properties" });
  await picture.dblclick();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(picture).toHaveAttribute("data-picture-selected", "true");
  const rect = await picture.boundingBox();
  if (!rect) { throw new Error("The picture hit area has no bounds."); }
  const x = rect.x + rect.width / 2;
  const y = rect.y + rect.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 24, y - 12, { steps: 4 });
  await expect(picture).toHaveAttribute("transform", "translate(124.5 54)");
  await page.mouse.up();
  await expect(picture).toHaveAttribute("transform", "translate(124.5 54)");
  await expect.poll(calls).toContainEqual({ command: "edit", args: { edit: { type: "dragPicture", id: 8, from: [8.375, 5.5], dx: 2, dy: -1, selected: [8] } } });

  const box = await sheet.boundingBox();
  if (!box) { throw new Error("The schematic has no bounds."); }
  await page.mouse.move(box.x + 98, box.y + 79);
  await page.mouse.down();
  await page.mouse.move(box.x + 330, box.y + 210, { steps: 5 });
  await page.mouse.up();
  await expect.poll(calls).toContainEqual({ command: "edit", args: { edit: { type: "selectMany", ids: [8], add: false } } });

  await picture.dblclick();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Help" }).click();
  await expect.poll(calls).toContainEqual({ command: "help_picture_properties", args: {} });
  await dialog.getByLabel("Action link").fill("https://example.com/cancelled");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls()).some(({ command }) => command === "apply_schematic_picture_properties")).toBe(false);

  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator('[data-command-id="mnEditAttributes"]').click();
  await expect(dialog.getByLabel("Action link")).toHaveValue("");
  await dialog.getByLabel("Width (% of original)").fill("150");
  await dialog.getByLabel("Height (% of original)").fill("50");
  await dialog.getByLabel("Border color").fill("#123456");
  await dialog.getByLabel("Border thickness").fill("3");
  await dialog.getByLabel("No background").check();
  await dialog.getByLabel("Action link").fill("https://example.com/picture");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(picture.locator("rect[stroke='#123456']")).toBeVisible();
  await expect(picture.locator("image")).toHaveAttribute("width", "138");
  const applied = (await calls()).find(({ command }) => command === "apply_schematic_picture_properties");
  expect(applied?.args.properties).toEqual({ scale: [1.5, .5], appearance: { border: 0x563412, borderWidth: 3, background: null },
    actionLink: "https://example.com/picture" });
  const destination = "https://example.com/picture";
  const launches = async () => (await calls()).filter(({ command }) => command === "open_schematic_link");
  await expect(picture).toHaveAccessibleDescription(`Double-click to open ${destination}`);
  await expect(picture.locator("rect[pointer-events='all']")).toHaveCSS("cursor", "pointer");
  await picture.click();
  for (const modifier of ["Shift", "Control", "Alt", "Meta"] as const)
  {
    await picture.dblclick({ modifiers: [modifier] });
  }
  await expect(dialog).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator('[data-command-id="mnEditAttributes"]').click();
  await expect(dialog.getByLabel("Action link")).toHaveValue(destination);
  if (process.env.TIARA_PICTURE_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_PICTURE_SCREENSHOTS + "/picture-action-link.png" });
  }
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await picture.hover();
  await page.mouse.down();
  await page.mouse.move(x + 72, y - 30, { steps: 4 });
  await page.mouse.up();
  await expect(picture).toHaveAttribute("transform", "translate(148.5 54)");
  await picture.dispatchEvent("dblclick", { button: 0, detail: 2 });
  expect(await launches()).toEqual([]);

  // The selection request takes longer than the interval between clicks.
  await sheet.click({ position: { x: 360, y: 170 } });
  await expect(picture).not.toHaveAttribute("data-picture-selected", "true");
  await picture.dblclick();
  await expect.poll(launches).toEqual([{ command: "open_schematic_link", args: { owner: "picture-circuit:[]", id: 8, destination } }]);
  await expect(dialog).toHaveCount(0);

  // A new destination arriving with selection must never receive the old gesture.
  await sheet.click({ position: { x: 360, y: 170 } });
  await expect(picture).not.toHaveAttribute("data-picture-selected", "true");
  await picture.dblclick();
  await expect(picture).toHaveAccessibleDescription("Double-click to open https://example.com/changed");
  expect(await launches()).toHaveLength(1);
});

test("Edit Paste and Ctrl+V stage a schematic picture that can be cancelled or placed", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const tabs = [
      { id: "source", name: "Phasor circuit", modified: false },
      { id: "other", name: "Other circuit", modified: false },
    ];
    const picture: SheetPicture = { id: 0, x: 0, y: 0, width: 8, height: 6, actionLink: "https://example.com/pasted",
      inset: 0, borderWidth: 0, background: null, border: null, media: "metafile" };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jC90AAAAASUVORK5CYII=";
    let active = 0;
    let staged = 0;
    let imageAvailable = false;
    let placed: SheetPicture | undefined;
    const snapshot = () => ({ ...empty, format: "tsc", name: tabs[active].name, documentId: tabs[active].id,
      interactiveOwner: `${tabs[active].id}:[]`, documents: tabs, pictures: active === 0 && placed ? [placed] : [],
      canPaste: imageAvailable, modified: active === 0 && !!placed, canUndo: active === 0 && !!placed });
    Object.assign(window, { isTauri: true, __pictureCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "copy_result_image": imageAvailable = true; return;
          case "activate_document": active = tabs.findIndex((tab) => tab.id === args.id); return snapshot();
          case "edit":
          {
            const { type } = args.edit as { type: string };
            if (type === "paste" && imageAvailable) { return { ...snapshot(), pendingPicture: { ...picture, id: ++staged } }; }
            if (type === "undo") { placed = undefined; }
            return snapshot();
          }
          case "schematic_picture_preview":
          case "open_schematic_link":
          case "discard_schematic_picture":
            calls.push({ command, args });
            return command === "schematic_picture_preview" ? Uint8Array.from(atob(png), (byte) => byte.charCodeAt(0)).buffer : undefined;
          case "place_schematic_picture":
          {
            calls.push({ command, args });
            const at = args.at as { x: number; y: number };
            if (args.owner !== snapshot().interactiveOwner || args.id !== staged) { throw new Error("Stale placement"); }
            placed = { ...picture, id: 12, x: at.x, y: at.y };
            return snapshot();
          }
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const edit = page.getByRole("menuitem", { name: "Edit", exact: true });
  const paste = page.locator('[data-command-id="Paste"]');
  const preview = sheet.locator("[data-picture-placement]");
  const placed = sheet.locator("[data-picture-id]");
  const calls = () => page.evaluate(() => (window as unknown as { __pictureCalls: { command: string; args: unknown }[] }).__pictureCalls);

  await edit.click();
  await expect(paste).toBeDisabled();
  await page.evaluate(async () =>
  {
    const { invoke } = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: object) => Promise<void> } }).__TAURI_INTERNALS__;
    await invoke("copy_result_image");
    await invoke("plugin:event|emit", { event: "tiara:schematic-clipboard" });
  });
  await expect(paste).toBeEnabled();
  await paste.click();
  await expect(preview.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await expect(preview).not.toHaveAttribute("aria-description");
  await expect(placed).toHaveCount(0);
  await sheet.hover({ position: { x: 168, y: 120 } });
  await expect(preview).toHaveAttribute("transform", "translate(120 72)");
  await page.keyboard.press("Escape");
  await expect(preview).toHaveCount(0);
  await expect.poll(calls).toContainEqual({ command: "discard_schematic_picture", args: { owner: "source:[]", id: 1 } });

  await page.keyboard.press("Control+v");
  await expect(preview).toBeVisible();
  await sheet.click({ position: { x: 168, y: 120 }, button: "right" });
  await expect(preview).toHaveCount(0);
  await page.keyboard.press("Control+v");
  await expect(preview).toBeVisible();
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(preview).toHaveCount(0);
  await expect(placed).toHaveAttribute("transform", "translate(120 72)");
  await placed.dispatchEvent("dblclick", { button: 0, detail: 2 });
  expect((await calls()).some(({ command }) => command === "open_schematic_link")).toBe(false);
  expect(await calls()).toContainEqual({ command: "place_schematic_picture", args: { owner: "source:[]", id: 3, at: { x: 10, y: 6 } } });
  await page.keyboard.press("Control+z");
  await expect(placed).toHaveCount(0);

  await page.keyboard.press("Control+v");
  await expect(preview).toBeVisible();
  await page.getByRole("tab", { name: "Other circuit" }).click();
  await expect(preview).toHaveCount(0);
  await expect.poll(calls).toContainEqual({ command: "discard_schematic_picture", args: { owner: "source:[]", id: 4 } });
  await expect(placed).toHaveCount(0);
});

test("a wire, note and picture can be copied to another circuit and placed as one selection", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const tabs = [{ id: "source", name: "Selection source", modified: false }, { id: "target", name: "Destination", modified: false }];
    const wire = { id: 1, kind: "Wire", from: { x: 2, y: 2 }, to: { x: 2, y: 7 } };
    const note = { id: 2, kind: "Text", at: { x: 4, y: 3 }, text: "Selection note" };
    const picture: SheetPicture = { id: 3, x: 6.375, y: 4, width: 5, height: 3, inset: 0, borderWidth: 0, border: null, background: null, media: "gif" };
    const gif = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    const netLabel = { id: 4, end: { id: 1 }, at: { x: 3, y: 6 }, offset: { x: 1, y: 4 }, label: "SENSE" };
    const selection = { anchor: { x: 2, y: 2 }, parts: [], symbols: [], shapes: [], wires: [wire], notes: [note], pictures: [picture],
      virtualLabels: [netLabel, { id: 6, end: { id: 5, pin: 1 }, at: { x: 2, y: 1 }, offset: { x: -1, y: -1 }, label: "REF" }] };
    let active = 0;
    let selected: number[] = [];
    let copied = false;
    let staged = 0;
    let placed = false;
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const snapshot = () => ({ ...empty, documentId: tabs[active].id, interactiveOwner: `${tabs[active].id}:[]`,
      name: tabs[active].name, documents: tabs, canPaste: copied, selected,
      wires: active === 0 ? [wire] : placed ? [{ ...wire, id: 7, from: { x: 10, y: 5 }, to: { x: 10, y: 10 } }] : [],
      virtualLabels: active === 0 ? [netLabel] : placed ? [{ ...netLabel, id: 10, end: { id: 7 }, at: { x: 11, y: 9 } }] : [],
      notes: active === 0 ? [note] : placed ? [{ ...note, id: 8, at: { x: 12, y: 6 } }] : [],
      pictures: active === 0 ? [picture] : placed ? [{ ...picture, id: 9, x: 14.375, y: 7 }] : [] });
    Object.assign(window, { isTauri: true, __selectionCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "edit":
          {
            const { type } = args.edit as { type: string };
            if (type === "selectAll") { selected = [1, 2, 3]; }
            if (type === "copy") { copied = true; }
            if (type === "paste" && copied) { return { ...snapshot(), pendingSelection: { ...selection, id: ++staged } }; }
            return snapshot();
          }
          case "activate_document": active = tabs.findIndex((tab) => tab.id === args.id); selected = []; return snapshot();
          case "schematic_picture_preview":
            calls.push({ command, args });
            return Uint8Array.from(atob(gif), (byte) => byte.charCodeAt(0)).buffer;
          case "discard_schematic_selection": calls.push({ command, args }); return;
          case "place_schematic_selection":
            calls.push({ command, args });
            placed = true; selected = [7, 8, 9]; return snapshot();
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet.locator("[data-picture-id='3']")).toBeVisible();
  await sheet.focus();
  await page.keyboard.press("Control+a");
  await expect(sheet.locator("[data-picture-id='3']")).toHaveAttribute("data-picture-selected", "true");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const copy = page.locator('[data-command-id="Copy"]');
  await expect(copy).toBeEnabled();
  await copy.click();
  await page.getByRole("tab", { name: "Destination" }).click();
  await expect(sheet.locator("[data-picture-id='3']")).toHaveCount(0);

  const ghost = sheet.locator("[data-schematic-placement]");
  const calls = () => page.evaluate(() => (window as unknown as { __selectionCalls: { command: string; args: unknown }[] }).__selectionCalls);
  await sheet.focus();
  await page.keyboard.press("Control+v");
  await expect(ghost).toBeVisible();
  await expect(ghost.locator("image")).toHaveAttribute("href", /^data:image\/gif;base64,/);
  await expect(ghost.getByText("Selection note", { exact: true })).toBeVisible();
  await expect(ghost.getByText("SENSE", { exact: true })).toBeVisible();
  await expect(ghost.getByText("REF", { exact: true })).toBeVisible();
  await expect.poll(calls).toContainEqual({ command: "schematic_picture_preview", args: { owner: "target:[]", id: 3, pending: true, selection: 1 } });
  await sheet.hover({ position: { x: 168, y: 108 } });
  await expect(ghost).toHaveAttribute("transform", "translate(96 36)");
  await page.keyboard.press("Escape");
  await expect(ghost).toHaveCount(0);
  await expect.poll(calls).toContainEqual({ command: "discard_schematic_selection", args: { owner: "target:[]", id: 1 } });

  await page.keyboard.press("Control+v");
  await expect(ghost).toBeVisible();
  await sheet.click({ position: { x: 168, y: 108 } });
  await expect(ghost).toHaveCount(0);
  await expect(sheet.locator("[data-picture-id='9']")).toHaveAttribute("transform", "translate(172.5 84)");
  await expect(sheet.locator("[data-note-id='8']")).toHaveText("Selection note");
  await expect.poll(calls).toContainEqual({ command: "place_schematic_selection", args: { owner: "target:[]", id: 2, at: { x: 10, y: 5 } } });
});

test("stored wire IDs respect visibility and pasting asks how to handle duplicates", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const wire = { id: 1, kind: "Wire", from: { x: 2, y: 2 }, to: { x: 2, y: 7 } };
    const originalNames = [
      { wire: 1, name: "OUT", at: { x: 2, y: 4 }, visible: true },
      { wire: 2, name: "MON", at: { x: 4, y: 4 }, visible: false },
    ];
    const selection = { anchor: wire.from, parts: [], symbols: [], shapes: [], wires: [wire], notes: [], pictures: [], duplicateWireIds: ["OUT"] };
    let wireIds = false;
    let staged = 0;
    let pasted: typeof originalNames[number] | undefined;
    const calls: unknown[] = [];
    const snapshot = () => ({ ...empty, documentId: "wire", interactiveOwner: "wire:[]", format: "tsc", access: "edit",
      netNames: pasted ? [...originalNames, pasted] : originalNames, wires: [wire], canPaste: true, canUndo: !!pasted });
    Object.assign(window, { isTauri: true, __duplicateWireCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "wire_ids") { return wireIds; }
        if (command === "toggle_wire_ids") { wireIds = !wireIds; return wireIds; }
        if (command === "edit")
        {
          const edit = args.edit as { type: string };
          if (edit.type === "paste") { return { ...snapshot(), pendingSelection: { ...selection, id: ++staged } }; }
          if (edit.type === "undo") { pasted = undefined; }
          return snapshot();
        }
        if (command === "place_schematic_selection")
        {
          calls.push(args);
          pasted = { wire: 3, name: args.renameDuplicateWireIds ? "Wire_1" : "OUT", at: { x: 10, y: 8 }, visible: true };
          return snapshot();
        }
        if (command === "discard_schematic_selection") { return; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        return snapshot();
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet.getByText("OUT", { exact: true })).toBeVisible();
  await expect(sheet.getByText("MON", { exact: true })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-editor"]').click();
  await page.locator('[data-command-id="mnShowWireIDs"]').click();
  await expect(sheet.getByText("MON", { exact: true })).toBeVisible();

  const prompt = page.getByRole("dialog", { name: "Duplicate Wire IDs" });
  const ghost = sheet.locator("[data-schematic-placement]");
  const calls = () => page.evaluate(() => (window as unknown as { __duplicateWireCalls: unknown[] }).__duplicateWireCalls);
  await sheet.focus();
  await page.keyboard.press("Control+v");
  await expect(prompt.getByText("OUT", { exact: true })).toBeVisible();
  await expect(ghost).toHaveCount(0);
  await prompt.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  expect(await calls()).toEqual([]);

  for (const [label, rename, id] of [["Keep IDs", false, 2], ["Rename Duplicates", true, 3]] as const)
  {
    await sheet.focus();
    await page.keyboard.press("Control+v");
    await prompt.getByRole("button", { name: label }).click();
    await sheet.hover({ position: { x: 168, y: 108 } });
    await expect(ghost).toHaveAttribute("transform", "translate(96 36)");
    await sheet.click({ position: { x: 168, y: 108 } });
    await expect.poll(calls).toContainEqual({ owner: "wire:[]", id, renameDuplicateWireIds: rename, at: { x: 10, y: 5 } });
    await expect(sheet.getByText(rename ? "Wire_1" : "OUT", { exact: true })).toHaveCount(rename ? 1 : 2);
    await page.keyboard.press("Control+z");
    await expect(sheet.getByText("OUT", { exact: true })).toHaveCount(1);
    await expect(sheet.getByText("Wire_1", { exact: true })).toHaveCount(0);
  }
});
