import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Locator, Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun } from "../src/analysis";
import type { DrawingEdit } from "../src/analysis-results/curveDrawing";
import type { ArchiveLayout } from "../src/analysis-results/resultPlot";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const snapshot = { ...empty, documentId: "result-document", interactiveOwner: "result-owner" };
    const fixture = new URLSearchParams(location.search).get("resultFixture");
    const point = fixture === "point"; const ac = fixture === "ac"; const audio = fixture === "audio";
    let generation = 1; const defaults = { curveWidth: 0, vectorStyle: 0 };
    let result = { id: "owned-result-1", curveWidth: 0, title: point ? "DC operating point" : ac ? "AC Transfer Characteristic" : "DC Transfer Characteristic", domain: point ? "point" : ac ? "frequency" : "sweep",
      engine: "Built-in solver", summary: "Owned result fixture", table: point ? { columns: Array.from({ length: 10 }, (_, index) => `V(${index + 1})`), rows: [[10, 5, 1, 2, 3, 4, 6, 7, 8, 9]] }
        : ac ? { columns: ["frequency", "V(out)", "P(out)"], rows: [[10, 2, -170], [100, 0, 0], [1000, 1, 170]] }
          : { columns: ["V1", "V(out)", "I(out)"], rows: fixture === "long" ? Array.from({ length: 101 }, (_, index) => [index, 2 * index, 3 * index]) : fixture === "mixed" ? [[0, 1, 0.01], [1, -1, 0.02], [2, 10, 0.04], [3, 100, 0.08], [4, 0, 0.16]] : [[0, 1, 0.01], [1, 2, 0.02], [2, 4, 0.04], [3, 8, 0.08], [4, 16, 0.16]] },
      ...(fixture === "grid" || fixture === "tiny" || fixture === "log-shift" ? {
        domain: "time", title: "Pulse response",
        plots: [{ title: "Pulse response", xLabel: "Time [s]", yLabel: "Voltage [V]", logarithmic: fixture === "log-shift",
          curves: fixture === "log-shift" ? [{ name: "Pulse", points: [[1, 0], [10, 1], [100, 4]] }]
          : fixture === "tiny" ? [{ name: "Pulse", points: [[0, 0], [1e-13, 1]] }]
          : [{ name: "Pulse", points: [[0, 0], [1, 1], [2, 4], [3, 5], [4, 8]] },
            { name: "Ramp", points: [[0, 0], [2, 2], [4, 4]] },
            { name: "Gapped", points: [[0, 1], null, [2, 2], [3, 2], [4, 2]] }] }],
      } : {}),
      ...(fixture === "smith" ? {
        title: "Two-port measurement", domain: "smith", engine: "Touchstone", summary: "4 samples · Port 1 50 Ω · Port 2 50 Ω",
        table: { columns: ["Frequency [Hz]", "Re S11", "Im S11", "Re S12", "Im S12", "Re S21", "Im S21", "Re S22", "Im S22"],
          rows: [[1000, -0.6, 0.2, 0.3, 0.4, 0.06, -0.08, 0.4, 0], [2000, -0.3, 0.35, 0.2, 0.3, 0.08, 0.1, 0.3, -0.2],
            [3000, -0.1, 0.4, 0.1, 0.25, 0.1, 0.12, 0.25, -0.3], [4000, 0, 0.4, 0, 0.4, 0.06, -0.08, 0.2, -0.4]] },
        plots: [{ title: "Smith", xLabel: "Real", yLabel: "Imaginary", logarithmic: false, curves: [
          { name: "S11", points: [[-0.6, 0.2], null, [-0.1, 0.4], [0, 0.4]] },
          { name: "S22", points: [[0.4, 0], [0.3, -0.2], [0.25, -0.3], [0.2, -0.4]] },
        ] }],
      } : {}),
      ...(fixture === "analytic" ? {
        title: "RC charging", summary: "5 V step · 1 kΩ · 1 µF", domain: "time", curveGroups: [[1], [0]], outputGroups: [[1], [0]],
        table: { columns: ["Time [s]", "Resistor:2 [V]", "Capacitor:1 [V]"],
          rows: Array.from({ length: 205 }, (_, i) =>
          {
            const time = i / 100000;
            const drop = 5 * Math.exp(-time / 0.001);
            return [time, drop, 5 - drop];
          }) },
      } : {}),
      ...(fixture === "indexed" || fixture === "families" ? {
        ...(fixture === "indexed" ? { curveGroups: [[1, 3], [0, 2]] } : {}),
        outputGroups: [[1, 3], [0, 2]],
        table: { columns: fixture === "families" ? ["V1", "Z [I1=1]", "A [I1=1]", "Z [I1=2]", "A [I1=2]"]
          : ["V1", "High::2 [I1=1]", "Low::1 [I1=1]", "High::2 [I1=2]", "Low::1 [I1=2]"],
          rows: [[0, 100, 1, 200, 2], [1, 200, 2, 400, 4], [2, 300, 3, 600, 6]] },
      } : {}),
      ...(fixture === "diagrams" ? { plots: ["Gain", "Phase"].map(title => ({
        title, xLabel: "Hz", yLabel: title, logarithmic: true,
        curves: ["A", "B"].map((name, i) => ({ name, points: [[10, i], [100, i + 1]] })),
      })) } : {}),
      ...(fixture === "phasor" ? { title: "Phasor Diagram", domain: "frequency",
        table: { columns: ["frequency"], rows: [[50]] }, plots: [],
        phasorDiagram: { frequency: 50, basis: "cosine", vectors: [
          { name: "Vgen", unit: "V", real: 1, imaginary: 0, amplitude: 1, phase: 0 },
          { name: "Iout", unit: "A", real: 0, imaginary: -0.125, amplitude: 0.125, phase: -90 },
          { name: "Null", unit: "V", real: 0, imaginary: 0, amplitude: 0, phase: null },
        ] },
      } : {}),
      ...(fixture === "series" ? { title: "Fourier Series", domain: "frequency",
        fourierSeries: { xLabel: "Base frequency 1kHz" },
        table: { columns: ["Harmonic", "Frequency [Hz]", "Real coefficient", "Imaginary coefficient"], rows: [[0, 0, 3, 0], [1, 1000, 2, -1.5]] },
        plots: [{ title: "Amplitude", xLabel: "Harmonic", yLabel: "Voltage [V]", logarithmic: false,
          curves: [{ name: "V(out)", points: [[0, 3], [1, 5]] }] }],
      } : {}),
      ...(audio ? { title: "Transient Analysis", domain: "time", sampleRevision: "speaker-samples",
        table: { columns: ["time", "V(out)", "SP1", "SP2"], rows: [[0.25, 1, 0, 0], [1, 2, 0.5, 0.2], [3, 0, 0.1, -0.5], [5, -1, 0, 0]] },
        speakerAudio: { sampleRate: 44100, curves: [{ column: 2, channel: "left" }, { column: 3, channel: "right" }] },
      } : {}), ...(ac ? { plots: [
        { title: "Nyquist", xLabel: "Real [V]", yLabel: "Imaginary [V]", logarithmic: false, curves: [{ name: "V(out)", points: [[-2, 0], null, [-1, 1]] }] },
        { title: "Phase", xLabel: "Frequency [Hz]", yLabel: "Phase [deg]", logarithmic: true, curves: [{ name: "V(out)", points: [[10, -170], null, [1000, 170]] }] },
      ] } : {}) };
    const stored: { name: string; run: typeof result & Pick<AnalysisRun, "archive"> }[] = [{ name: result.title, run: structuredClone(result) }]; let active: string | null = result.id;
    const status = () => ({ sources: [], canRepeat: true, result: stored.find((page) => page.run.id === active)?.run ?? null, pages: stored.map((page) => ({ id: page.run.id, name: page.name, title: page.run.title, summary: page.run.summary })), helpAvailable: true });
    const calls: { command: string; args: unknown }[] = [];
    // Clipboard frames stay in the page; __calls records only their size so
    // reading the call log never serializes a bitmap.
    const frames: Uint8Array[] = [];
    Object.assign(window, { isTauri: true, __calls: calls, __copyFrames: frames, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args: args instanceof Uint8Array ? { byteLength: args.byteLength } : args });
      if (command === "copy_result_selection")
      {
        if (Reflect.get(window, "__clipboardBusy")) { Reflect.set(window, "__clipboardBusy", false); throw new Error("The system clipboard is busy."); }
        if (!(args instanceof Uint8Array)) { throw new Error("Expected the binary clipboard frame."); }
        frames.push(args.slice());
        return `clipboard-token-${frames.length}`;
      }
      if (command === "result_clipboard_matches")
      {
        if (Reflect.get(window, "__holdClipboard")) { await new Promise(resolve => Reflect.set(window, "__releaseClipboard", resolve)); }
        return args.token === `clipboard-token-${frames.length}` && Reflect.get(window, "__clipboardMatches") !== false;
      }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return structuredClone(status()); }
      if (command === "process_result_curves")
      {
        const request = args.request as {
          id: string; name: string; sampleRevision?: string; plot: number; selected: number[];
          definitions: { name: string; expression: string; xExpression?: string }[]; preview: boolean;
        };
        const source = stored.find(page => page.run.id === active);
        if (!source || source.name !== request.name || source.run.id !== request.id || source.run.sampleRevision !== request.sampleRevision)
        {
          throw new Error("The result changed.");
        }
        if (!request.definitions.length) { return { type: "applied", status: structuredClone(status()) }; }
        const definition = request.definitions[0];
        if (definition.expression !== "SP1(t)-SP2(t)") { throw new Error("Undefined expression at sample 1"); }
        const points = source.run.table.rows.map(row => [definition.xExpression ? row[2] : row[0], row[2] - row[3]]);
        if (request.preview) { return { type: "preview", points }; }
        source.run.table.columns.push(definition.name);
        source.run.table.rows.forEach((row, i) => row.push(points[i][1]));
        source.run.sampleRevision = "with-formula";
        return { type: "applied", status: structuredClone(status()) };
      }
      if (command === "export_result")
      {
        if (!(args instanceof Uint8Array)) { throw new Error("Missing export frame."); }
        const view = new DataView(args.buffer, args.byteOffset, args.byteLength);
        const end = 4 + view.getUint32(0, true);
        const decode = new TextDecoder();
        const meta = JSON.parse(decode.decode(args.subarray(4, end)));
        const data = args.subarray(end);
        if (meta.target === "picture")
        {
          const width = view.getUint32(end, true);
          const height = view.getUint32(end + 4, true);
          const bytes = 8 + width * height * 4;
          const rgba = data.subarray(8, bytes);
          Reflect.set(window, "__resultExport", { meta, width, height, svg: decode.decode(data.subarray(bytes)),
            opaque: rgba.every((v, i) => i % 4 !== 3 || v === 255), ink: rgba.some(value => value !== 255) });
        }
        else { Reflect.set(window, "__resultExport", { meta, text: decode.decode(data) }); }
        return null;
      }
      if (command === "export_result_wav")
      {
        const cancel = (window as unknown as { __cancelWavExport?: boolean }).__cancelWavExport;
        if (cancel) { return null; }
        const selected = args.selectedColumns as number[] | undefined;
        if (!audio || (selected && !selected.some((column) => column === 2 || column === 3)))
        {
          throw new Error(selected ? "The selected curves have no speaker audio." : "The first curve group has no speaker audio.");
        }
        return "tcurve.wav";
      }
      if (command === "analysis_result_wav")
      {
        const playback = window as unknown as { __deferWav?: boolean; __failWav?: boolean };
        if (playback.__failWav) { throw new Error("Owned result audio refused"); }
        if (playback.__deferWav) { await new Promise<void>((resolve) => Object.assign(window, { __finishWav: resolve })); }
        const size = 44100 * 5 * 4;
        const bytes = new ArrayBuffer(44 + size);
        const header = new DataView(bytes);
        for (const [at, text] of [[0, "RIFF"], [8, "WAVE"], [12, "fmt "], [36, "data"]] as const)
        {
          for (let i = 0; i < text.length; i++) { header.setUint8(at + i, text.charCodeAt(i)); }
        }
        for (const [at, value] of [[4, size + 36], [16, 16], [24, 44100], [28, 44100 * 4], [40, size]]) { header.setUint32(at, value, true); }
        for (const [at, value] of [[20, 1], [22, 2], [32, 4], [34, 16]]) { header.setUint16(at, value, true); }
        return bytes;
      }
      if (command === "open_result_archive")
      {
        const choice = (window as unknown as { __archiveChoice?: string }).__archiveChoice;
        if (choice === "invalid") { throw new Error("Malformed diagram archive"); }
        if (choice !== "labels" && choice !== "fixture" && choice !== "speaker" && choice !== "rows" && choice !== "bindings" && choice !== "zoom" && choice !== "extrema") { return null; }
        const buildPage = (title: string, plots: AnalysisRun["plots"]) => ({
          ...result, id: `owned-result-${++generation}`, title, domain: "archive", engine: "TINA diagram archive",
          summary: "Fixture.tdr", plots: undefined, table: { columns: [], rows: [] }, archive: { plots: plots ?? [] },
        });
        const label = (body: string) => ({
          body, format: "Plain" as const, background: "#ffffff", border: true,
          font: { family: "Arial", sizePoints: 12, bold: true, italic: false, underline: false, strikeout: false, color: "#008000" },
          content: { lines: body.split("\n").map(value => [{ type: "text" as const, value }]), fractionDistance: 1, lineHeight: 1.2,
            exponentSize: 0.65, exponentOverlap: 0.4, indexSize: 0.65, indexOverlap: 0.4, specialOverlap: 0.4 },
        });
        if (choice === "extrema")
        {
          const saved = buildPage("Pulse train", [{
            title: "Output voltage", xLabel: "Time [s]", yLabel: "Voltage [V]", logarithmic: false,
            xRange: [-3, 10], yRange: [0, 10],
            curves: [{ name: "V(out)", points: [[-3, 0], [1, 4], [2, 4], [3, 1], [4, 3], [5, 3], null, [7, 9], [8, 0], [9, 9], [10, 0]] }],
          }]);
          stored.push({ name: saved.title, run: saved });
          active = saved.id;
          return structuredClone(status());
        }
        if (choice === "labels")
        {
          const saved = buildPage("Saved labels", [{
            title: "Response", xLabel: "Frequency", yLabel: "Voltage", logarithmic: true, xRange: [1, 100], yRange: [0, 10],
            curves: [{ name: "V(load)", points: [[1, 0], [10, 5], [100, 10]] }],
            savedFigures: [
              { kind: "line", objectIndex: 37, points: [[0.125, 0.125], [0.25, 0.5], [0.75, 0.75]], pen: { color: "#123456", lineStyle: "dash", lineWidth: 3 } },
              { kind: "circle", objectIndex: 38, first: [1, 3], second: [100, 7], anchor: 0, pen: { color: "#885533", lineStyle: "solid", lineWidth: 2 } },
            ],
            savedText: [
              { ...label("Bias <A> & B\nMeasurement"), id: 8, position: [0.125, 0.25] },
              { ...label("Reference"), id: 9, position: [10, 6], anchor: 0, curvePosition: true, pointTo: [10, 5], dotted: true },
            ],
          }]);
          stored.push({ name: saved.title, run: saved });
          active = saved.id;
          return structuredClone(status());
        }
        if (choice === "rows")
        {
          const axes = { xLabel: "Input", yLabel: "Top", logarithmic: false, xRange: [1, 3] as [number, number] };
          const saved = buildPage("Saved rows", [{ title: "Voltage", ...axes,
            savedFigures: [
              { kind: "line", objectIndex: 41, points: [[1, 0], [3, 6]], anchor: 0, pen: { color: "#567123", lineStyle: "dash", lineWidth: 1 } },
              { kind: "circle", objectIndex: 42, first: [0.1, 0.1], second: [0.3, 0.25], pen: { color: "#885533", lineStyle: "dot", lineWidth: 2 } },
            ],
            savedText: [{ ...label("Lower trace"), id: 21, row: 1, position: [2, 4], curvePosition: true, anchor: 0 }],
            savedRows: [{ ...axes, indexes: [1], yRange: [0, 3] }, { ...axes, indexes: [0], yLabel: "Bottom", yRange: [0, 6] }],
            curves: [{ name: "V(1)", points: [[1, 1], [3, 3]] }, { name: "V(2)", points: [[1, 0.5], [3, 1.5]] }],
          }]);
          stored.push({ name: saved.title, run: saved });
          active = saved.id;
          return structuredClone(status());
        }
        if (choice === "speaker")
        {
          const first = { title: "Signals", xLabel: "Time [s]", yLabel: "Voltage", logarithmic: false, curves: [{ name: "V(out)", points: [[0, 0], [5, 1]] as [number, number][] }] };
          const speaker = buildPage("Saved speakers", [first, {
            ...first, title: "Speakers",
            curves: [
              ...first.curves,
              { name: "SP2", speakerAudio: { channel: "right", sampleRate: 44100 }, points: [[0, 0], [1, -0.5], [5, 1]] },
            ],
          }]);
          delete speaker.sampleRevision;
          delete speaker.speakerAudio;
          stored.push({ name: speaker.title, run: speaker });
          active = speaker.id;
          return structuredClone(status());
        }
        const captionFont = { family: "Verdana", sizePoints: 11, bold: true, italic: false, underline: false, strikeout: false, color: "#802020" };
        const numberFont = { family: "Consolas", sizePoints: 9, bold: false, italic: true, underline: false, strikeout: false, color: "#345678" };
        if (choice === "zoom")
        {
          const time = { nativeGroup: 11, xAxis: 5, xLabel: "Time", logarithmic: false, xRange: [2, 6] as [number, number] };
          const saved = buildPage("Zoom limits", [
            { ...time, title: "Voltage", yAxis: 6, yLabel: "Voltage", yRange: [0, 2],
              curves: [{ name: "Output", points: [[0, 0], [5, 1.5]] }] },
            { ...time, title: "Current", yAxis: 7, yLabel: "Current", yRange: [3, 5],
              curves: [{ name: "Load", points: [[5, 0], [10, 10]] }] },
          ]);
          stored.push({ name: saved.title, run: saved });
          active = saved.id;
          return structuredClone(status());
        }
        if (choice === "bindings")
        {
          const time = { nativeGroup: 11, xAxis: 5, xLabel: "Time (s)", xSuffix: "s)", logarithmic: false, xRange: [0, 0.002] as [number, number],
            xFormatting: { divisions: 4, precision: 1, numberFormat: "decimal" as const, divideByFactor: 0.001,
              axisFont: { ...captionFont, color: "#b9bfe7" }, numberFont: { ...numberFont, color: "#a9b5c8" } } };
          const saved = buildPage("Output stage", [
            { ...time, title: "Voltage", yAxis: 6, gridAxes: Reflect.get(window, "__grids") ?? [[5, 6]], yLabel: "Voltage (V)", ySuffix: "V)", yRange: [0, 2],
              curves: [{ name: "V(out)", points: [[0, 0], [0.0005, 0.8], [0.001, 1.2], [0.0015, 1.4], [0.002, 1.5]] }] },
            { ...time, title: "Current", yAxis: 7, yLabel: "Current (A)", ySuffix: "A)", yRange: [0, 0.02],
              curves: [{ name: "I(load)", points: [[0, 0.02], [0.0005, 0.012], [0.001, 0.008], [0.0015, 0.006], [0.002, 0.005]] }] },
            { title: "Input", nativeGroup: 2, xAxis: 8, yAxis: 9, xLabel: "Time", yLabel: "Bias", logarithmic: false,
              xRange: [1, 5], yRange: [-1, 1], curves: [{ name: "V(in)", points: [[2, 0], [4, 1]] }] },
          ]);
          stored.push({ name: saved.title, run: saved });
          active = saved.id;
          return structuredClone(status());
        }
        const analog = buildPage("Saved transfer", [{ title: "Voltage", xLabel: "Input [V]", yLabel: "Output [V]", logarithmic: false,
          xRange: [-1, 5], yRange: [-2, 6], xFormatting: { divisions: 3, precision: 1, numberFormat: "engineering", divideByFactor: 0.001, axisFont: captionFont, numberFont },
          yFormatting: { divisions: 2, precision: 0, numberFormat: "decimal", divideByFactor: 1, axisFont: captionFont, numberFont },
          curves: [{ name: "V(out)", points: [[0, 0], [1, 2]], pen: { color: "#b21737", lineStyle: "dash", lineWidth: 2 } }] }]);
        const digital = buildPage("Saved digital", [{ title: "Waveforms", xLabel: "Time [s]", yLabel: "Logic state", logarithmic: false,
          xRange: [0, 1], xFormatting: { divisions: 2, precision: 2, numberFormat: "archiveScientific", divideByFactor: 0.001, axisFont: captionFont, numberFont }, curves: [], digital: [
            { name: "Clock", members: [], events: [{ time: 0, value: "0" }, { time: 0.2, value: "1" }, { time: 0.4, value: "0" }, { time: 0.6, value: "1" }], pen: { color: "#254fcb", lineStyle: "dot", lineWidth: 2 } },
            { name: "Constant", members: [], events: [{ time: 0.3, value: "1" }] },
            { name: "Probe", members: [], events: [{ time: 0, value: "X" }, { time: 0.25, value: "Z" }, { time: 0.25, value: "?" }, { time: 0.5, value: "1" }] },
            { name: "Bus", members: ["MSB", "LSB"], bus: { numbers: 0, checked: [true, true] }, events: [{ time: 0, value: "10" }, { time: 0.25, value: "ZX" }, { time: 0.25, value: "?1" }] },
          ] }]);
        if (Reflect.get(window, "__cursorPages"))
        {
          digital.archive.plots.push({ ...digital.archive.plots[0], title: "Other diagram" });
          const other = buildPage("Second capture", [digital.archive.plots[0]]);
          stored.push({ name: other.title, run: other });
        }
        if (Reflect.get(window, "__hiddenClock"))
        {
          digital.archive.plots[0].savedView = { showAxes: true, showGrid: false, adjust: [true, false] };
          digital.archive.plots[0].savedHidden = [0];
        }
        stored.push({ name: analog.title, run: analog }, { name: digital.title, run: digital });
        active = digital.id;
        return structuredClone(status());
      }
      if (command === "stage_result_archive_visibility" || command === "stage_result_archive_view")
      {
        if (Reflect.get(window, "__rejectView")) { throw new Error("Cannot change this diagram."); }
        if (args.pageId !== active) { throw new Error("Missing archive owner."); }
        return;
      }
      if (command === "result_drawing_pen") { return { color: "#123456", lineStyle: "dash", lineWidth: 2 }; }
      if (command === "change_result_drawing_pen") { return args.pen; }
      if (command === "stage_result_archive_figure")
      {
        const archive = status().result!.archive!;
        if (Reflect.get(window, "__rejectFigure") || args.pageId !== active || args.revision !== (archive.figureRevision ?? 0))
        {
          throw new Error("Cannot change drawing.");
        }
        const figures = archive.plots[Number(args.plot)].savedFigures ??= [];
        const action = args.action as DrawingEdit;
        if (action.type === "delete") { figures.splice(action.index, 1); }
        else if (action.type === "pen") { figures[action.index].pen = action.pen; }
        else
        {
          const index = action.type === "move" ? action.index : figures.length;
          const { kind, pen, anchor } = action.type === "move" ? figures[index] : action.drawing;
          const points = action.type === "move" ? action.points : action.drawing.points;
          const objectIndex = figures[index]?.objectIndex ?? 100 + figures.length;
          figures[index] = kind === "circle" ? { kind, first: points[0], second: points[1], pen, anchor, objectIndex }
            : { kind, points, pen, anchor, objectIndex };
        }
        archive.figureRevision = (archive.figureRevision ?? 0) + 1;
        return structuredClone(status());
      }
      if (command === "stage_result_archive_grid")
      {
        if (Reflect.get(window, "__rejectGrid")) { throw new Error("Cannot change the reference."); }
        const plots = status().result!.archive!.plots;
        const target = plots[Number(args.plot)];
        if (args.pageId !== active || target.nativeGroup !== 11) { throw new Error("Wrong diagram."); }
        const slots = plots[0].gridAxes ??= [];
        slots[Number(args.slot)] = [target.xAxis!, target.yAxis!];
        return structuredClone(status());
      }
      if (command === "stage_result_archive_layout")
      {
        if (Reflect.get(window, "__rejectLayout")) { throw new Error("Cannot combine these axes."); }
        const archive = status().result!.archive!;
        for (const { plot, rows } of args.layouts as ArchiveLayout[])
        {
          archive.plots[plot].savedRows = rows.length === 1 ? undefined : rows.map(({ indexes, x, y }) => ({
            indexes, xLabel: x.title, yLabel: y.title, logarithmic: x.scale === "logarithmic",
            xRange: [x.lower, x.upper], yRange: [y.lower, y.upper],
          }));
        }
        return structuredClone(status());
      }
      if (command === "stage_result_archive_text")
      {
        if (Reflect.get(window, "__rejectText")) { throw new Error("Cannot change this label."); }
        if (args.pageId !== active) { throw new Error("Missing archive owner."); }
        return (args.action as { id?: number }).id ?? 42;
      }
      if (command === "stage_result_archive_axis" || command === "stage_result_archive_pens") { return; }
      if (command === "save_result_archive")
      {
        const outcome = (window as unknown as { __archiveSave?: string }).__archiveSave;
        if (outcome === "cancel") { return null; }
        if (outcome === "error") { throw new Error("The diagram archive could not be saved."); }
        if (args.pageId !== active) { throw new Error("The result archive is no longer active."); }
        return structuredClone(status());
      }
      if (command === "interactive_status")
      {
        return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", page: null,
          running: false, busy: false, session: null, notice: null, analysis: structuredClone(status()) };
      }
      if (command === "change_result_page")
      {
        const action = args.action as { type: string; id?: string; name?: string };
        if ((window as unknown as { __failPage?: boolean }).__failPage) { throw new Error("Owned page refusal"); }
        if (action.type === "activate") { if (!stored.some((page) => page.run.id === action.id)) { throw new Error("Missing page"); } active = action.id!; }
        if (action.type === "rename") { stored.find((page) => page.run.id === active)!.name = action.name!; }
        if (action.type === "delete")
        {
          const index = stored.findIndex((page) => page.run.id === action.id); stored.splice(index, 1);
          if (active === action.id) { active = stored[Math.min(index, stored.length - 1)]?.run.id ?? null; }
        }
        if (action.type === "clear") { stored.length = 0; active = null; }
        return structuredClone(status());
      }
      if (command === "result_defaults") { return { ...defaults }; }
      if (command === "prepare_result_text")
      {
        const draft = args.draft as { body: string; format: string };
        const lines = draft.body.split("\n").map((value) => draft.format === "Tina" && value === "\\f(n,d)"
          ? [{ type: "fraction", numerator: [{ type: "text", value: "n" }], denominator: [{ type: "text", value: "d" }] }]
          : [{ type: "text", value }]);
        return { lines, fractionDistance: 1, lineHeight: 1.2, exponentSize: 0.65, exponentOverlap: 0.4,
          indexSize: 0.65, indexOverlap: 0.4, specialOverlap: 0.4 };
      }
      if (command === "change_result_defaults")
      {
        const change = args.change as { type: string; value: number };
        if (change.type === "width") { defaults.curveWidth = change.value; } else { defaults.vectorStyle = change.value; }
        return { ...defaults };
      }
      if (command === "validate_curve_presentation")
      {
        if ((window as unknown as { __delayValidation?: boolean }).__delayValidation) { await new Promise((resolve) => Object.assign(window, { __finishValidation: resolve })); }
        if ((args.presentation as { title: string }).title === "Reject") { throw new Error("Owned validation refusal"); }
        return structuredClone(args.presentation);
      }
      if (command === "validate_axis_presentation")
      {
        const axis = structuredClone(args.presentation) as { lower: number; upper: number; scale: string };
        if (!Number.isFinite(axis.upper - axis.lower) || axis.lower > axis.upper || (axis.scale === "logarithmic" && axis.lower <= 0)) { throw new Error("Axis range must be ordered and positive for logarithmic display"); }
        if (axis.lower === axis.upper) { axis.upper += 1e-9; }
        return axis;
      }
      if (command === "analysis_run")
      {
        if ((window as unknown as { __failNextRun?: boolean }).__failNextRun) { throw new Error("Owned run refusal"); }
        result = { ...result, id: `owned-result-${++generation}`, curveWidth: defaults.curveWidth };
        if (fixture === "history") { result = { ...result, table: { ...result.table, rows: result.table.rows.map((row) => [row[0], row[1] * 2, row[2]]) } }; }
        stored.push({ name: result.title, run: structuredClone(result) }); active = result.id; return structuredClone(result);
      }
      if (command === "help_contents") { return; }
      if (command === "validate_result_print")
      {
        const printing = window as unknown as { __delayPrint?: boolean; __rejectPrint?: boolean };
        if (printing.__delayPrint) { await new Promise((resolve) => Object.assign(window, { __finishPrint: resolve })); }
        if (printing.__rejectPrint) { throw new Error("The result page cannot be printed."); }
        return;
      }
      return structuredClone(snapshot);
    } } });
  }, emptySnapshot);
});

async function open(page: Page, fixture = "sweep")
{
  await page.goto(`/?resultFixture=${fixture}`);
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function viewCommand(dialog: Locator, name: string)
{
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await dialog.getByRole("menuitem", { name, exact: true }).click();
}

test("workbench themes persist and keep analysis and schematic ink legible", async ({ page }, info) =>
{
  const dialog = await open(page);
  const workbench = page.locator(".workbench");
  const theme = dialog.getByRole("combobox", { name: "Theme", exact: true });
  const trace = dialog.locator("[data-result-curve='0'] .curve-line").first();
  await expect(trace).toBeVisible();
  const points = await trace.getAttribute("points");
  for (const [mode, minimum] of [["dark", 4.5], ["light", 4.5], ["contrast", 7]] as const)
  {
    await theme.selectOption(mode);
    await expect(workbench).toHaveAttribute("data-theme", mode);
    const ratios = await dialog.evaluate(element =>
    {
      function luminance(rgb: string)
      {
        const [r, g, b] = rgb.match(/\d+/g)!.map(Number).map(value => value / 255)
          .map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      }
      const sheet = luminance(getComputedStyle(element.querySelector(".results-window-content")!).backgroundColor);
      const colors = Array.from(element.querySelectorAll(".curve-line"), line => getComputedStyle(line).stroke);
      const probe = document.createElement("span");
      element.append(probe);
      for (const ink of ["var(--wire)", "var(--symbol)", "var(--text)"])
      {
        probe.style.color = ink;
        colors.push(getComputedStyle(probe).color);
      }
      probe.remove();
      return colors.map(luminance).map(v => (Math.max(sheet, v) + 0.05) / (Math.min(sheet, v) + 0.05));
    });
    expect(Math.min(...ratios)).toBeGreaterThanOrEqual(minimum);
    await expect(trace).toHaveAttribute("points", points!);
    if (mode === "contrast") { await dialog.screenshot({path: info.outputPath("contrast.png")}); }
  }
  await page.reload();
  await expect(workbench).toHaveAttribute("data-theme", "contrast");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(theme).toHaveValue("contrast");
  await dialog.getByRole("button", { name: "Close Analysis results" }).click();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-appearance"]').click();
  await page.locator('[data-command-id="theme-light"]').click();
  await expect(workbench).toHaveAttribute("data-theme", "light");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(theme).toHaveValue("light");
});

test("workbench themes survive blocked storage within the session", async ({page}) =>
{
  await page.addInitScript(() =>
  {
    for (const name of ["getItem", "setItem"] as const)
    {
      const prior = Storage.prototype[name];
      Object.defineProperty(Storage.prototype, name, { value(...args: string[]) {
        if (args[0] === "tiara.workbench-theme.v1") { throw new Error("storage disabled"); }
        return Reflect.apply(prior, this, args);
      } });
    }
  });
  const dialog = await open(page);
  await dialog.getByRole("combobox", {name: "Theme"}).selectOption("light");
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme", "light");
  await dialog.getByRole("button", {name: "Close Analysis results"}).click();
  await page.getByRole("button", {name: "Toggle theme"}).click();
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme", "dark");
});

test("Separate curves splits every diagram and preserves selection, visibility and samples", async function separatePageCurves({ page })
{
  const dialog = await open(page, "diagrams");
  await dialog.getByLabel("Select A", { exact: true }).check();
  await dialog.getByLabel("Show B", { exact: true }).uncheck();
  await viewCommand(dialog, "Separate curves");
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows.getByRole("heading")).toHaveText(["A", "B"]);
  await expect(rows.nth(1).locator("[data-result-curve]")).toHaveCount(0);
  await expect(dialog.getByLabel("Select A", { exact: true })).toBeChecked();
  await dialog.getByLabel("Result diagram").selectOption("1");
  await expect(rows.getByRole("heading")).toHaveText(["A", "B"]);
  await expect(rows.nth(1).locator('[data-result-curve="1"]')).toHaveCount(1);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator(".run-results .ac-plot h3")).toHaveText(["Gain", "Gain", "Phase", "Phase"]);
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(rows).toHaveCount(2);
  await expect(dialog.getByLabel("Show B", { exact: true })).not.toBeChecked();
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(dialog.getByRole("table").getByRole("row").nth(2).getByRole("cell")).toHaveText(["1.000000", "2.000000", "0.02000000"]);
});

test("Separate outputs groups unindexed stepped traces by source after a title edit", async function separatePageOutputs({ page })
{
  const dialog = await open(page, "families");
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows).toHaveCount(0);
  await dialog.getByLabel("Select Z [I1=2]", { exact: true }).check();
  await dialog.getByRole("button", { name: "Properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await properties.getByLabel("Title", { exact: true }).fill("A · Case 3");
  await properties.getByLabel("Line style", { exact: true }).selectOption("dot");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await viewCommand(dialog, "Separate outputs");
  await expect(rows.getByRole("heading")).toHaveText(["A [I1=1], A [I1=2]", "Z [I1=1], A · Case 3"]);
  await expect(rows.nth(1).locator('[data-result-curve="2"] polyline.curve-line')).toHaveAttribute("stroke-dasharray", "2 3");
  await viewCommand(dialog, "Separate curves");
  await expect(rows.getByRole("heading")).toHaveText(["A [I1=1]", "A [I1=2]", "Z [I1=1]", "A · Case 3"]);
  await dialog.getByLabel("Result row").selectOption({ label: "4" });
  await viewCommand(dialog, "Separate outputs");
  await expect(dialog.getByLabel("Result row")).toHaveValue("0");
  await expect(rows.nth(1).locator('[data-result-curve="2"]')).toHaveCount(1);
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.getByLabel("Select A · Case 3", { exact: true })).toBeChecked();
  await expect(dialog.locator('[data-result-curve="2"] polyline.curve-line')).toHaveAttribute("stroke-dasharray", "2 3");
});

test("Collect curves restores a common axis pair over automatic rows without losing cursors", async function collectPageCurves({ page })
{
  const dialog = await open(page, "indexed");
  await dialog.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const at = await screenPoint(dialog.locator('[data-curve-row="0"] svg.result-canvas'), 448, 278);
  await page.mouse.click(at.x, at.y);
  await dialog.getByLabel("Show High::2 [I1=2]", { exact: true }).uncheck();
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.locator("svg.result-canvas")).toHaveCount(1);
  await expect(dialog.locator("[data-result-curve]")).toHaveCount(3);
  await expect(dialog.locator('[data-result-cursor="A"]')).toHaveCount(1);
  await expect(dialog.getByRole("region", { name: "Cursor A readout" })).toContainText("Low::1 [I1=1]");
  await expect(dialog.getByLabel("Result row")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator(".run-results svg")).toHaveCount(1);
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(dialog.locator("[data-curve-row]")).toHaveCount(0);
  await viewCommand(dialog, "Separate curves");
  await expect(dialog.locator("[data-curve-row]")).toHaveCount(4);
  await expect(dialog.locator('[data-curve-row="0"] [data-result-cursor="A"]')).toHaveCount(1);
  await expect(dialog.locator('[data-curve-row="3"] [data-result-curve]')).toHaveCount(0);
});

test("analytic grid navigates every sample and copies the exact value without changing output order", async ({ page }) =>
{
  const dialog = await open(page, "analytic");
  const diagrams = dialog.locator("[data-curve-row]");
  await expect(diagrams.nth(0).locator("[data-result-curve='1']")).toHaveCount(1);
  const original = await diagrams.locator("polyline.curve-line").evaluateAll(lines => lines.map(line => line.getAttribute("points")));
  expect(original).toHaveLength(2);
  const grid = async () =>
  {
    await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
    await dialog.getByRole("menuitemcheckbox", { name: "Grid view", exact: true }).click();
  };
  await grid();
  const table = dialog.getByRole("table", { name: "Analysis values" });
  await expect(table).toHaveAttribute("aria-rowcount", "206");
  await expect(table.getByRole("columnheader")).toHaveText(["Time [s]", "Resistor:2 [V]", "Capacitor:1 [V]"]);
  const active = table.locator('td[tabindex="0"]');
  await active.focus();
  await page.keyboard.press("End");
  await page.keyboard.press("PageDown");
  const exact = String(5 - 5 / Math.E);
  await expect(active).toBeFocused();
  await expect(active).toHaveAccessibleName(exact);
  await expect(active).toHaveText("3.160603");
  await expect(table.locator("tbody tr").first()).toHaveAttribute("aria-rowindex", "102");
  await expect(dialog.getByText("Rows 101–200 of 205")).toBeVisible();
  // Exercise the copy event with a private data store, leaving the OS clipboard alone.
  const copied = await active.evaluate(cell =>
  {
    const clipboardData = new DataTransfer();
    cell.dispatchEvent(new ClipboardEvent("copy", { bubbles: true, cancelable: true, clipboardData }));
    return clipboardData.getData("text/plain");
  });
  expect(copied).toBe(exact);
  await page.keyboard.press("ArrowUp");
  await expect(active).toBeFocused();
  await expect(dialog.getByText("Rows 1–100 of 205")).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowLeft");
  await expect(active).toHaveText("1.839397");
  await page.keyboard.press("ArrowRight");
  await dialog.getByRole("checkbox", { name: "Full precision" }).check();
  await expect(active).toHaveText(exact);
  await active.press("Control+End");
  await expect(dialog.getByText("Rows 201–205 of 205")).toBeVisible();
  await expect(active).toBeFocused();
  await active.press("Control+Home");
  await expect(active).toHaveText("0");
  await expect(active).toBeFocused();
  await grid();
  await expect(dialog.getByRole("tab", { name: "Curves", exact: true })).toHaveAttribute("aria-selected", "true");
  expect(await diagrams.locator("polyline.curve-line").evaluateAll(lines => lines.map(line => line.getAttribute("points")))).toEqual(original);
  await viewCommand(dialog, "Collect curves");
  await viewCommand(dialog, "Separate outputs");
  await grid();
  await dialog.getByRole("button", { name: "Next analysis rows" }).click();
  await expect(table.locator("tbody tr").first().getByRole("cell").nth(2)).toHaveAttribute("title", exact);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  const docked = page.getByRole("table", { name: "Analysis values" });
  await docked.locator('td[tabindex="0"]').press("Control+End");
  await expect(docked.getByRole("cell").last()).toBeFocused();
  await page.keyboard.press("PageUp");
  await expect(docked.locator('td[tabindex="0"]')).toBeInViewport();
  await expect(page.getByText("Rows 101–200 of 205")).toBeVisible();
});

test("indexed outputs retain their sample columns and curve IDs in separate rows", async function indexedOutputRows({ page })
{
  const dialog = await open(page, "indexed");
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows).toHaveCount(2);
  const upper = rows.nth(0); const lower = rows.nth(1);
  await expect(upper.getByRole("heading")).toHaveText("Low::1 [I1=1], Low::1 [I1=2]");
  await expect(lower.getByRole("heading")).toHaveText("High::2 [I1=1], High::2 [I1=2]");
  await expect(upper.locator("[data-result-curve]")).toHaveCount(2);
  await expect(upper.locator('[data-result-curve="1"]')).toHaveCount(1);
  await expect(lower.locator('[data-result-curve="0"]')).toHaveCount(1);
  // The two groups have identical shape but differ in voltage by a factor of 100.
  const points = (row: Locator, index: number) => row.locator(`[data-result-curve="${index}"] polyline.curve-line`).getAttribute("points");
  expect(await points(upper, 1)).toEqual(await points(lower, 0));
  const at = await screenPoint(upper.locator("svg.result-canvas"), 448, 278);
  await page.mouse.click(at.x, at.y);
  await expect(dialog.getByRole("checkbox", { name: "Select Low::1 [I1=1]" })).toBeChecked();
  await dialog.getByRole("checkbox", { name: "Show Low::1 [I1=2]" }).uncheck();
  await expect(upper.locator("[data-result-curve]")).toHaveCount(1);
  await expect(lower.locator("[data-result-curve]")).toHaveCount(2);
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  const table = dialog.getByRole("table", { name: "Analysis values" });
  await expect(table.getByRole("columnheader")).toHaveText(["V1", "High::2 [I1=1]", "Low::1 [I1=1]", "High::2 [I1=2]", "Low::1 [I1=2]"]);
  await expect(table.getByRole("row").nth(2).getByRole("cell")).toHaveText(["1.000000", "200.0000", "2.000000", "400.0000", "4.000000"]);
  await dialog.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(upper.locator('[data-result-curve="3"]')).toHaveCount(0);
  await expect(lower.locator("[data-result-curve]")).toHaveCount(2);
});

test("separated rows retain independent axis edits and zoom in both views", async ({ page }) =>
{
  const dialog = await open(page, "indexed");
  const upper = dialog.locator('[data-curve-row="0"]'); const lower = dialog.locator('[data-curve-row="1"]');
  const lines = (row: Locator) => row.locator("polyline.curve-line").first();
  const original = await lines(upper).getAttribute("points");
  await dialog.getByLabel("Result row").selectOption({ label: "2" });
  await expect(dialog.getByLabel("Result row")).toHaveValue("1");
  await dialog.getByLabel("Result axis", { exact: true }).selectOption("y");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Y axis properties" });
  await properties.getByLabel("Title", { exact: true }).fill("High voltage");
  await properties.getByLabel("Manual scale", { exact: true }).check();
  await properties.getByLabel("Lower limit", { exact: true }).fill("0");
  await properties.getByLabel("Upper limit", { exact: true }).fill("1000");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(lower.locator('[data-axis-title="y"]')).toHaveText("High voltage");
  await expect(upper.locator('[data-axis-title="y"]')).toHaveText("Value");
  expect(await lines(upper).getAttribute("points")).toEqual(original);
  const changed = await lines(lower).getAttribute("points");
  expect(changed).not.toEqual(original);
  const svg = upper.locator("svg.result-canvas");
  await dialog.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(svg, 130, 70); const end = await screenPoint(svg, 710, 300);
  await page.mouse.move(start.x, start.y); await page.mouse.down();
  await page.mouse.move(end.x, end.y); await page.mouse.up();
  await expect(dialog.getByLabel("Result row")).toHaveValue("0");
  expect(await lines(upper).getAttribute("points")).not.toEqual(original);
  expect(await lines(lower).getAttribute("points")).toEqual(changed);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator('.run-results [data-axis-title="y"]')).toHaveText(["Value", "High voltage"]);
  await expect(page.locator(".ac-plot").first().getByRole("checkbox")).toHaveCount(2);
});

async function screenPoint(svg: Locator, x: number, y: number)
{
  return svg.evaluate((element, at) =>
  {
    const point = new DOMPoint(at[0], at[1]).matrixTransform((element as SVGSVGElement).getScreenCTM()!);
    return { x: point.x, y: point.y };
  }, [x, y]);
}

async function observeAudio(page: Page)
{
  await page.addInitScript(() =>
  {
    const starts: { offset?: number; duration?: number }[] = [];
    const contexts: BaseAudioContext[] = [];
    Object.assign(window, { __audioStarts: starts, __audioContexts: contexts });
    const { start } = AudioBufferSourceNode.prototype;
    AudioBufferSourceNode.prototype.start = function (when?: number, offset?: number, duration?: number)
    {
      start.call(this, when, offset, duration);
      starts.push({ offset, duration });
      contexts.push(this.context);
    };
  });
  return () => page.evaluate(() => (window as unknown as { __audioStarts: { offset: number; duration: number }[] }).__audioStarts);
}

function audioContextStates(page: Page)
{
  return page.evaluate(() => (window as unknown as { __audioContexts: BaseAudioContext[] }).__audioContexts.map(({ state }) => state));
}

async function setManualXRange(page: Page, results: Locator, lower: string, upper: string)
{
  await results.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const axis = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await axis.getByLabel("Manual scale", { exact: true }).check();
  await axis.getByLabel("Lower limit", { exact: true }).fill(lower);
  await axis.getByLabel("Upper limit", { exact: true }).fill(upper);
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  await expect(axis).not.toBeVisible();
}

async function openProcessor(results: Locator, name: "Add curves..." | "Evaluate...")
{
  await results.getByRole("menuitem", { name: "Process", exact: true }).click();
  await results.getByRole("menuitem", { name, exact: true }).click();
  const dialog = results.getByRole("dialog", { name: "Post-processor", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("Post-processor adds captured curves by identity, reuses existing traces and cancels pending edits", async ({ page }) =>
{
  const results = await open(page, "audio");
  await results.getByLabel("Show SP1", { exact: true }).uncheck();
  const dialog = await openProcessor(results, "Add curves...");
  await dialog.getByLabel("Filter", { exact: true }).fill("sp");
  const available = dialog.getByRole("listbox", { name: "Available curves" });
  const pending = dialog.getByRole("listbox", { name: "Curves to insert" });
  await expect(available.locator("option")).toHaveText(["SP1", "SP2"]);
  await available.selectOption(["1", "2"]);
  await dialog.getByRole("button", { name: "Add >>", exact: true }).click();
  await expect(available.locator("option")).toHaveCount(0);
  await expect(pending.locator("option")).toHaveText(["SP1", "SP2"]);
  await pending.selectOption("1");
  await dialog.getByRole("button", { name: "<< Remove", exact: true }).click();
  await expect(available.locator("option")).toHaveText(["SP2"]);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(results.getByLabel("Show SP1", { exact: true })).not.toBeChecked();
  await openProcessor(results, "Add curves...");
  await available.selectOption("1");
  await dialog.getByRole("button", { name: "Add >>", exact: true }).click();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(results.getByLabel("Show SP1", { exact: true })).toBeChecked();
  await expect(results.locator("[data-result-curve]")).toHaveCount(3);
});

test("Post-processor validates a captured function before preview and creates only on OK", async ({ page }) =>
{
  const results = await open(page, "audio");
  await viewCommand(results, "Separate curves");
  await expect(results.locator("[data-curve-row]")).toHaveCount(3);
  const dialog = await openProcessor(results, "Evaluate...");
  const expression = dialog.getByLabel("Line Edit", { exact: true });
  const name = dialog.getByLabel("New function name", { exact: true });
  const create = dialog.getByRole("button", { name: "Create", exact: true });
  await expression.fill("1/0");
  await create.click();
  await expect(dialog.getByRole("alert")).toContainText("Undefined expression at sample 1");
  await expect(name).toHaveValue("MyFunction1");
  await expect(dialog.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await expression.fill("");
  const available = dialog.getByRole("listbox", { name: "Available curves" });
  await available.selectOption("1");
  await dialog.getByRole("button", { name: "Add curve", exact: true }).click();
  await dialog.getByRole("combobox", { name: "Built-in functions", exact: true }).selectOption({ label: "-" });
  await available.selectOption("2");
  await dialog.getByRole("button", { name: "Add curve", exact: true }).click();
  await expect(expression).toHaveValue("SP1(t)-SP2(t)");
  await name.fill("Difference");
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();
  await expect(dialog.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(name).toHaveValue("Difference");
  await create.click();
  await expect(name).toHaveValue("MyFunction2");
  await expect(dialog.getByRole("listbox", { name: "Curves to insert" }).locator("option")).toHaveText(["Difference"]);
  await expect(results.getByLabel("Show Difference", { exact: true })).toHaveCount(0);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(results.getByLabel("Show Difference", { exact: true })).toBeChecked();
  await expect(results.locator("[data-curve-row] h3")).toHaveText(["V(out)", "SP1", "SP2", "Difference"]);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const cells = results.getByRole("table", { name: "Analysis values" }).locator("tbody tr").nth(1).locator("td");
  await expect(cells).toHaveText([1, 2, 0.5, 0.2, 0.5 - 0.2].map(value => value.toPrecision(7)));
  await editCommand(results, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ meta }] = await copiedSelections(page);
  expect(meta.sampleRevision).toBe("with-formula");
  expect(meta.text.split("\r\n").slice(2, 5)).toEqual([
    "time\tV(out)\ttime\tSP1\ttime\tSP2\ttime\tDifference",
    "0.25\t1\t0.25\t0\t0.25\t0\t0.25\t0",
    "1\t2\t1\t0.5\t1\t0.2\t1\t0.3",
  ]);
});

test("Post-processor keeps XY fields separate and refuses AC plots without source phasors", async ({ page }) =>
{
  const results = await open(page, "audio");
  const dialog = await openProcessor(results, "Evaluate...");
  await dialog.getByLabel("XY Plot").check();
  await dialog.getByLabel("Line Edit - X Part").fill("SP1(t)");
  await dialog.getByLabel("Line Edit - Y Part").fill("SP1(t)-SP2(t)");
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();
  await expect(dialog.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(call => call.command === "process_result_curves").map(call => call.args)).toEqual([{ request: {
    id: "owned-result-1", name: "Transient Analysis", plot: 0, selected: [], sampleRevision: "speaker-samples", preview: true,
    definitions: [{ name: "MyFunction1", expression: "SP1(t)-SP2(t)", xExpression: "SP1(t)" }],
  } }]);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  const ac = await open(page, "ac");
  await ac.getByRole("menuitem", { name: "Process", exact: true }).click();
  await expect(ac.getByRole("menuitem", { name: "Evaluate...", exact: true })).toBeDisabled();
  await ac.getByRole("menuitem", { name: "Add curves...", exact: true }).click();
  await expect(ac.getByRole("dialog", { name: "Post-processor" })).toContainText("Run an AC transfer analysis");
});

async function exportResults(page: Page, results: Locator, name: "As Text..." | "Picture...")
{
  await page.evaluate(() => Reflect.deleteProperty(window, "__resultExport"));
  await results.getByRole("menuitem", { name: "File", exact: true }).click();
  await results.getByRole("menuitem", { name: "Export", exact: true }).click();
  await results.getByRole("menuitem", { name, exact: true }).click();
  await expect.poll(() => page.evaluate(() => Reflect.has(window, "__resultExport"))).toBe(true);
  await expect(results.getByRole("alert")).toHaveCount(0);
  return page.evaluate(() => Reflect.get(window, "__resultExport") as { meta: unknown; text: string; svg: string });
}

test("result export writes the selected curve and all unrounded table rows despite pagination", async ({ page }) =>
{
  const results = await open(page, "long");
  await results.getByLabel("Select I(out)", { exact: true }).check();
  const curve = await exportResults(page, results, "As Text...");
  expect(curve.meta).toMatchObject({ target: "curve", id: "owned-result-1", plot: 0 });
  expect(curve.text).toBe("V1\tI(out)\r\n" + Array.from({ length: 101 }, (_, i) => i + "\t" + 3 * i + "\r\n").join(""));
  await expect(results.getByLabel("Select I(out)", { exact: true })).toBeChecked();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await results.getByRole("button", { name: "Next analysis rows", exact: true }).click();
  const table = await exportResults(page, results, "As Text...");
  expect(table.text).toBe("V1\tV(out)\tI(out)\r\n" + Array.from({ length: 101 }, (_, i) => i + "\t" + 2 * i + "\t" + 3 * i + "\r\n").join(""));
  await expect(results.getByText("Rows 101–101 of 101")).toBeVisible();
});

// The browser's regional number format can differ from both navigator.language and Node.
function exportDecimal(page: Page)
{
  return page.evaluate(() => (1.1).toLocaleString().slice(1, -1));
}

test("result export keeps the active diagram, original gaps and revision after cancelling", async ({ page }) =>
{
  const results = await open(page, "ac");
  await results.getByLabel("Result diagram").selectOption("1");
  const phase = await exportResults(page, results, "As Text...");
  expect(phase.meta).toMatchObject({ target: "diagram", plot: 1 });
  expect(phase.text).toBe("*Frequency\tV(out)\r\n10\t-170\r\n\t\r\n1000\t170\r\n");
  await expect(results.getByLabel("Result diagram")).toHaveValue("1");
  const transient = await open(page, "audio");
  const output = await exportResults(page, transient, "As Text...");
  expect(output.meta).toMatchObject({ sampleRevision: "speaker-samples" });
  const decimal = await exportDecimal(page);
  expect(output.text).toContain(`0${decimal}25\t1\t0\t0\r\n`);
});

test("result export retains digital holds in the image and original named member transitions in the table", async ({ page }) =>
{
  const results = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await results.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const waveforms = results.getByRole("img", { name: "Digital waveforms" });
  const clock = await waveforms.locator(".digital-waveform path").first().getAttribute("d");
  expect(clock).toContain("H");
  await results.getByLabel("Select Bus", { exact: true }).check();
  const diagram = await exportResults(page, results, "As Text...");
  const decimal = await exportDecimal(page);
  expect(diagram.text).toBe(`Time\tMSB\tLSB\r\n0\t1\t0\r\n0${decimal}25\t1\t0\r\n0${decimal}25\tZ\tX\r\n0${decimal}25\tZ\tX\r\n0${decimal}25\t?\t1\r\n1\t?\t1\r\n`);
  const picture = await exportResults(page, results, "Picture...");
  expect(picture.meta).toMatchObject({ id: "owned-result-3", name: "Saved digital", target: "picture" });
  expect(picture.svg).toContain(clock);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await results.getByLabel("Curve", { exact: true }).selectOption("3");
  const table = await exportResults(page, results, "As Text...");
  expect(table.text).toBe(`Time [s]\tMSB\tLSB\r\n0\t1\t0\r\n0${decimal}25\tZ\tX\r\n0${decimal}25\t?\t1\r\n`);
});

test("result export draws every row of the active stack without exporting selection outlines", async ({ page }) =>
{
  const results = await open(page, "diagrams");
  await results.getByLabel("Select A", { exact: true }).check();
  await viewCommand(results, "Separate curves");
  const traces = results.locator("[data-result-curve] polyline.curve-line");
  await expect(traces).toHaveCount(2);
  const points = await traces.evaluateAll(nodes => nodes.map(node => node.getAttribute("points")));
  const picture = await exportResults(page, results, "Picture...");
  for (const title of ["A", "B"]) { expect(picture.svg).toContain(">" + title + "</text>"); }
  for (const series of points) { expect(picture.svg).toContain(series); }
  expect(picture.svg.match(/<polyline /g)).toHaveLength(2);
  await expect(results.getByLabel("Select A", { exact: true })).toBeChecked();
});

test("result export includes Fourier coefficients and frequency in text and mode-2 stems at display size", async ({ page }) =>
{
  const results = await open(page, "series");
  const text = await exportResults(page, results, "As Text...");
  const decimal = await exportDecimal(page);
  expect(text.text).toBe(`Harmonic\tFrequency [Hz]\tReal coefficient\tImaginary coefficient\r\n0\t0\t3\t0\r\n1\t1000\t2\t-1${decimal}5\r\n`);
  const diagram = results.locator("svg[data-result-canvas]");
  const size = await diagram.evaluate(node => ({ width: Math.round(node.getBoundingClientRect().width), height: Math.round(node.getBoundingClientRect().height) }));
  const stems = await diagram.locator("[data-result-stems]").getAttribute("d");
  expect(stems?.match(/V/g)).toHaveLength(2);
  const picture = await exportResults(page, results, "Picture...");
  expect(picture).toMatchObject({ ...size, ink: true, opaque: true });
  expect(picture.svg).toContain(stems);
  await expect(diagram.locator("[data-result-stems]")).toHaveAttribute("d", stems ?? "");
});

async function exportWav(results: Locator)
{
  await results.getByRole("menuitem", { name: "File", exact: true }).click();
  await results.getByRole("menuitem", { name: "Export", exact: true }).click();
  await results.getByRole("menuitem", { name: "WAV...", exact: true }).click();
}

test("WAV export sends only selected curves or falls back to the first group", async ({ page }) =>
{
  const results = await open(page, "audio");
  await setManualXRange(page, results, "1.25", "4.25");
  await results.getByRole("checkbox", { name: "Select SP2", exact: true }).check();
  await exportWav(results);
  await results.getByRole("checkbox", { name: "Select SP2", exact: true }).uncheck();
  await exportWav(results);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(({ command }) => command === "export_result_wav")).toEqual([
    { command: "export_result_wav", args: { pageId: "owned-result-1", sampleRevision: "speaker-samples", selectedColumns: [3] } },
    { command: "export_result_wav", args: { pageId: "owned-result-1", sampleRevision: "speaker-samples", selectedColumns: undefined } },
  ]);
  await expect(results.getByRole("alert")).toHaveCount(0);
});

test("WAV export can cancel before checking for audio and reports the relevant missing curves", async ({ page }) =>
{
  const results = await open(page);
  const curve = results.getByRole("checkbox", { name: "Select V(out)", exact: true });
  await curve.check();
  await page.evaluate(() => Object.assign(window, { __cancelWavExport: true }));
  await exportWav(results);
  await expect(results.getByRole("alert")).toHaveCount(0);
  await expect(curve).toBeChecked();
  await page.evaluate(() => Object.assign(window, { __cancelWavExport: false }));
  await exportWav(results);
  await expect(results.getByRole("alert")).toContainText("The selected curves have no speaker audio.");
  await curve.uncheck();
  await exportWav(results);
  await expect(results.getByRole("alert")).toContainText("The first curve group has no speaker audio.");
});

test("reopened speaker diagrams play and export the selected archive plot", async ({ page }) =>
{
  const starts = await observeAudio(page);
  const results = await open(page, "audio");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "speaker" }));
  await results.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await expect(results.getByRole("tab", { name: "Saved speakers", exact: true, selected: true })).toBeVisible();
  const play = results.getByRole("button", { name: "Play sound", exact: true });
  await expect(play).toBeDisabled();
  await results.getByLabel("Result diagram", { exact: true }).selectOption({ label: "Speakers" });
  await results.getByRole("checkbox", { name: "Select SP2", exact: true }).check();
  await expect(play).toBeEnabled();
  await play.click();
  await expect.poll(starts).toEqual([{ offset: 0, duration: 5 }]);
  await play.click();
  await exportWav(results);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  const args = { pageId: "owned-result-2", sampleRevision: undefined, selectedColumns: [2], plotIndex: 1 };
  expect(calls.filter(({ command }) => ["analysis_result_wav", "export_result_wav"].includes(command))).toEqual([
    { command: "analysis_result_wav", args },
    { command: "export_result_wav", args },
  ]);
  await expect(results.getByRole("alert")).toHaveCount(0);
});

test("plays only the visible interval of selected speakers and clears its moving marker on stop", async ({ page }) =>
{
  const starts = await observeAudio(page);
  const results = await open(page, "audio");
  const play = results.getByRole("button", { name: "Play sound", exact: true });
  const marker = results.locator("[data-result-playback-position]");
  await expect(play).toBeDisabled();
  await results.getByRole("checkbox", { name: "Select V(out)", exact: true }).check();
  await expect(play).toBeDisabled();
  await results.getByRole("checkbox", { name: "Select SP2", exact: true }).check();
  await results.getByRole("checkbox", { name: "Select SP1", exact: true }).check();
  await expect(play).toBeEnabled();
  await setManualXRange(page, results, "1.25", "4.25");
  await play.click();
  await expect(play).toHaveAttribute("aria-pressed", "true");
  await expect.poll(starts).toEqual([{ offset: 1.25, duration: 3 }]);
  await expect(marker).toBeVisible();
  const firstPosition = await marker.getAttribute("x");
  await expect.poll(() => marker.getAttribute("x")).not.toBe(firstPosition);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(({ command }) => command === "analysis_result_wav")).toEqual([{
    command: "analysis_result_wav",
    args: { pageId: "owned-result-1", sampleRevision: "speaker-samples", selectedColumns: [1, 3, 2] },
  }]);
  await play.click();
  await expect(play).toHaveAttribute("aria-pressed", "false");
  await expect(marker).toHaveCount(0);
  await expect.poll(() => audioContextStates(page)).toEqual(["closed"]);
});

test("the playhead tracks whole milliseconds and clips to each split plot", async function splitPlayhead({ page })
{
  await page.addInitScript(() =>
  {
    // Keep the clock stationary between assertions, independent of host load.
    AudioBufferSourceNode.prototype.start = function (when = 0)
    {
      Object.defineProperty(this.context, "currentTime", {
        get: () => when + ((window as unknown as { __elapsed?: number }).__elapsed ?? 0),
      });
    };
  });
  const results = await open(page, "audio");
  await results.getByRole("checkbox", { name: "Select SP1", exact: true }).check();
  await viewCommand(results, "Separate curves");
  await setManualXRange(page, results, "0.5", "4.5");
  const play = results.getByRole("button", { name: "Play sound", exact: true });
  const markers = results.locator("[data-result-playback-position]");
  const advance = (elapsed: number) => page.evaluate((seconds) =>
    { Object.assign(window, { __elapsed: seconds }); }, elapsed);
  const positions = () => markers.evaluateAll(elements => elements.map(marker => Number(marker.getAttribute("x")) + 0.75));
  // Only the active row uses the manual range. The other plots keep the
  // original 0.25 to 5 second range and track the same audio instant.
  const automatic = (seconds: number) => 78 + (seconds - 0.25) / (5 - 0.25) * 740;
  const expected = (seconds: number, first?: number) =>
    [...(first === undefined ? [] : [first]), automatic(seconds), automatic(seconds)];
  await play.click();
  await expect.poll(positions).toEqual(expected(0.5, 78));
  await expect(markers.first()).toHaveAttribute("y", "30");
  await expect(markers.first()).toHaveAttribute("height", "310");
  await advance(2.0009);
  await expect.poll(positions).toEqual(expected(2.5, 448));
  await setManualXRange(page, results, "3", "4");
  await expect.poll(positions).toEqual(expected(2.5));
  await advance(2.5001);
  await expect.poll(positions).toEqual(expected(3, 78));
  await advance(3.5001);
  await expect.poll(positions).toEqual(expected(4, 818));
  await advance(3.7);
  await expect.poll(positions).toEqual(expected(4.2));
  await expect(play).toHaveAttribute("aria-pressed", "true");
  await play.click();
  await expect(play).toHaveAttribute("aria-pressed", "false");
  await expect(markers).toHaveCount(0);
});

for (const kind of ["computed", "reopened"])
{
  test(`playback completion releases the timer, marker and audio for ${kind} speakers`, async function playbackCompletion({ page })
  {
    await observeAudio(page);
    await page.addInitScript(() =>
    {
      const timers = new Set<number>();
      const browser: Window = window;
      const schedule = browser.setInterval.bind(browser);
      const clear = browser.clearInterval.bind(browser);
      browser.setInterval = (callback: TimerHandler, delay?: number, ...args: unknown[]) =>
      {
        const timer = schedule(callback, delay, ...args);
        if (delay === 200) { timers.add(timer); }
        return timer;
      };
      browser.clearInterval = (timer?: number) =>
      {
        if (timer !== undefined) { timers.delete(timer); }
        clear(timer);
      };
      Object.assign(window, { __positionTimers: timers });
    });
    const results = await open(page, "audio");
    if (kind === "reopened")
    {
      await page.evaluate(() => Object.assign(window, { __archiveChoice: "speaker" }));
      await results.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
      await expect(results.getByRole("tab", { name: "Saved speakers", exact: true, selected: true })).toBeVisible();
      await results.getByLabel("Result diagram", { exact: true }).selectOption({ label: "Speakers" });
    }
    await results.getByRole("checkbox", { name: "Select SP2", exact: true }).check();
    await setManualXRange(page, results, "0.5", "1.75");
    const play = results.getByRole("button", { name: "Play sound", exact: true });
    const marker = results.locator("[data-result-playback-position]");
    const timers = () => page.evaluate(() => (window as unknown as { __positionTimers: Set<number> }).__positionTimers.size);
    await play.click();
    await expect(play).toHaveAttribute("aria-pressed", "true");
    await expect(marker).toBeVisible();
    expect(await timers()).toBe(1);
    await expect(play).toHaveAttribute("aria-pressed", "false");
    await expect(play).toBeEnabled();
    await expect(marker).toHaveCount(0);
    expect(await timers()).toBe(0);
    await expect.poll(() => audioContextStates(page)).toEqual(["closed"]);
  });
}

test("cleans up after completion, backend errors, and closing with audio still loading", async ({ page }) =>
{
  const starts = await observeAudio(page);
  const results = await open(page, "audio");
  const play = results.getByRole("button", { name: "Play sound", exact: true });
  await results.getByRole("checkbox", { name: "Select SP1", exact: true }).check();
  await setManualXRange(page, results, "0.5", "1.25");
  await play.click();
  await expect.poll(starts).toEqual([{ offset: 0.5, duration: 0.75 }]);
  await expect(results.locator("[data-result-playback-position]")).toBeVisible();
  await expect(play).toHaveAttribute("aria-pressed", "false");
  await expect(results.locator("[data-result-playback-position]")).toHaveCount(0);
  await expect.poll(() => audioContextStates(page)).toEqual(["closed"]);

  await page.evaluate(() => Object.assign(window, { __failWav: true }));
  await play.click();
  await expect(results.getByRole("alert")).toContainText("Owned result audio refused");
  await expect(play).toHaveAttribute("aria-pressed", "false");

  await page.evaluate(() => Object.assign(window, { __failWav: false, __deferWav: true }));
  await play.click();
  await expect(play).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => page.evaluate(() => "__finishWav" in window)).toBe(true);
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await expect(results).not.toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishWav: () => void }).__finishWav());
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(play).toHaveAttribute("aria-pressed", "false");
  expect(await starts()).toEqual([{ offset: 0.5, duration: 0.75 }]);
});

test("diagram text previews equations, stages placement, and keeps edits scoped to its curve or digital diagram", async ({ page }) =>
{
  const prints = await observePrint(page);
  const results = await open(page, "ac");
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  const toolbar = results.getByRole("toolbar", { name: "Results tools" });
  const textTool = toolbar.getByRole("button", { name: "Text", exact: true });
  const figures = results.locator('[aria-label="Text annotation"]');
  await textTool.click();
  await editor.getByRole("button", { name: "Fraction", exact: true }).click();
  await expect(editor.getByRole("textbox", { name: "Text", exact: true })).toHaveValue("\\f(n,d)");
  await editor.getByRole("button", { name: "Preview", exact: true }).click();
  const preview = editor.getByRole("region", { name: "Text preview" });
  await expect(preview.getByText("n", { exact: true })).toBeVisible();
  await expect(preview.getByText("d", { exact: true })).toBeVisible();
  await expect(preview.locator("[data-equation-text] line").first()).toHaveAttribute("x2", /[1-9]/);
  await editor.getByLabel("Text font family").fill("Consolas");
  await editor.getByLabel("Text font size").fill("16");
  await editor.getByLabel("Text font bold").check();
  await editor.getByLabel("Background", { exact: true }).check();
  await editor.getByLabel("Background color", { exact: true }).fill("#123456");
  await editor.getByLabel("Border", { exact: true }).check();
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(figures).toHaveCount(0);
  const plot = results.getByRole("img", { name: "Nyquist interactive plot", exact: true });
  const start = await screenPoint(plot, 220, 100);
  await page.mouse.move(start.x, start.y);
  await expect(plot.locator("[data-result-text-preview] [data-result-text-frame]")).toBeVisible();
  await page.keyboard.down("Shift"); await page.mouse.click(start.x, start.y); await page.keyboard.up("Shift");
  await expect(figures).toHaveCount(0);
  await page.mouse.click(start.x, start.y);
  await expect(figures).toHaveCount(1);
  await expect(textTool).toHaveAttribute("aria-pressed", "false");
  await expect(figures.locator("[data-result-text-frame]")).toHaveAttribute("fill", "#123456");
  await expect(figures.getByText("n", { exact: true })).toHaveCSS("font-family", "Consolas");
  await expect(figures.getByText("n", { exact: true })).toHaveCSS("font-weight", "700");
  const save = toolbar.getByRole("button", { name: "Save", exact: true });
  await expect(save).toBeEnabled();
  await results.press("Control+s");
  const saves = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => call.command === "save_result_archive").map(call => call.args));
  await expect.poll(saves).toMatchObject([{ saveAs: false, plots: [
    { text: [{ draft: { body: "\\f(n,d)", format: "Tina", font: { family: "Consolas", bold: true, sizePoints: 16 },
      background: "#123456", border: true }, position: [expect.closeTo(0.25, 2), expect.closeTo(0.25, 2)], row: 0 }] },
    expect.anything(),
  ] }]);

  await figures.press("Enter");
  const properties = page.getByRole("dialog", { name: "Text properties", exact: true });
  const body = properties.getByRole("textbox", { name: "Text", exact: true });
  await body.fill("Cancelled");
  await properties.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(figures.getByText("n", { exact: true })).toBeVisible();
  await figures.press("Enter");
  await expect(body).toHaveValue("\\f(n,d)");
  await body.fill("AC response");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(figures.locator("[data-equation-text]").getByText("AC response", { exact: true })).toBeVisible();
  const before = await screenPoint(plot, 226, 106);
  const after = await screenPoint(plot, 316, 171);
  await page.mouse.move(before.x, before.y);
  await page.mouse.down(); await page.mouse.move(after.x, after.y, { steps: 4 }); await page.mouse.up();
  const moved = await figures.evaluate((node) =>
  {
    const matrix = (node as SVGGElement).transform.baseVal.consolidate()!.matrix;
    return [Math.round(matrix.e), Math.round(matrix.f)];
  });
  expect(moved).toEqual([310, 165]);

  await results.getByLabel("Result diagram").selectOption("1");
  await expect(figures).toHaveCount(0);
  await results.getByLabel("Result diagram").selectOption("0");
  await expect(figures.locator("[data-equation-text]").getByText("AC response", { exact: true })).toBeVisible();
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  const digital = results.getByRole("img", { name: "Digital waveforms", exact: true });
  await expect(digital).toBeVisible();
  await textTool.click();
  await editor.getByRole("textbox", { name: "Text", exact: true }).fill("Clock edges");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  const location = await screenPoint(digital, 375, 60);
  await page.mouse.click(location.x, location.y);
  await expect(figures.locator("[data-equation-text]").getByText("Clock edges", { exact: true })).toBeVisible();
  const tabs = results.getByRole("tablist", { name: "Result pages" });
  await tabs.getByRole("tab", { name: "AC Transfer Characteristic", exact: true }).click();
  const response = figures.locator("[data-equation-text]").getByText("AC response", { exact: true });
  await expect(response).toBeVisible();
  await expect(figures).toHaveCount(1);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await results.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/diagram-text.png" });
  }
  await printFromMenu(results);
  await expect.poll(prints).toEqual([1]);
  await expectPrintedSurface(page, results, "AC Transfer Characteristic", response);
  await results.press("Control+s");
  await expect.poll(saves).toHaveLength(2);
  const updated = (await saves())[1] as { plots: { text?: unknown[] }[] };
  expect(updated).toMatchObject({ plots: [
    { text: [{ draft: { body: "AC response" }, position: [expect.closeTo(310 / 880, 2), expect.closeTo(165 / 400, 2)] }] },
    expect.anything(),
  ] });
  expect(updated.plots[1].text ?? []).toHaveLength(0);
  await figures.press("Delete");
  await expect(figures).toHaveCount(0);
  await expect(save).toBeEnabled();
  await tabs.getByRole("tab", { name: "Saved digital", exact: true }).click();
  await expect(figures.locator("[data-equation-text]").getByText("Clock edges", { exact: true })).toBeVisible();
  await figures.press("Enter");
  await body.fill("Clock edges revised");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(figures.locator("[data-equation-text]").getByText("Clock edges revised")).toBeVisible();
  await printFromMenu(results);
  await expect.poll(prints).toEqual([1, 2]);
  await expectPrintedSurface(page, results, "Saved digital", figures.locator("[data-equation-text]").getByText("Clock edges revised"));
  await results.press("Control+Shift+s");
  await expect.poll(saves).toHaveLength(3);
  expect((await saves())[2]).toMatchObject({ saveAs: true });
  const actions = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => call.command === "stage_result_archive_text").map(call => call.args));
  expect(actions).toMatchObject([
    { plot: 0, action: { type: "insert", label: { draft: { body: "Clock edges" }, row: 0 } } },
    { plot: 0, action: { type: "edit", id: 42, draft: { body: "Clock edges revised" } } },
  ]);
});

test("archive Save commands use the edited page and keep edits after a cancelled or refused write", async ({ page }) =>
{
  const dialog = await open(page);
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await tabs.getByRole("tab", { name: "Saved transfer" }).click();
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  const rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("Edited transfer");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Edited transfer");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const axis = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await axis.getByLabel("Title", { exact: true }).fill("Trial input");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Trial input");
  await dialog.getByLabel("Select V(out)", { exact: true }).check();
  await dialog.getByRole("button", { name: "Properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await expect(properties.getByLabel("Title", { exact: true })).toHaveAttribute("readonly", "");
  await properties.getByLabel("Line width", { exact: true }).selectOption("4");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.locator(".curve-line")).toHaveCSS("stroke-width", "4px");
  const calls = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: Record<string, unknown> }[] }).__calls);

  await page.evaluate(() => Object.assign(window, { __archiveSave: "cancel" }));
  await page.keyboard.press("Control+Shift+s");
  await expect.poll(async () => (await calls()).filter((call) => call.command === "save_result_archive").length).toBe(1);
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Edited transfer");
  await page.evaluate(() => Object.assign(window, { __archiveSave: "error" }));
  await dialog.getByRole("menuitem", { name: "File", exact: true }).click();
  await dialog.getByRole("menuitem", { name: "Save Ctrl+S", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("could not be saved");
  await expect(dialog.locator(".curve-line")).toHaveCSS("stroke-width", "4px");
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Trial input");
  await page.evaluate(() => Object.assign(window, { __archiveSave: "success" }));
  await page.keyboard.press("Control+Shift+s");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await dialog.getByRole("toolbar").getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(async () => (await calls()).filter((call) => call.command === "save_result_archive").length).toBe(4);
  const archiveCalls = (await calls()).filter(({ command }) => command.startsWith("stage_result_archive_") || command === "save_result_archive");
  expect(archiveCalls.map(({ command }) => command)).toEqual([
    "stage_result_archive_axis", "stage_result_archive_pens", "save_result_archive", "save_result_archive", "save_result_archive", "save_result_archive",
  ]);
  expect(new Set(archiveCalls.map(({ args }) => args.pageId)).size).toBe(1);
  expect(archiveCalls.slice(2).map(({ args }) => args.saveAs)).toEqual([true, false, true, false]);
});

test("computed Save sends independent axes and collects without stale row bindings", async ({ page }) =>
{
  const dialog = await open(page, "indexed");
  const saves = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: { plots: { rows?: unknown }[] } }[] }).__calls.filter(call => call.command === "save_result_archive"));
  await page.keyboard.press("Control+s");
  await expect.poll(saves).toMatchObject([{ args: { plots: [{
    rows: [
      { indexes: [1, 3], y: { lower: 1, upper: 6 }, unzoomedY: [1, 6] },
      { indexes: [0, 2], y: { lower: 100, upper: 600 }, unzoomedY: [100, 600] },
    ],
  }] } }]);
  await viewCommand(dialog, "Separate curves");
  await page.keyboard.press("Control+s");
  await expect.poll(async () => (await saves())[1]?.args.plots[0].rows).toMatchObject([1, 3, 0, 2].map(index => ({ indexes: [index] })));
  await viewCommand(dialog, "Collect curves");
  await page.keyboard.press("Control+s");
  await expect.poll(saves).toHaveLength(3);
  expect((await saves())[2].args.plots[0].rows).toBeUndefined();
});

test("saved TDR rows reopen in grid order and target the correct native axis", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "rows" }) && true);
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows.getByRole("heading")).toHaveText(["V(2)", "V(1)"]);
  const lines = rows.locator("polyline.curve-line");
  expect(await lines.nth(1).getAttribute("points")).toEqual(await lines.nth(0).getAttribute("points"));
  await expect(rows.first().locator('[aria-label="Text annotation"]')).toHaveCount(0);
  await expect(rows.last().locator('[aria-label="Text annotation"] text')).toHaveText("Lower trace");
  await dialog.getByLabel("Result row").selectOption({ label: "2" });
  await dialog.getByLabel("Result axis", { exact: true }).selectOption("y");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const axis = page.getByRole("dialog", { name: "Y axis properties" });
  await axis.getByLabel("Title", { exact: true }).fill("Changed");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  await expect(rows.locator('[data-axis-title="y"]')).toHaveText(["Top", "Changed"]);
  expect(await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls.find(call => call.command === "stage_result_archive_axis")?.args)).toMatchObject({ plot: 0, axis: { rowY: 1 } });
  await page.evaluate(() => Reflect.set(window, "__rejectLayout", true));
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.getByText(/Cannot combine these axes/)).toBeVisible();
  await expect(rows.locator('[data-axis-title="y"]')).toHaveText(["Top", "Changed"]);
  await page.evaluate(() => Reflect.set(window, "__rejectLayout", false));
  await viewCommand(dialog, "Collect curves");
  await expect(rows).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await viewCommand(dialog, "Separate outputs");
  await expect(rows.locator('[data-axis-title="y"]')).toHaveText(["Top", "Changed"]);
  await expect(rows.last().locator('[aria-label="Text annotation"] text')).toHaveText("Lower trace");
  const stages = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls
    .filter(call => call.command === "stage_result_archive_layout").map(call => call.args));
  expect(stages.slice(1)).toMatchObject([
    { layouts: [{ plot: 0, rows: [{ indexes: [0, 1] }] }] },
    { layouts: [{ plot: 0, rows: [{ indexes: [1], y: { title: "Top" } }, { indexes: [0], y: { title: "Changed" } }] }] },
  ]);
  await expect(dialog.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator('.run-results [data-axis-title="y"]')).toHaveText(["Top", "Changed"]);
});

test("computed AC Save As sends every chart and retains the computed result", async ({ page }) =>
{
  const dialog = await open(page, "ac");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const axis = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await axis.getByLabel("Title", { exact: true }).fill("Edited real axis");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Edited real axis");
  await page.keyboard.press("Control+Shift+s");
  const saves = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls.filter((call) => call.command === "save_result_archive"));
  await expect.poll(saves).toMatchObject([{ args: { pageId: "owned-result-1", saveAs: true, plots: [
    { x: { title: "Edited real axis", scale: "linear" }, curves: [{ title: "V(out)" }] },
    { x: { title: "Frequency [Hz]", scale: "logarithmic", lower: 10, upper: 1000 }, curves: [{ title: "V(out)" }] },
  ] } }]);
  await expect(dialog.getByRole("tab", { name: "AC Transfer Characteristic", selected: true })).toBeVisible();
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Edited real axis");
});

test("digital cursor times, held bus states and active cursor stay local to each page and diagram", async ({ page }) =>
{
  const dialog = await open(page);
  const toolbar = dialog.getByRole("toolbar");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture", __cursorPages: true }));
  await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  const canvas = dialog.getByRole("img", { name: "Digital waveforms" });
  const a = dialog.getByRole("region", { name: "Cursor A readout" });
  const b = dialog.getByRole("region", { name: "Cursor B readout" });
  const selectB = b.getByRole("button", { name: "Cursor B" });
  const delta = dialog.getByRole("region", { name: "Cursor differences" });
  const diagram = dialog.getByLabel("Result diagram", { exact: true });
  const at = await screenPoint(canvas, 144 + 714 * 0.1, 35);
  await page.mouse.click(at.x, at.y);
  await expect(a).toContainText("Constant—");
  await expect(a).toContainText("MSB = 1, LSB = 0");
  const clicked = await a.locator("dd").first().innerText();
  expect(Number(clicked)).toBeCloseTo(0.1, 2);
  await selectB.click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowLeft");
  await expect(b.locator("dd").first()).toHaveText("0.6");
  await expect(b).toContainText("MSB = ?, LSB = 1");
  expect(Number(await delta.locator("dd").innerText())).toBeCloseTo(0.6 - Number(clicked), 8);
  await diagram.selectOption("1");
  await expect(canvas.locator(".digital-cursor")).toHaveCount(0);
  await canvas.focus();
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowRight");
  await expect(a.locator("dd").first()).toHaveText("0.2");
  await diagram.selectOption("0");
  await expect(a.locator("dd").first()).toHaveText(clicked);
  await dialog.getByRole("tab", { name: "Second capture" }).click();
  await expect(canvas.locator(".digital-cursor")).toHaveCount(0);
  await canvas.focus();
  await page.keyboard.press("End");
  await expect(a.locator("dd").first()).toHaveText("1");
  await dialog.getByRole("tab", { name: "Saved digital" }).click();
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await dialog.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(canvas.locator(".digital-cursor")).toHaveCount(2);
  await expect(a.locator("dd").first()).toHaveText(clicked);
  await expect(selectB).toHaveAttribute("aria-pressed", "true");
  await canvas.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(b.locator("dd").first()).toHaveText("0.5");
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/digital-cursors.png" }); }
});

test("saved analog and digital axis formatting survives acceptance without edits", async ({ page }) =>
{
  const dialog = await open(page);
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  const ticks = dialog.locator('[data-axis-tick="x"]');
  await expect(ticks).toHaveText(["0.00", "5.00E2", "1.00E3"]);
  await expect(ticks.first()).toHaveCSS("font-style", "italic");
  await expect(ticks.first()).toHaveCSS("fill", "rgb(52, 86, 120)");
  await dialog.locator('[data-axis-title="x"]').dblclick();
  const editor = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await expect(editor.getByLabel("Number format")).toHaveValue("archiveScientific");
  await expect(editor.getByLabel("Divide labels by")).toHaveValue("0.001");
  await expect(editor.getByLabel("Title font family")).toHaveValue("Verdana");
  await expect(editor.getByLabel("Number font family")).toHaveValue("Consolas");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(ticks).toHaveText(["0.00", "5.00E2", "1.00E3"]);
  expect(await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls.filter((call) => call.command === "validate_axis_presentation").length)).toBe(0);

  await dialog.locator('[data-axis-title="x"]').dblclick();
  await editor.getByLabel("Number format").selectOption("engineering");
  await editor.getByLabel("Divide labels by").fill("0");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(ticks).toHaveText(["0.00", "500.00m", "1.00"]);

  await tabs.getByRole("tab", { name: "Saved transfer" }).click();
  await expect(ticks).toHaveText(["-1.0k", "1.0k", "3.0k", "5.0k"]);
  await expect(dialog.locator('[data-axis-tick="y"]')).toHaveText(["-2", "2", "6"]);
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveCSS("font-weight", "700");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  await expect(editor.getByLabel("Divisions")).toHaveValue("3");
  await expect(editor.getByLabel("Precision")).toHaveValue("1");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(ticks).toHaveText(["-1.0k", "1.0k", "3.0k", "5.0k"]);
});

test("archive Open appends pages, displays stored waveforms and preserves results on cancellation or refusal", async ({ page }) =>
{
  const dialog = await open(page);
  const toolbar = dialog.getByRole("toolbar", { name: "Results tools" });
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("DC Transfer Characteristic");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "invalid" }));
  await page.keyboard.press("Control+o");
  await expect(dialog.getByRole("alert")).toHaveText("Error: Malformed diagram archive");
  await expect(tabs.getByRole("tab")).toHaveCount(1);

  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await page.keyboard.press("Alt+f");
  await dialog.getByRole("menuitem", { name: /^Open\.\.\./ }).click();
  await expect(tabs.getByRole("tab")).toHaveCount(3);
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  const canvas = dialog.getByRole("img", { name: "Digital waveforms" });
  const clock = canvas.locator('g[aria-label="Clock"] > path').first();
  await expect(clock).toHaveAttribute("d", /M144,46 H286\.8 V24.*H858/);
  await expect(clock).toHaveAttribute("stroke-dasharray", "2 3");
  await expect(clock).toHaveCSS("stroke", "rgb(37, 79, 203)");
  await expect(clock).toHaveCSS("stroke-width", "2px");
  await expect(canvas.locator('g[aria-label="Constant"] path')).toHaveAttribute("d", /^M358\.2,66 H858$/);
  await expect(canvas.getByText("X", { exact: true })).toBeVisible();
  await expect(canvas.getByText("?", { exact: true })).toBeVisible();
  await expect(canvas.getByText("10", { exact: true })).toBeVisible();
  await dialog.getByLabel("Select Clock", { exact: true }).check();
  await dialog.getByRole("button", { name: "Properties...", exact: true }).click();
  const pen = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await expect(pen.getByLabel("Line style", { exact: true })).toHaveValue("dot");
  await pen.getByLabel("Line style", { exact: true }).selectOption("dashDot");
  await pen.getByRole("button", { name: "OK", exact: true }).click();
  await expect(clock).toHaveAttribute("stroke-dasharray", "8 3 2 3");
  await expect(clock).toHaveAttribute("d", /M144,46 H286\.8 V24.*H858/);

  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  await canvas.focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  const cursor = dialog.getByRole("region", { name: "Cursor A readout" });
  await expect(cursor.getByText("0.25", { exact: true })).toBeVisible();
  await expect(cursor.getByText("MSB = ?, LSB = 1", { exact: true })).toBeVisible();
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await dialog.getByLabel("Curve", { exact: true }).selectOption({ label: "Probe" });
  const table = dialog.getByRole("table", { name: "Digital transitions" });
  expect(await table.locator("tbody tr").allTextContents()).toEqual(["0X", "0.25Z", "0.25?", "0.51"]);
  await dialog.getByLabel("Curve", { exact: true }).selectOption({ label: "Bus" });
  expect(await table.getByRole("columnheader").allTextContents()).toEqual(["Time [s]", "MSB", "LSB"]);
  await dialog.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(cursor.getByText("0.25", { exact: true })).toBeVisible();

  await tabs.getByRole("tab", { name: "Saved transfer" }).click();
  await expect(dialog.getByRole("img")).toBeVisible();
  const transfer = dialog.locator(".curve-line");
  await expect(transfer).toHaveCSS("stroke", "rgb(178, 23, 55)");
  await expect(transfer).toHaveCSS("stroke-width", "2px");
  await expect(transfer).toHaveAttribute("stroke-dasharray", "8 4");
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(dialog.getByRole("table", { name: "Archived analysis values" })).toContainText("Output [V]");
});

test("result pages retain independent presentation, exact names and active raw data", async ({ page }) =>
{
  let dialog = await open(page, "history");
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const axis = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await axis.getByLabel("Title", { exact: true }).fill("Retained X");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  const canvas = dialog.getByRole("img");
  await dialog.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const sample = await screenPoint(canvas, 448, 278); await page.mouse.click(sample.x, sample.y);
  await dialog.getByLabel("Select V(out)", { exact: true }).check();
  await dialog.getByRole("toolbar").getByRole("button", { name: "Zoom in", exact: true }).click();
  const from = await screenPoint(canvas, 263, 107.5); const to = await screenPoint(canvas, 633, 262.5);
  await page.mouse.move(from.x, from.y); await page.mouse.down(); await page.mouse.move(to.x, to.y); await page.mouse.up();
  const retainedPoints = await canvas.locator('[data-result-curve="0"] .curve-line').getAttribute("points");
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await dialog.getByRole("menuitemcheckbox", { name: "Display grid", exact: true }).click();
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  let rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("  First page  ");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("tablist", { name: "Result pages", exact: true }).getByRole("tab")).toHaveText(["  First page  "]);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  dialog = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const tabs = dialog.getByRole("tablist", { name: "Result pages", exact: true }).getByRole("tab");
  await expect(tabs).toHaveCount(2);
  await expect(dialog.getByLabel("Show I(out)", { exact: true })).toBeChecked();
  await tabs.first().click();
  await expect(dialog.getByLabel("Show I(out)", { exact: true })).not.toBeChecked();
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Retained X");
  await expect(canvas.locator('[data-result-curve="0"] .curve-line')).toHaveAttribute("points", retainedPoints!);
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).toBeChecked();
  await expect(canvas.locator('[data-result-cursor="A"]')).toHaveCount(1);
  await dialog.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await expect(dialog.getByRole("region", { name: "Cursor A readout", exact: true })).toContainText("4.000000000");
  await expect(canvas.locator(".result-grid")).toHaveCount(0);
  await tabs.first().focus();
  await page.keyboard.press("End");
  await expect(tabs.last()).toHaveAttribute("aria-selected", "true");
  await expect(tabs.last()).toBeFocused();
  await expect(dialog.getByLabel("Show I(out)", { exact: true })).toBeChecked();
  await expect(canvas.locator(".result-grid")).toHaveCount(1);
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(dialog.getByRole("table").locator('td[title="32"]')).toHaveCount(1);
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(tabs.last()).toHaveText("");
  await expect(tabs.last()).toHaveAccessibleName("Unnamed result page 2");
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  await rename.getByLabel("Page name", { exact: true }).fill("  ");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(tabs.last()).toHaveText("  ", { useInnerText: true });
  await expect(tabs.last()).toHaveAccessibleName("Unnamed result page 2");
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  await rename.getByLabel("Page name", { exact: true }).fill("Discard");
  await rename.getByRole("button", { name: "Cancel", exact: true }).click();
  expect(await tabs.last().textContent()).toBe("  ");
  await tabs.first().click();
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(dialog.getByRole("table").locator('td[title="32"]')).toHaveCount(0);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator('.run-results [data-axis-title="x"]')).toHaveText("Retained X");
});

test("page deletion and confirmed clearing preserve the empty window and repeat request", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  const rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("Rejected");
  await page.evaluate(() => Object.assign(window, { __failPage: true }));
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(rename.getByRole("alert")).toContainText("Owned page refusal");
  await rename.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.evaluate(() => Object.assign(window, { __failPage: false }));
  await dialog.getByRole("button", { name: "Clear all...", exact: true }).click();
  const clear = page.getByRole("dialog", { name: "Clear all result pages", exact: true });
  await expect(clear.getByRole("button", { name: "Save...", exact: true })).toBeDisabled();
  await clear.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog.getByRole("tablist", { name: "Result pages", exact: true }).getByRole("tab")).toHaveCount(1);
  await dialog.getByRole("button", { name: "Delete page", exact: true }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText("No result pages.", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Page name...", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(dialog.getByRole("tablist", { name: "Result pages", exact: true }).getByRole("tab")).toHaveCount(1);
  await dialog.getByRole("button", { name: "Clear all...", exact: true }).click();
  await clear.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog.getByText("No result pages.", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Close Analysis results", exact: true })).toBeFocused();
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await expect(page.getByRole("tab", { name: "Output", exact: true })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(dialog.getByText("No result pages.", { exact: true })).toBeVisible();
});

test("axis properties stage manual geometry, labels and fonts in both result views", async ({ page }) =>
{
  const dialog = await open(page);
  const line = dialog.locator('[data-result-curve="0"] .curve-line');
  const original = await line.getAttribute("points");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  let properties = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await properties.getByLabel("Title", { exact: true }).fill("Input voltage");
  await properties.getByLabel("Manual scale", { exact: true }).check();
  await properties.getByLabel("Lower limit", { exact: true }).fill("-4");
  await properties.getByLabel("Upper limit", { exact: true }).fill("8");
  await properties.getByLabel("Divisions", { exact: true }).fill("4");
  await properties.getByLabel("Precision", { exact: true }).fill("2");
  await properties.getByLabel("Number format", { exact: true }).selectOption("fixed");
  await properties.getByLabel("Title font family", { exact: true }).fill("Courier New");
  await properties.getByLabel("Title font bold", { exact: true }).check();
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties).not.toBeVisible();
  const points = (await line.getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  expect(points[0][0]).toBeCloseTo(78 + 740 / 3);
  expect(points[4][0]).toBeCloseTo(78 + 740 * 2 / 3);
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Input voltage");
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveCSS("font-family", '"Courier New"');
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveCSS("font-weight", "700");
  await expect(dialog.locator('[data-axis-tick="x"]')).toHaveCount(5);
  await expect(dialog.locator('[data-axis-tick="x"]').first()).toHaveText("-4.00");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  properties = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await properties.getByLabel("Title", { exact: true }).fill("Discard");
  await page.keyboard.press("Escape");
  await expect(dialog.locator('[data-axis-title="x"]')).toHaveText("Input voltage");
  await dialog.getByRole("button", { name: "Automatic axis range", exact: true }).click();
  await expect(line).toHaveAttribute("points", original!);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.locator('.run-results [data-axis-title="x"]')).toHaveText("Input voltage");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  await expect(properties.getByLabel("Title", { exact: true })).toHaveValue("Input voltage");
});

test("logarithmic Y geometry keeps gaps and original source values", async ({ page }) =>
{
  const dialog = await open(page, "mixed");
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  await dialog.getByLabel("Result axis", { exact: true }).selectOption("y");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Y axis properties", exact: true });
  await properties.getByLabel("Manual scale", { exact: true }).check();
  await properties.getByLabel("Lower limit", { exact: true }).fill("1");
  await properties.getByLabel("Upper limit", { exact: true }).fill("100");
  await properties.getByLabel("Scale", { exact: true }).selectOption("logarithmic");
  await properties.getByLabel("Divisions", { exact: true }).fill("2");
  await properties.getByLabel("Precision", { exact: true }).fill("1");
  await properties.getByLabel("Number format", { exact: true }).selectOption("scientific");
  await properties.getByLabel("Divide labels by", { exact: true }).fill("10");
  await properties.getByLabel("Number font italic", { exact: true }).check();
  await properties.getByLabel("Number font theme color", { exact: true }).uncheck();
  await properties.getByLabel("Number font color", { exact: true }).fill("#abcdef");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  const curve = dialog.locator('[data-result-curve="0"]');
  await expect(curve.locator("circle")).toHaveCount(1);
  await expect(curve.locator(".curve-line")).toHaveCount(1);
  const points = (await curve.locator(".curve-line").getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  expect(points[0][0]).toBeCloseTo(78 + 740 * 2 / 3);
  expect(points[1][0]).toBeCloseTo(78 + 740);
  expect(points.map((point) => point[1])).toEqual([185, 30]);
  await expect(curve.locator("circle")).toHaveAttribute("cy", "340");
  await expect(dialog.locator('[data-axis-tick="y"]')).toHaveText(["1.0e-1", "1.0e+0", "1.0e+1"]);
  await expect(dialog.locator('[data-axis-tick="y"]').first()).toHaveCSS("font-style", "italic");
  await expect(dialog.locator('[data-axis-tick="y"]').first()).toHaveCSS("fill", "rgb(171, 205, 239)");
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  const compact = page.getByRole("img", { name: "Analysis curves", exact: true });
  await expect(compact.locator("circle")).toHaveCount(1);
  await expect(compact.locator(".curve-line")).toHaveCount(1);
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(page.getByRole("table", { name: "Analysis values", exact: true }).locator('td[title="-1"]')).toHaveCount(1);
});

test("invalid axis edits preserve live state and automatic range resets only the selected axis", async ({ page }) =>
{
  const dialog = await open(page);
  const line = dialog.locator('[data-result-curve="0"] .curve-line'); const original = await line.getAttribute("points");
  await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "X axis properties", exact: true });
  await properties.getByLabel("Lower limit", { exact: true }).fill("9");
  await properties.getByLabel("Upper limit", { exact: true }).fill("2");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties.getByRole("alert")).toContainText("ordered");
  await expect(line).toHaveAttribute("points", original!);
  await properties.getByLabel("Lower limit", { exact: true }).fill("");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties.getByRole("alert")).toContainText("finite");
  await properties.getByLabel("Manual scale", { exact: true }).check();
  await properties.getByLabel("Lower limit", { exact: true }).fill("0");
  await properties.getByLabel("Upper limit", { exact: true }).fill("1e-320");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties.getByRole("alert")).toContainText("plot coordinates");
  await expect(line).toHaveAttribute("points", original!);
  await properties.getByRole("button", { name: "Cancel", exact: true }).click();
  for (const [axis, lower, upper] of [["x", "-4", "8"], ["y", "0", "32"]])
  {
    await dialog.getByLabel("Result axis", { exact: true }).selectOption(axis);
    await dialog.getByRole("button", { name: "Axis properties...", exact: true }).click();
    const editor = page.getByRole("dialog", { name: `${axis.toUpperCase()} axis properties`, exact: true });
    await editor.getByLabel("Manual scale", { exact: true }).check();
    await editor.getByLabel("Lower limit", { exact: true }).fill(lower);
    await editor.getByLabel("Upper limit", { exact: true }).fill(upper);
    await editor.getByRole("button", { name: "OK", exact: true }).click();
  }
  await dialog.getByRole("button", { name: "Automatic axis range", exact: true }).click();
  const current = (await line.getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  const before = original!.split(" ").map((point) => point.split(",").map(Number));
  expect(current.map((point) => point[1])).toEqual(before.map((point) => point[1]));
  expect(current[0][0]).toBeCloseTo(78 + 740 / 3);
  await dialog.getByRole("toolbar").getByRole("button", { name: "100%", exact: true }).click();
  await expect(line).toHaveAttribute("points", original!);
});

test("results surface preserves reference controls, scopes menu focus and separates selection from visibility", async ({ page }) =>
{
  const dialog = await open(page);
  const menu = dialog.getByRole("menubar", { name: "Results menu" });
  expect(await menu.getByRole("menuitem").allTextContents()).toEqual(["File", "Edit", "View", "Process", "Help"]);
  expect(await dialog.getByRole("toolbar").getByRole("button").allTextContents()).toEqual(["Open", "Save", "Copy", "Select", "Zoom in", "Zoom out", "100%", "Grid", "Text", "Pointer", "Line", "Circle", "Curve", "Cursor", "Play sound"]);
  await expect(dialog.getByRole("toolbar").getByRole("button", { name: "Pointer", exact: true })).toBeDisabled();
  await expect(dialog.getByRole("toolbar").getByRole("button", { name: "Play sound", exact: true })).toBeDisabled();
  const grid = dialog.getByRole("toolbar").getByRole("button", { name: "Grid", exact: true });
  await expect(grid).toHaveAttribute("aria-pressed", "true");
  await grid.click();
  await expect(grid).toHaveAttribute("aria-pressed", "false");
  await expect(dialog.locator(".result-grid")).toHaveCount(0);
  await grid.click();
  await expect(dialog.locator(".result-grid")).toHaveCount(1);
  await page.keyboard.press("Alt+f");
  await expect(dialog.getByRole("menu", { name: "File", exact: true })).toBeVisible();
  expect(await dialog.getByRole("menu", { name: "File", exact: true }).getByRole("menuitem").allTextContents()).toEqual(["Open...Ctrl+O", "SaveCtrl+S", "Save As...Ctrl+Shift+S", "Export›", "Print...Ctrl+P", "Close"]);
  await page.keyboard.press("Escape");
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  await dialog.getByRole("img").focus(); await page.keyboard.press("Control+a");
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).toBeChecked();
  await expect(dialog.getByLabel("Select I(out)", { exact: true })).toBeChecked();
  await expect(dialog.getByLabel("Show I(out)", { exact: true })).not.toBeChecked();
  await expect(dialog.locator('[data-result-curve="0"] .result-selection')).toHaveCSS("stroke-width", "3px");
  await expect(dialog.locator('[data-result-curve="0"] .curve-line')).toHaveCSS("stroke-width", "1px");
  await dialog.getByRole("toolbar").getByRole("button", { name: "Select", exact: true }).click();
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).not.toBeChecked();
  await page.keyboard.press("Control+n"); await page.keyboard.press("Control+Alt+d");
  await page.keyboard.press("Escape"); await expect(dialog).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls);
  expect(calls.some((call) => ["analysis_run", "new_document", "edit"].includes(call.command))).toBe(false);
  await dialog.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await expect(page.getByRole("button", { name: "Open Analysis results", exact: true })).toBeFocused();
});

test("one-shot rectangle zoom changes real geometry, cancels and restores automatic ranges", async ({ page }) =>
{
  const dialog = await open(page);
  const canvas = dialog.getByRole("img");
  const line = canvas.locator('[data-result-curve="0"] polyline');
  const original = await line.getAttribute("points");
  const tools = dialog.getByRole("toolbar");
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 263, 107.5); const end = await screenPoint(canvas, 633, 262.5);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  await expect(tools.getByRole("button", { name: "Select", exact: true })).toHaveAttribute("aria-pressed", "true");
  expect((await line.getAttribute("points"))!.split(" ")[0].split(",").map(Number)[0]).toBeCloseTo(78 - 740 / 2);
  const zoomed = await line.getAttribute("points");
  await canvas.focus(); await page.keyboard.press("Shift+ArrowRight");
  expect(await line.getAttribute("points")).not.toBe(zoomed);
  await tools.getByRole("button", { name: "100%", exact: true }).click();
  await expect(line).toHaveAttribute("points", original!);
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y);
  await expect(canvas.locator(".result-zoom-box")).toHaveCount(1);
  await page.keyboard.press("Escape"); await page.mouse.up();
  await expect(canvas.locator(".result-zoom-box")).toHaveCount(0);
  await expect(line).toHaveAttribute("points", original!);
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  await tools.getByRole("button", { name: "Zoom out", exact: true }).click();
  expect((await line.getAttribute("points"))!.split(" ")[0].split(",").map(Number)[0]).toBeCloseTo(78 - 740 / 6);
});

test("Zoom out at full extent leaves automatic limits responsive to visibility", async function zoomOutFullExtent({ page })
{
  const dialog = await open(page);
  const line = dialog.locator('[data-result-curve="0"] .curve-line');
  const original = await line.getAttribute("points");
  await dialog.getByRole("toolbar").getByRole("button", { name: "Zoom out", exact: true }).click();
  await expect(line).toHaveAttribute("points", original!);
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  // Without the lower current trace the first voltage point is the Y minimum.
  await expect(line).toHaveAttribute("points", /^78,340 /);
  await dialog.getByLabel("Show I(out)", { exact: true }).check();
  await expect(line).toHaveAttribute("points", original!);
});

test("Zoom out uses visible shared bounds and rounds only the requested independent axis", async function zoomOutAxes({ page })
{
  const dialog = await open(page);
  const tools = dialog.getByRole("toolbar");
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "zoom"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = dialog.locator("[data-result-canvas]");
  const voltage = canvas.locator('[data-result-binding="0"] .curve-line');
  const current = canvas.locator('[data-result-binding="1"] .curve-line');
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await dialog.getByRole("menuitemcheckbox", { name: "Round Y axis scale" }).click();
  const out = tools.getByRole("button", { name: "Zoom out", exact: true });
  await out.click();
  const points = (line: Locator) => line.evaluate(node => node.getAttribute("points")!.split(" ").map(p => p.split(",").map(Number)));
  // X starts at 2..6. Each curve covers only half of the 0..10 domain.
  // Both share 1..7 after expansion. Voltage already covers all its data.
  const v = await points(voltage), i = await points(current);
  expect(v[0][0]).toBeCloseTo(78 - 740 / 6);
  expect(v[1][0]).toBeCloseTo(78 + 740 * 4 / 6);
  expect(i[0][0]).toBeCloseTo(v[1][0]);
  expect(i[1][0]).toBeCloseTo(78 + 740 * 9 / 6);
  expect(v.map(point => point[1])).toEqual([340, 107.5]);
  // The current axis expands from 3..5 to 2.5..5.5 and rounds to 2..6.
  expect(i.map(point => point[1])).toEqual([495, -280]);
  await dialog.getByLabel("Axis binding").selectOption("1");
  await out.click();
  expect((await points(voltage))[0][0]).toBeCloseTo(78);
  expect((await points(current))[1][0]).toBeCloseTo(78 + 740 * 10 / 8.5);
  await out.click();
  expect((await points(current))[1][0]).toBeCloseTo(818);
});

test("Zoom out expands manual log limits and refreshes anchored annotations without moving page labels", async function zoomOutAnnotations({ page })
{
  const dialog = await open(page);
  const tools = dialog.getByRole("toolbar");
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "labels"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const labels = dialog.getByRole("img", { name: "Response interactive plot" }).locator('[aria-label="Text annotation"]');
  const anchor = () => labels.last().evaluate((node: SVGGElement) => node.transform.baseVal.getItem(0).matrix.e);
  const out = tools.getByRole("button", { name: "Zoom out", exact: true });
  await setManualXRange(page, dialog, "2", "20");
  await out.click();
  // One decade grows by a quarter decade on either side.
  expect(await anchor()).toBeCloseTo(78 + 740 * (1 - Math.log10(2) + 0.25) / 1.5, 4);
  await expect(labels.first()).toHaveAttribute("transform", "translate(110 100)");
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await dialog.getByRole("menuitemcheckbox", { name: "Round X axis scale" }).click();
  await out.click();
  expect(await anchor()).toBeCloseTo(448);
  await out.click();
  expect(await anchor()).toBeCloseTo(448);
  await setManualXRange(page, dialog, "1000", "2000");
  await out.click();
  expect(await anchor()).toBeCloseTo(448);
  await expect(labels.first()).toHaveAttribute("transform", "translate(110 100)");
});

test("sample cursors read original data, navigate independently and skip AC gaps", async ({ page }) =>
{
  const dialog = await open(page, "ac");
  const canvas = dialog.getByRole("img");
  await dialog.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const at = await screenPoint(canvas, 78, 340); await page.mouse.click(at.x, at.y);
  const a = dialog.getByRole("region", { name: "Cursor A readout", exact: true });
  await expect(a).toContainText("-2.000000000"); await expect(a).toContainText("10.00000000");
  await canvas.focus(); await page.keyboard.press("ArrowRight");
  await expect(a).toContainText("1000.000000"); await expect(a).toContainText("-1.000000000");
  await dialog.getByRole("button", { name: "Cursor B", exact: true }).click();
  const other = await screenPoint(canvas, 78, 340); await page.mouse.click(other.x, other.y);
  const b = dialog.getByRole("region", { name: "Cursor B readout", exact: true });
  await canvas.focus(); await page.keyboard.press("Control+ArrowRight");
  await expect(b).toContainText("1000.000000");
  await page.keyboard.press("ArrowLeft");
  await expect(a).toContainText("10.00000000"); await expect(b).toContainText("1000.000000");
  const difference = dialog.getByRole("region", { name: "Cursor differences", exact: true });
  await expect(difference).toContainText("A − B");
  await expect(difference.locator("dd")).toHaveText(["-1.000000000", "-1.000000000"]);
  const format = dialog.getByRole("combobox", { name: "Cursor format" });
  await format.selectOption("polar");
  await expect(a.locator("dd")).toHaveText(["V(out)", "1", "2.000000000", "180.0000000", "10.00000000"]);
  await expect(b.locator("dd")).toHaveText(["V(out)", "3", Math.SQRT2.toPrecision(10), "135.0000000", "1000.000000"]);
  await expect(difference.locator("dd")).toHaveText([Math.SQRT2.toPrecision(10), "-135.0000000"]);
  const folder = process.env.TIARA_NYQUIST_SCREENSHOTS;
  if (folder) { await dialog.locator(".result-cursors").screenshot({ path: folder + "/nyquist-cursors.png" }); }
  await canvas.focus();
  await page.keyboard.press("Control+ArrowLeft");
  await expect(difference.locator("dd")).toHaveText(["0.000000000", "—"]);
  await page.keyboard.press("Control+ArrowRight");
  await expect(difference.locator("dd")).toHaveText([Math.SQRT2.toPrecision(10), "-135.0000000"]);
  await format.selectOption("rectangular");
  await expect(difference.locator("dd")).toHaveText(["-1.000000000", "-1.000000000"]);
  await format.selectOption("polar");
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  await expect(difference).toHaveCount(0);
  await expect(canvas.locator('[data-result-cursor="A"]')).toHaveCount(0);
  await dialog.getByLabel("Result diagram").selectOption("1");
  await expect(dialog.getByRole("img")).toContainText("logarithmic");
  await expect(format).toHaveCount(0);
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const log = await screenPoint(dialog.getByRole("img"), 818, 30); await page.mouse.click(log.x, log.y);
  await expect(a).toContainText("1000.000000");
  await dialog.getByLabel("Result diagram").selectOption("0");
  await expect(format).toHaveValue("polar");
  await expect(b).toContainText("135.0000000");
});

test("point results draw all measured columns and preserve values in table and cursor readouts", async ({ page }) =>
{
  const dialog = await open(page, "point");
  const canvas = dialog.getByRole("img");
  await expect(canvas.locator("[data-result-curve] circle")).toHaveCount(10);
  await expect(dialog.getByLabel("Show V(1)", { exact: true })).toBeChecked();
  await expect(dialog.getByLabel("Show V(2)", { exact: true })).toBeChecked();
  await dialog.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const at = await screenPoint(canvas, 448, 30); await page.mouse.click(at.x, at.y);
  await expect(dialog.getByRole("region", { name: "Cursor A readout", exact: true })).toContainText("10.00000000");
  await canvas.focus(); await page.keyboard.press("ArrowDown");
  await expect(dialog.getByRole("region", { name: "Cursor A readout", exact: true })).toContainText("5.000000000");
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(dialog.getByRole("table")).toContainText("V(1)");
  await expect(dialog.getByRole("table")).toContainText("10.00000");
});

test("results menus change live axes and grid, consume outside clicks and trap focus after resize", async ({ page }) =>
{
  const dialog = await open(page);
  const canvas = dialog.getByRole("img");
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await dialog.getByRole("menuitemcheckbox", { name: "Display axes", exact: true }).click();
  await expect(canvas.locator(".result-axes")).toHaveCount(0);
  await page.keyboard.press("Alt+v");
  await dialog.getByRole("menuitemcheckbox", { name: "Display grid", exact: true }).click();
  await expect(canvas.locator(".result-grid")).toHaveCount(0);
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "Edit", exact: true }).click();
  await dialog.getByLabel("Select V(out)", { exact: true }).click();
  await expect(dialog.getByRole("menu")).toHaveCount(0);
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).not.toBeChecked();
  await page.setViewportSize({ width: 900, height: 620 });
  const box = (await dialog.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0); expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(900); expect(box.y + box.height).toBeLessThanOrEqual(620);
  await dialog.getByLabel("Select I(out)", { exact: true }).focus(); await page.keyboard.press("Tab");
  expect(await dialog.evaluate((node) => node.contains(document.activeElement))).toBe(true);
  await page.keyboard.press("Alt+h");
  await dialog.getByRole("menuitem", { name: /^Contents/ }).click();
  await dialog.press("F1");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls
    .filter((call) => call.command === "help_contents").length)).toBe(2);
});

test("default width and vector style persist without changing old curves, and a later result uses the new width", async ({ page }) =>
{
  const window = await open(page);
  const line = window.locator('[data-result-curve="0"] .curve-line');
  await expect(line).toHaveCSS("stroke-width", "1px");
  await window.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await window.getByRole("menuitem", { name: "Default curve width...", exact: true }).click();
  const width = page.getByRole("dialog", { name: "Default curve width", exact: true });
  await expect(width.getByRole("radio")).toHaveCount(7);
  await expect(width.getByLabel("Hairline", { exact: true })).toBeChecked();
  await expect(width.getByLabel("Hairline", { exact: true })).toBeFocused();
  await width.getByLabel("4", { exact: true }).check();
  await width.getByRole("button", { name: "OK", exact: true }).click();
  await expect(width).toHaveCount(0); await expect(line).toHaveCSS("stroke-width", "1px");
  await window.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await window.getByRole("menuitem", { name: "Vector label style...", exact: true }).click();
  const vector = page.getByRole("dialog", { name: "Vector label style", exact: true });
  await expect(vector.getByRole("radio")).toHaveCount(3);
  await vector.getByLabel("Real + Imaginary", { exact: true }).check(); await vector.getByRole("button", { name: "Cancel", exact: true }).click();
  await window.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
  await window.getByRole("menuitem", { name: "Vector label style...", exact: true }).click();
  await expect(vector.getByRole("radio", { checked: true })).toHaveCount(0);
  await vector.getByLabel("Amplitude + Phase", { exact: true }).check(); await vector.getByRole("button", { name: "OK", exact: true }).click();
  await expect(window.locator("footer")).toContainText("New vector labels: Amplitude + Phase");
  await window.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(line).toHaveCSS("stroke-width", "1px");
  await expect(window.locator("footer")).toContainText("New curves: 4");
  await window.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(line).toHaveCSS("stroke-width", "4px");
  expect(await page.evaluate(() => (globalThis as unknown as { __calls: unknown[] }).__calls)).toContainEqual({ command: "change_result_defaults", args: { change: { type: "width", value: 4 } } });
});

test("curve properties stage the first selection and apply actual SVG styling to the shared selection", async ({ page }) =>
{
  const window = await open(page);
  await window.getByLabel("Select I(out)", { exact: true }).check();
  await window.getByRole("button", { name: "Properties...", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await expect(dialog.getByLabel("Title", { exact: true })).toHaveValue("I(out)");
  await dialog.getByLabel("Title", { exact: true }).fill("Second");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await window.getByLabel("Select V(out)", { exact: true }).check();
  await window.getByRole("button", { name: "Properties...", exact: true }).click();
  await expect(dialog.getByLabel("Title", { exact: true })).toHaveValue("Second");
  await expect(dialog.getByLabel("Shift", { exact: true })).toBeEnabled();
  await expect(dialog.getByLabel("Numbers", { exact: true })).toHaveCount(0);
  await dialog.getByLabel("Title", { exact: true }).fill("Shared");
  await dialog.getByLabel("Use theme color", { exact: true }).uncheck();
  await dialog.getByLabel("Color", { exact: true }).fill("#123abc");
  await dialog.getByLabel("Line style", { exact: true }).selectOption("dashDotDot");
  await dialog.getByLabel("Line width", { exact: true }).selectOption("5");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  for (const index of [0, 1])
  {
    const curve = window.locator(`[data-result-curve="${index}"]`);
    await expect(curve.locator("title")).toHaveText("Shared");
    await expect(curve.locator(".curve-line")).toHaveCSS("stroke-width", "5px");
    await expect(curve.locator(".curve-line")).toHaveAttribute("stroke-dasharray", "8 3 2 3 2 3");
    await expect(curve).toHaveCSS("color", "rgb(18, 58, 188)");
  }
  await window.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  const compact = page.getByRole("img", { name: "Analysis curves", exact: true });
  await expect(compact.locator("title")).toHaveText(["Shared", "Shared"]);
  await expect(compact.locator(".curve-line").first()).toHaveCSS("stroke-width", "5px");
  await page.getByLabel("Shared", { exact: true }).first().uncheck();
  await page.evaluate(() => Object.assign(globalThis, { __failNextRun: true }));
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).focus(); await page.keyboard.press("Control+Alt+l");
  await expect(page.getByRole("alert")).toContainText("Owned run refusal");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(window.locator('[data-result-curve="0"]')).toHaveCount(0);
  await expect(window.locator('[data-result-curve="1"] title')).toHaveText("Shared");
  await window.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(window.getByRole("table")).toContainText("V(out)"); await expect(window.getByRole("table")).not.toContainText("Shared");
});

test("curve errors and Cancel preserve live styling and hiding a selected curve removes its cursors", async ({ page }) =>
{
  const window = await open(page);
  await window.getByLabel("Select V(out)", { exact: true }).check();
  await window.getByRole("button", { name: "Properties...", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await expect(dialog.getByLabel("Color", { exact: true })).toHaveValue("#ba83d9");
  await dialog.getByLabel("Title", { exact: true }).fill("Reject"); await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Owned validation refusal");
  await page.keyboard.press("Control+a"); await page.keyboard.press("Alt+v");
  await expect(window.getByRole("menu")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(window.locator('[data-result-curve="0"] title')).toHaveText("V(out)");
  await window.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await window.getByRole("button", { name: "Cursor A", exact: true }).click();
  const at = await screenPoint(window.getByRole("img"), 78, 321); await page.mouse.click(at.x, at.y);
  await expect(window.locator('[data-result-cursor="A"]')).toHaveCount(1);
  await window.getByRole("button", { name: "Properties...", exact: true }).click();
  await dialog.getByLabel("Visible", { exact: true }).uncheck(); await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(window.locator('[data-result-curve="0"]')).toHaveCount(0);
  await expect(window.locator('[data-result-cursor="A"]')).toHaveCount(0);
  await expect(window.locator('[data-result-curve="1"]')).toHaveCount(1);
});

test("a busy property modal blocks schematic commands even if disabled controls lose focus", async ({ page }) =>
{
  const window = await open(page);
  await window.getByLabel("Select V(out)", { exact: true }).check(); await window.getByRole("button", { name: "Properties...", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await page.evaluate(() =>
  {
    Object.assign(globalThis, { __delayValidation: true, __f5Event: null });
    globalThis.addEventListener("keydown", (event) => { if (event.key === "F5") { Object.assign(globalThis, { __f5Event: event }); } }, true);
  });
  await dialog.getByLabel("Title", { exact: true }).focus(); await page.keyboard.press("F5");
  expect(await page.evaluate(() => (globalThis as unknown as { __f5Event: KeyboardEvent | null }).__f5Event?.defaultPrevented)).toBe(true);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("button", { name: "Running…", exact: true })).toBeDisabled();
  await page.evaluate(() => (document.activeElement as HTMLElement)?.blur());
  await page.keyboard.press("Control+n"); await page.keyboard.press("Control+Alt+d");
  const calls = await page.evaluate(() => (globalThis as unknown as { __calls: { command: string }[] }).__calls);
  expect(calls.some((call) => ["new_document", "analysis_run", "edit"].includes(call.command))).toBe(false);
  await page.evaluate(() => (globalThis as unknown as { __finishValidation: () => void }).__finishValidation());
  await expect(dialog).toHaveCount(0);
});

// Replaces window.print with a recorder that returns normally, as the native
// print dialog does when the user prints or cancels. Each entry is the number
// of validate_result_print requests already sent when printing started.
async function observePrint(page: Page)
{
  await page.addInitScript(() =>
  {
    const prints: number[] = [];
    Object.assign(window, { __prints: prints });
    window.print = () =>
    {
      const calls = (window as unknown as { __calls?: { command: string }[] }).__calls ?? [];
      prints.push(calls.filter(({ command }) => command === "validate_result_print").length);
    };
  });
  return () => page.evaluate(() => [...(window as unknown as { __prints: number[] }).__prints]);
}

function printRequests(page: Page)
{
  return page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls
    .filter(({ command }) => command === "validate_result_print").map(({ args }) => args));
}

async function printFromMenu(dialog: Locator)
{
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "File", exact: true }).click();
  await dialog.getByRole("menuitem", { name: /^Print\.\.\./ }).click();
}

async function expectPrintedSurface(page: Page, dialog: Locator, pageName: string, content: Locator)
{
  const menu = dialog.getByRole("menubar", { name: "Results menu", includeHidden: true });
  const tools = dialog.getByRole("toolbar", { name: "Results tools", includeHidden: true });
  const close = dialog.getByRole("button", { name: "Close Analysis results", exact: true, includeHidden: true });
  for (const control of [menu, tools, close]) { await expect(control).toBeVisible(); }
  await page.emulateMedia({ media: "print" });
  await expect(content).toBeVisible();
  await expect(dialog.locator(".result-print-summary strong")).toBeVisible();
  await expect(dialog.locator(".result-print-summary strong")).toHaveText(pageName);
  for (const control of [menu, tools, close]) { await expect(control).toBeHidden(); }
  await page.emulateMedia({ media: "screen" });
}

test("File Print validates the named computed page and prints the open analog results", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  const rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("Printed transfer");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(rename).toHaveCount(0);
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([1]);
  expect(await printRequests(page)).toEqual([{ id: "owned-result-1", name: "Printed transfer" }]);
  await expect(dialog).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expectPrintedSurface(page, dialog, "Printed transfer", dialog.locator('[data-result-curve="0"] polyline.curve-line'));
});

test("Ctrl+P prints archived digital and analog pages by their current names", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  await page.keyboard.press("Control+p");
  await expect.poll(prints).toEqual([1]);
  expect(await printRequests(page)).toEqual([{ id: "owned-result-3", name: "Saved digital" }]);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  const waveforms = dialog.getByRole("img", { name: "Digital waveforms" });
  await expectPrintedSurface(page, dialog, "Saved digital", waveforms.locator('g[aria-label="Bus (MSB, LSB)"]'));
  await page.emulateMedia({ media: "print" });
  await expect(dialog.locator(".result-print-legend span")).toHaveText(["Bus (MSB, LSB)"]);
  await expect(waveforms.locator('g[aria-label="Clock"] > path').first()).toBeVisible();
  await expect(waveforms.getByText("10", { exact: true })).toBeVisible();
  await expect(waveforms.getByText("?1", { exact: true })).toBeVisible();
  await page.emulateMedia({ media: "screen" });

  await tabs.getByRole("tab", { name: "Saved transfer" }).click();
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([1, 2]);
  expect((await printRequests(page))[1]).toEqual({ id: "owned-result-2", name: "Saved transfer" });
  await expectPrintedSurface(page, dialog, "Saved transfer", dialog.locator("polyline.curve-line").first());
});

test("printed bus tables retain member order and both states at coincident transitions", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "fixture"));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog.getByRole("tab", { name: "Saved digital", selected: true })).toBeVisible();
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await dialog.getByLabel("Curve", { exact: true }).selectOption({ label: "Bus" });
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([1]);
  await page.emulateMedia({ media: "print" });
  const table = dialog.getByRole("table", { name: "Digital transitions" });
  await expect(table.locator("caption")).toHaveText("Bus");
  await expect(table.getByRole("columnheader")).toHaveText(["Time [s]", "MSB", "LSB"]);
  await expect(table.getByRole("cell")).toHaveText(["0", "1", "0", "0.25", "Z", "X", "0.25", "?", "1"]);
});

test("a refused print request shows inline and never opens the print dialog", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __rejectPrint: true }));
  await page.keyboard.press("Control+p");
  await expect(dialog.getByRole("alert")).toContainText("The result page cannot be printed.");
  expect(await prints()).toEqual([]);
  await expect(dialog).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await page.evaluate(() => Object.assign(window, { __rejectPrint: false }));
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([2]);
});

test("cancelling the native print dialog keeps the results window and its state", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  const select = dialog.getByLabel("Select V(out)", { exact: true });
  await select.check();
  await page.keyboard.press("Control+p");
  await expect.poll(prints).toEqual([1]);
  await expect(dialog).toBeVisible();
  await expect(select).toBeChecked();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await page.keyboard.press("Control+p");
  await expect.poll(prints).toEqual([1, 2]);
  expect(await printRequests(page)).toEqual([
    { id: "owned-result-1", name: "DC Transfer Characteristic" },
    { id: "owned-result-1", name: "DC Transfer Characteristic" },
  ]);
});

test("a repeated Ctrl+P during pending validation sends one request and prints once", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __delayPrint: true }));
  await page.keyboard.press("Control+p");
  await expect.poll(async () => (await printRequests(page)).length).toBe(1);
  await page.keyboard.press("Control+p");
  expect(await prints()).toEqual([]);
  await page.evaluate(() => Object.assign(window, { __delayPrint: false }));
  await page.evaluate(() => (window as unknown as { __finishPrint: () => void }).__finishPrint());
  await expect.poll(prints).toEqual([1]);
  expect(await printRequests(page)).toHaveLength(1);
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Control+p");
  await expect.poll(prints).toEqual([1, 2]);
});

test("Print is disabled without a result page", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await dialog.getByRole("button", { name: "Delete page", exact: true }).click();
  await expect(dialog.getByText("No result pages.", { exact: true })).toBeVisible();
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "File", exact: true }).click();
  await expect(dialog.getByRole("menuitem", { name: /^Print\.\.\./ })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+p");
  await expect(dialog).toBeVisible();
  expect(await printRequests(page)).toEqual([]);
  expect(await prints()).toEqual([]);
});

test("a validation that resolves after the page changes does not print the stale page", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  await page.evaluate(() => Object.assign(window, { __delayPrint: true }));
  await page.keyboard.press("Control+p");
  await expect.poll(() => printRequests(page)).toEqual([{ id: "owned-result-3", name: "Saved digital" }]);
  await tabs.getByRole("tab", { name: "Saved transfer" }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved transfer");
  await page.evaluate(() => Object.assign(window, { __delayPrint: false }));
  await page.evaluate(() => (window as unknown as { __finishPrint: () => void }).__finishPrint());
  await expect(dialog).toBeVisible();
  expect(await prints()).toEqual([]);
  await page.keyboard.press("Control+p");
  await expect.poll(async () => (await printRequests(page)).length).toBe(2);
  expect((await printRequests(page))[1]).toEqual({ id: "owned-result-2", name: "Saved transfer" });
  await expect.poll(prints).toEqual([2]);
});

test("printed grouped plots preserve each row, and table mode prints the current values without controls", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "rows" }) && true);
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows).toHaveCount(2);
  const lines = rows.locator("polyline.curve-line");
  const points = await lines.evaluateAll(items => items.map(line => line.getAttribute("points")));
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([1]);
  await page.emulateMedia({ media: "print" });
  await expect(rows.getByRole("heading")).toHaveText(["V(2)", "V(1)"]);
  expect(await lines.evaluateAll(items => items.map(line => line.getAttribute("points")))).toEqual(points);
  await expect(rows.nth(1).locator("[data-axis-title=x]")).toBeVisible();
  await expect(page.locator(".workbench > :not(.results-window):visible")).toHaveCount(0);
  await page.emulateMedia({ media: "screen" });
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  const table = dialog.getByRole("table", { name: "Archived analysis values" });
  const selected = await dialog.getByLabel("Curve", { exact: true }).locator("option:checked").innerText();
  const cells = await table.getByRole("cell").allTextContents();
  expect(cells.length).toBeGreaterThan(0);
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([1, 2]);
  await page.emulateMedia({ media: "print" });
  await expect(table.locator("caption")).toBeVisible();
  await expect(table.locator("caption")).toHaveText(selected);
  await expect(dialog.locator(".table-pages")).toBeVisible();
  await expect(dialog.locator("button:visible, select:visible")).toHaveCount(0);
  expect(await table.getByRole("cell").allTextContents()).toEqual(cells);
});

test("printing refuses empty graphs and reports a native dialog failure without losing the diagram", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await dialog.getByLabel("Show V(out)", { exact: true }).uncheck();
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  await printFromMenu(dialog);
  await expect(dialog.getByRole("alert")).toContainText("no chart or table data");
  expect(await printRequests(page)).toHaveLength(0);
  await dialog.getByLabel("Show V(out)", { exact: true }).check();
  await page.evaluate(() => { window.print = () => { throw new Error("Printer unavailable"); }; });
  await printFromMenu(dialog);
  await expect(dialog.getByRole("alert")).toContainText("Printer unavailable");
  await expect(dialog.locator('[data-result-curve="0"] polyline.curve-line')).toBeVisible();
  expect(await prints()).toHaveLength(0);
});

test("a trace visibility change cancels pending print even when the canvas stays open", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __delayPrint: true }));
  await printFromMenu(dialog);
  await expect.poll(async () => (await printRequests(page)).length).toBe(1);
  await dialog.getByLabel("Show V(out)", { exact: true }).uncheck();
  await expect(dialog.locator('[data-result-curve="1"] polyline.curve-line')).toBeVisible();
  await page.evaluate(() =>
  {
    const state = window as unknown as { __delayPrint: boolean; __finishPrint: () => void };
    state.__delayPrint = false;
    state.__finishPrint();
  });
  await expect(dialog.getByRole("alert")).toContainText("displayed data changed");
  expect(await prints()).toEqual([]);
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([2]);
  await page.emulateMedia({ media: "print" });
  await expect(dialog.locator(".result-print-legend span")).toHaveText(["I(out)"]);
  await expect(dialog.locator('[data-result-curve="0"]')).toHaveCount(0);
});

test("a change of table range cancels pending print and a retry prints the new range", async ({ page }) =>
{
  const prints = await observePrint(page);
  const dialog = await open(page, "long");
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await page.evaluate(() => Object.assign(window, { __delayPrint: true }));
  await printFromMenu(dialog);
  await expect.poll(async () => (await printRequests(page)).length).toBe(1);
  await dialog.getByRole("button", { name: "Next analysis rows" }).click();
  await page.evaluate(() =>
  {
    const state = window as unknown as { __delayPrint: boolean; __finishPrint: () => void };
    state.__delayPrint = false;
    state.__finishPrint();
  });
  await expect(dialog.getByRole("alert")).toContainText("displayed data changed");
  expect(await prints()).toEqual([]);
  await printFromMenu(dialog);
  await expect.poll(prints).toEqual([2]);
  await page.emulateMedia({ media: "print" });
  await expect(dialog.locator(".table-pages")).toContainText("Rows 101–101 of 101");
  await expect(dialog.getByRole("cell")).toHaveCount(3);
  await expect(dialog.getByRole("cell").first()).toHaveText("100.0000");
});

interface CopiedSelection
{
  meta: { id: string; name: string; sampleRevision?: string; text: string };
  image: { width: number; height: number; svg: string } | null;
}

// Decodes the recorded copy_result_selection frames inside the page and
// returns only the metadata and SVG text: a little-endian u32 metadata length,
// UTF-8 JSON metadata, then either nothing or the width, height, RGBA bitmap
// and SVG frame used by copy_result_image.
function copiedSelections(page: Page): Promise<CopiedSelection[]>
{
  return page.evaluate(() => (window as unknown as { __copyFrames: Uint8Array[] }).__copyFrames.map((frame) =>
  {
    const decoder = new TextDecoder("utf-8", { fatal: true });
    const length = new DataView(frame.buffer, frame.byteOffset, frame.byteLength).getUint32(0, true);
    if (4 + length > frame.length) { throw new Error("The metadata length exceeds the clipboard frame."); }
    const meta = JSON.parse(decoder.decode(frame.subarray(4, 4 + length))) as CopiedSelection["meta"];
    const rest = frame.subarray(4 + length);
    if (rest.length === 0) { return { meta, image: null }; }
    const header = new DataView(rest.buffer, rest.byteOffset, rest.byteLength);
    const width = header.getUint32(0, true); const height = header.getUint32(4, true);
    const bitmapEnd = 8 + width * height * 4;
    if (width === 0 || height === 0 || rest.length <= bitmapEnd) { throw new Error("The clipboard image has no bitmap or vector artwork."); }
    const svg = decoder.decode(rest.subarray(bitmapEnd));
    const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
    if (root.localName !== "svg" || Number(root.getAttribute("width")) * 2 !== width || Number(root.getAttribute("height")) * 2 !== height)
    {
      throw new Error("The clipboard SVG must be half the bitmap dimensions for Windows.");
    }
    return { meta, image: { width, height, svg } };
  }));
}

function copyCount(page: Page)
{
  return page.evaluate(() => (window as unknown as { __copyFrames: Uint8Array[] }).__copyFrames.length);
}

// Every number in the copied text, rounded so that 0.16 and 1.6e-1 compare equal.
function copiedNumbers(text: string)
{
  return (text.match(/[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi) ?? []).map((value) => Number(Number(value).toPrecision(9)));
}

async function editCommand(dialog: Locator, name: RegExp)
{
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "Edit", exact: true }).click();
  await dialog.getByRole("menuitem", { name }).click();
}

const COPY = /^Copy\b(?! all)/;
const COPY_ALL = /^Copy all\b/;

test("Copy sends selected hidden curves of the active plot and leaves the live diagram unchanged", async ({ page }) =>
{
  const dialog = await open(page);
  const canvas = dialog.getByRole("img");
  const copy = dialog.getByRole("toolbar").getByRole("button", { name: "Copy", exact: true });
  await expect(copy).toBeDisabled();
  await dialog.getByRole("menubar").getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(dialog.getByRole("menuitem", { name: COPY })).toBeDisabled();
  await expect(dialog.getByRole("menuitem", { name: COPY_ALL })).toBeEnabled();
  await page.keyboard.press("Escape");
  await canvas.focus(); await page.keyboard.press("Control+c");
  await expect(copy).toBeDisabled();
  expect(await copyCount(page)).toBe(0);

  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  await dialog.getByLabel("Select I(out)", { exact: true }).check();
  await expect(copy).toBeEnabled();
  await canvas.focus();
  const before = await canvas.evaluate((svg) => svg.outerHTML);
  await page.keyboard.press("Control+c");
  await expect.poll(() => copyCount(page)).toBe(1);
  expect(await canvas.evaluate((svg) => svg.outerHTML)).toBe(before);
  await copy.click();
  await expect.poll(() => copyCount(page)).toBe(2);
  await editCommand(dialog, COPY);
  await expect.poll(() => copyCount(page)).toBe(3);

  await expect(dialog.getByLabel("Select I(out)", { exact: true })).toBeChecked();
  await expect(dialog.getByLabel("Show I(out)", { exact: true })).not.toBeChecked();
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).not.toBeChecked();
  await expect(dialog.locator('[data-result-curve="1"]')).toHaveCount(0);
  await expect(dialog.locator('[data-result-curve="0"] .curve-line')).toHaveCSS("stroke-width", "1px");
  await expect(dialog.getByRole("alert")).toHaveCount(0);

  const copies = await copiedSelections(page);
  for (const { meta, image } of copies)
  {
    expect(meta).toMatchObject({ id: "owned-result-1", name: "DC Transfer Characteristic" });
    expect(meta.sampleRevision).toBeUndefined();
    expect(meta.text).toBe(copies[0].meta.text);
    expect(image?.svg).toContain("I(out)");
  }
  const { text } = copies[0].meta;
  expect(text).toContain("DC Transfer Characteristic");
  expect(text).toContain("I(out)");
  expect(text).not.toContain("V(out)");
  const values = copiedNumbers(text);
  expect(values).toEqual(expect.arrayContaining([0, 1, 2, 3, 4, 0.01, 0.02, 0.04, 0.08, 0.16]));
  expect(values).not.toContain(8);
  expect(values).not.toContain(16);
  const requests = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls
    .filter(({ command }) => command === "copy_result_selection").map(({ args }) => args));
  expect(requests).toEqual(copies.map(() => ({ byteLength: expect.any(Number) })));
});

test("a busy clipboard preserves a hidden curve and its selection for retry", async ({ page }) =>
{
  const dialog = await open(page);
  const canvas = dialog.getByRole("img");
  const visible = dialog.getByLabel("Show I(out)", { exact: true });
  const selected = dialog.getByLabel("Select I(out)", { exact: true });
  await visible.uncheck();
  await selected.check();
  await canvas.focus();
  const before = await canvas.evaluate(svg => svg.outerHTML);
  await page.evaluate(() => Reflect.set(window, "__clipboardBusy", true));
  await page.keyboard.press("Control+c");
  await expect(dialog.getByRole("alert")).toContainText("clipboard is busy");
  expect(await copyCount(page)).toBe(0);
  await expect(visible).not.toBeChecked();
  await expect(selected).toBeChecked();
  expect(await canvas.evaluate(svg => svg.outerHTML)).toBe(before);

  await dialog.getByRole("toolbar").getByRole("button", { name: "Copy", exact: true }).click();
  await expect.poll(() => copyCount(page)).toBe(1);
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  const [{ meta, image }] = await copiedSelections(page);
  expect(meta.text).toContain("I(out)");
  expect(meta.text).not.toContain("V(out)");
  expect(image?.svg).toContain("I(out)");
});

test("Grid chooses the reference axes independently of channel selection, visibility and axis edits", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "bindings"));
  const tools = dialog.getByRole("toolbar");
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const grid = tools.getByRole("button", { name: "Grid", exact: true });
  const canvas = dialog.locator("[data-result-canvas]");
  const points = () => canvas.locator(".curve-line").evaluateAll(items => items.map(item => item.getAttribute("points")));
  const original = await points();
  await dialog.getByLabel("Select V(out)", { exact: true }).check();
  await canvas.locator('[data-axis-id="6"] [data-axis-title]').dblclick();
  const axis = page.getByRole("dialog", { name: "Y axis properties" });
  await axis.getByLabel("Title", { exact: true }).fill("Output (V)");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Grid reference axes" });
  const voltage = picker.getByRole("radio", { name: /Output \(V\).*V\(out\)/ });
  const current = picker.getByRole("radio", { name: /Current \(A\).*I\(load\)/ });
  const ok = picker.getByRole("button", { name: "OK", exact: true });
  await grid.click();
  await expect(voltage).toBeChecked();
  await expect(picker.getByRole("radio")).toHaveCount(2);
  await current.check();
  await page.keyboard.press("Escape");
  await expect(canvas.locator('[data-grid-axis="6"]')).toHaveCount(1);
  await grid.click();
  await expect(voltage).toBeChecked();
  await current.check();
  await ok.click();
  await expect(picker).toBeHidden();
  await expect(canvas.locator('[data-grid-axis="6"]')).toHaveCount(0);
  await expect(canvas.locator('[data-grid-axis="7"]')).toHaveCount(1);
  await expect(dialog.getByLabel("Axis binding")).toHaveValue("0");
  await expect(canvas.locator('[data-axis-title="y"]')).toHaveText(["Output (V)", "Current (A)"]);
  await expect(dialog.getByLabel("Select V(out)", { exact: true })).toBeChecked();
  expect(await points()).toEqual(original);
  await tools.getByRole("button", { name: "Save", exact: true }).click();
  await grid.click();
  await expect(current).toBeChecked();
  await picker.getByLabel("Display grid on this page").uncheck();
  await ok.click();
  await expect(grid).toHaveAttribute("aria-pressed", "false");
  await expect(canvas.locator("[data-grid-axis]")).toHaveCount(0);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(call => call.command === "stage_result_archive_grid").map(call => call.args))
    .toEqual([{ pageId: "owned-result-2", plot: 1, slot: 0 }]);
});

test("Grid keeps repeated slots and lets a failed visibility change retry independently", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => { Object.assign(window, { __archiveChoice: "bindings", __grids: [[5, 6], [5, 7]], __rejectGrid: true }); });
  const tools = dialog.getByRole("toolbar");
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const grid = tools.getByRole("button", { name: "Grid", exact: true });
  await grid.click();
  const picker = page.getByRole("dialog", { name: "Grid reference axes" });
  const slot = picker.getByLabel("Grid slot", { exact: true });
  const ok = picker.getByRole("button", { name: "OK", exact: true });
  await expect(slot.locator("option")).toHaveText(["1 · Time (s) / Voltage (V)", "2 · Time (s) / Current (A)"]);
  await slot.selectOption({ value: "1" });
  await expect(picker.getByRole("radio", { name: /I\(load\)/ })).toBeChecked();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/grid-axis.png" });
  }
  await picker.getByRole("radio", { name: /V\(out\)/ }).check();
  await picker.getByLabel("Display grid on this page").uncheck();
  await ok.click();
  await expect(picker.getByRole("alert")).toContainText("Cannot change the reference.");
  await expect(dialog.locator("[data-grid-axis]")).toHaveCount(3);
  await page.evaluate(() => { Object.assign(window, { __rejectGrid: false, __rejectView: true }); });
  await ok.click();
  await expect(picker.getByRole("alert")).toContainText("grid visibility stayed the same");
  await expect(slot.locator("option")).toHaveText(["1 · Time (s) / Voltage (V)", "2 · Time (s) / Voltage (V)"]);
  await expect(dialog.locator('[data-grid-axis="7"]')).toHaveCount(0);
  await expect(dialog.locator('[data-grid-axis="6"]')).toHaveCount(1);
  await page.evaluate(() => Reflect.set(window, "__rejectView", false));
  await ok.click();
  await expect(picker).toBeHidden();
  await expect(grid).toHaveAttribute("aria-pressed", "false");
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(call => call.command === "stage_result_archive_grid").map(call => call.args)).toEqual([
    { pageId: "owned-result-2", plot: 0, slot: 1 }, { pageId: "owned-result-2", plot: 0, slot: 1 },
  ]);
});

test("Grid creates an absent reference and toggles a stacked page without rebinding", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => { Object.assign(window, { __archiveChoice: "bindings", __grids: [] }); });
  const tools = dialog.getByRole("toolbar");
  const grid = tools.getByRole("button", { name: "Grid", exact: true });
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await grid.click();
  const picker = page.getByRole("dialog", { name: "Grid reference axes" });
  await expect(picker.getByRole("radio", { name: /All displayed axes/ })).toBeChecked();
  await picker.getByRole("radio", { name: /I\(load\)/ }).check();
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.locator('[data-grid-axis="6"]')).toHaveCount(0);
  await expect(dialog.locator('[data-grid-axis="7"]')).toHaveCount(1);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "rows"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog.locator("[data-curve-row]")).toHaveCount(2);
  await grid.click();
  await expect(picker).toBeHidden();
  await expect(grid).toHaveAttribute("aria-pressed", "false");
  await expect(dialog.locator(".result-grid")).toHaveCount(0);
});

test("saved coordinate systems share axes across bindings, print and Copy all", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "bindings"));
  const tools = dialog.getByRole("toolbar");
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const diagrams = dialog.getByLabel("Result diagram");
  await expect(diagrams.locator("option")).toHaveText(["Voltage / Current", "Input"]);
  const binding = dialog.getByLabel("Axis binding");
  await expect(binding.locator("option")).toHaveCount(2);
  await expect(dialog.locator("[data-grid-axis]")).toHaveCount(2);
  await expect(dialog.locator('[data-grid-axis="7"]')).toHaveCount(0);
  const canvas = dialog.locator("[data-result-canvas]");
  await expect(canvas).toHaveCount(1);
  await expect(canvas.locator('[data-axis-title="x"]')).toHaveText("Time (ms)");
  await expect(canvas.locator('[data-axis-title="y"]')).toHaveText(["Voltage (V)", "Current (A)"]);
  const voltage = canvas.locator('[data-result-binding="0"] .curve-line');
  const current = canvas.locator('[data-result-binding="1"] .curve-line');
  await expect(voltage).toHaveAttribute("points", /^78,340 .*818,107\.5$/);
  await expect(current).toHaveAttribute("points", /^78,30 .*818,262\.5$/);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/shared-axis-diagram.png" });
  }
  await page.emulateMedia({ media: "print" });
  await expect(voltage).toBeVisible();
  await expect(current).toBeVisible();
  await page.emulateMedia({ media: "screen" });
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ image }] = await copiedSelections(page);
  expect(image?.svg.match(/<polyline\b/g)).toHaveLength(3);
  expect(image?.svg.match(/Time \(ms\)/g)).toHaveLength(1);
  await canvas.locator('[data-axis-id="7"] [data-axis-title]').dblclick();
  const axis = page.getByRole("dialog", { name: "Y axis properties", exact: true });
  await expect(axis.getByLabel("Title", { exact: true })).toHaveValue("Current (A)");
  await axis.getByLabel("Title", { exact: true }).fill("Load (A)");
  await axis.getByRole("button", { name: "OK", exact: true }).click();
  await expect(binding).toHaveValue("1");
  await expect(binding.locator("option:checked")).toContainText("Load (A)");
  await expect(canvas.locator('[data-axis-title="y"]')).toHaveText(["Voltage (V)", "Load (A)"]);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.find(c => c.command === "stage_result_archive_axis")?.args).toMatchObject({ plot: 1, axis: "y" });
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 263, 107.5); const end = await screenPoint(canvas, 633, 262.5);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  const points = (line: Locator) => line.evaluate(polyline => (polyline as SVGPolylineElement).points[0].x);
  await expect.poll(() => points(voltage)).toBeLessThan(0);
  expect(await points(current)).toBeCloseTo(await points(voltage), 3);
  await binding.selectOption("0");
  expect(await points(current)).toBeCloseTo(await points(voltage), 3);
  await tools.getByRole("button", { name: "100%", exact: true }).click();
  await expect.poll(() => points(current)).toBeCloseTo(78, 3);
  await diagrams.selectOption("2");
  await expect(binding).toHaveCount(0);
  await expect(canvas.locator(".curve-line")).toHaveAttribute("points", "263,185 633,30");
});

test("Copy all sends every diagram of the page, including hidden curves", async ({ page }) =>
{
  const dialog = await open(page, "diagrams");
  await dialog.getByLabel("Show B", { exact: true }).uncheck();
  await dialog.getByLabel("Result diagram").selectOption("1");
  await dialog.getByLabel("Show B", { exact: true }).uncheck();
  await expect(dialog.getByRole("toolbar").getByRole("button", { name: "Copy", exact: true })).toBeDisabled();
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ meta, image }] = await copiedSelections(page);
  expect(meta).toMatchObject({ id: "owned-result-1", name: "DC Transfer Characteristic" });
  const rows = ["Hz\tA\tHz\tB", "10\t0\t10\t1", "100\t1\t100\t2"];
  expect(meta.text.split("\r\n")).toEqual([meta.name, "Gain", ...rows, "Phase", ...rows]);
  expect(image?.svg).toContain("Gain");
  expect(image?.svg).toContain("Phase");
  expect(image?.svg.match(/<polyline\b/g)).toHaveLength(4);
  await expect(dialog.getByLabel("Show B", { exact: true })).not.toBeChecked();
  await expect(dialog.getByLabel("Result diagram")).toHaveValue("1");
});

test("Copy all retries the reactivated page with gaps and keeps zoom, cursor and selection", async ({ page }) =>
{
  const dialog = await open(page, "ac");
  const tools = dialog.getByRole("toolbar");
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "fixture"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  await tabs.getByRole("tab", { name: "AC Transfer Characteristic" }).click();
  await dialog.getByRole("button", { name: "Page name...", exact: true }).click();
  const rename = page.getByRole("dialog", { name: "Page name", exact: true });
  await rename.getByLabel("Page name", { exact: true }).fill("AC · Δ");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  const canvas = dialog.getByRole("img");
  const selected = dialog.getByLabel("Select V(out)", { exact: true });
  await selected.check();
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  await dialog.getByRole("button", { name: "Cursor A", exact: true }).click();
  const sample = await screenPoint(canvas, 78, 340);
  await page.mouse.click(sample.x, sample.y);
  await expect(canvas.locator('[data-result-cursor="A"]')).toHaveCount(1);
  const chart = () => canvas.evaluate(svg => svg.outerHTML);
  const ticks = canvas.locator('[data-axis-tick="x"]');
  const originalTicks = await ticks.allTextContents();
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 78, 180);
  const end = await screenPoint(canvas, 448, 340);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  await expect(tools.getByRole("button", { name: "Select", exact: true })).toHaveAttribute("aria-pressed", "true");
  expect(await ticks.allTextContents()).not.toEqual(originalTicks);
  await expect(canvas.locator('[data-result-cursor="A"]')).toHaveCount(1);
  const zoomed = await chart();
  await page.evaluate(() => Reflect.set(window, "__clipboardBusy", true));
  await editCommand(dialog, COPY_ALL);
  await expect(dialog.getByRole("alert")).toContainText("clipboard is busy");
  expect(await copyCount(page)).toBe(0);
  expect(await chart()).toBe(zoomed);
  await expect(selected).toBeChecked();
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  const [{ meta, image }] = await copiedSelections(page);
  expect(meta).toEqual({ id: "owned-result-1", name: "AC · Δ", text: [
    "AC · Δ", "Nyquist", "Real [V]\tV(out)", "-2\t0", "\t", "-1\t1",
    "Phase", "Frequency [Hz]\tV(out)", "10\t-170", "\t", "1000\t170",
  ].join("\r\n") });
  expect(image?.svg).toContain("Nyquist");
  expect(image?.svg).toContain("Phase");
  expect(image?.svg).not.toContain("Clock");
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("AC · Δ");
  await expect(selected).toBeChecked();
  expect(await chart()).toBe(zoomed);
});

test("Copy all on a phasor table preserves every vector, including a missing phase", async ({ page }) =>
{
  const dialog = await open(page, "phasor");
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ meta, image }] = await copiedSelections(page);
  expect(image).toBeNull();
  expect(meta.text.split("\r\n")).toEqual([
    "Vector\tReal part\tImaginary part\tAmplitude\tPhase [°]\tUnit",
    "Vgen\t1\t0\t1\t0\tV", "Iout\t0\t-0.125\t0.125\t-90\tA", "Null\t0\t0\t0\t\tV",
  ]);
});

test("archived digital copies keep bus member labels and event values", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const waveforms = dialog.getByRole("img", { name: "Digital waveforms" });
  await expect(waveforms).toBeVisible();
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  await dialog.getByLabel(/^Select Bus\b/).check();
  await waveforms.focus(); await page.keyboard.press("Control+c");
  await expect.poll(() => copyCount(page)).toBe(2);
  const [all, selected] = await copiedSelections(page);
  expect(all.meta).toMatchObject({ id: "owned-result-3", name: "Saved digital" });
  expect(all.meta.text.split("\r\n")).toEqual([
    "Saved digital", "Waveforms", "Time [s]\tClock\tTime [s]\tConstant\tTime [s]\tProbe\tTime [s]\tBus (MSB, LSB)",
    "0\t0\t0.3\t1\t0\tX\t0\t10", "0.2\t1\t\t\t0.25\tZ\t0.25\tZX",
    "0.4\t0\t\t\t0.25\t?\t0.25\t?1", "0.6\t1\t\t\t0.5\t1\t\t",
  ]);
  expect(all.image?.svg).toContain("Clock");
  for (const value of ["Bus", "MSB", "LSB", "ZX", "?1"]) { expect(selected.meta.text).toContain(value); }
  expect(selected.meta.text).not.toContain("Probe");
  expect(selected.image).not.toBeNull();
});

test("Table copies are data only with every row, and a busy clipboard can be retried", async ({ page }) =>
{
  const dialog = await open(page, "long");
  await dialog.getByRole("tab", { name: "Table", exact: true }).click();
  const table = dialog.getByRole("table");
  await expect(table.locator('td[title="300"]')).toHaveCount(0);
  await page.evaluate(() => Object.assign(window, { __clipboardBusy: true }));
  await editCommand(dialog, COPY_ALL);
  await expect(dialog.getByRole("alert")).toBeVisible();
  expect(await copyCount(page)).toBe(0);
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ meta, image }] = await copiedSelections(page);
  expect(image).toBeNull();
  expect(meta).toMatchObject({ id: "owned-result-1", name: "DC Transfer Characteristic" });
  expect(meta.text.split("\r\n")).toEqual([meta.name, "DC Transfer Characteristic", "V1\tV(out)\tV1\tI(out)",
    ...Array.from({ length: 101 }, (_, i) => [i, 2 * i, i, 3 * i].join("\t"))]);
  await expect(table.locator('td[title="300"]')).toHaveCount(0);
});

test("Paste appends a copied analog trace only while the clipboard still holds it and can be removed", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Select I(out)", { exact: true }).check();
  await dialog.getByRole("img").focus(); await page.keyboard.press("Control+c");
  await expect.poll(() => copyCount(page)).toBe(1);

  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  await dialog.getByRole("tablist", { name: "Result pages" }).getByRole("tab", { name: "Saved transfer" }).click();
  const canvas = dialog.getByRole("img");
  const curves = canvas.locator("[data-result-curve]");
  await expect(curves).toHaveCount(1);
  const original = curves.first().locator(".curve-line");
  const points = await original.getAttribute("points");

  await page.evaluate(() => Object.assign(window, { __clipboardMatches: false }));
  await canvas.focus(); await page.keyboard.press("Control+v");
  await expect(dialog.getByRole("alert")).toBeVisible();
  await expect(curves).toHaveCount(1);

  await page.evaluate(() => Object.assign(window, { __clipboardMatches: true }));
  await editCommand(dialog, /^Paste\b/);
  await expect(curves).toHaveCount(2);
  await expect(curves.last().locator("title")).toHaveText("I(out)");
  await expect(original).toHaveAttribute("points", points!);
  await expect(original).toHaveCSS("stroke", "rgb(178, 23, 55)");
  const checks = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls
    .filter(({ command }) => command === "result_clipboard_matches").map(({ args }) => args));
  expect(checks).toEqual([{ token: "clipboard-token-1" }, { token: "clipboard-token-1" }]);

  await dialog.getByLabel("Select I(out)", { exact: true }).check();
  await dialog.getByRole("button", { name: "Properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Curve properties", exact: true });
  await expect(properties.getByLabel("Title", { exact: true })).not.toHaveAttribute("readonly", "");
  await properties.getByLabel("Title", { exact: true }).fill("Pasted current");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(curves.last().locator("title")).toHaveText("Pasted current");
  await expect(original).toHaveAttribute("points", points!);

  await editCommand(dialog, /^Remove pasted curves\b/);
  await expect(curves).toHaveCount(1);
  await expect(original).toHaveAttribute("points", points!);
  await expect(dialog.getByLabel("Select Pasted current", { exact: true })).toHaveCount(0);
});

test("pasting into a split plot targets only its active row and leaves the saved bindings untouched", async ({page}) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Select I(out)", {exact:true}).check();
  await page.keyboard.press("Control+c");
  await expect.poll(() => copyCount(page)).toBe(1);

  await page.evaluate(() => Object.assign(window, { __archiveChoice: "rows" }) && true);
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const rows = dialog.locator("[data-curve-row]");
  await expect(rows).toHaveCount(2);
  await dialog.getByLabel("Result row", { exact: true }).selectOption({ label: "2" });
  await expect(dialog.getByLabel("Result row", { exact: true })).toHaveValue("1");
  await editCommand(dialog, /^Paste\b/);
  await expect(rows.nth(1).locator("[data-result-curve]")).toHaveCount(2);
  await expect(rows.first().locator("[data-result-curve]")).toHaveCount(1);
  await expect(dialog.getByRole("toolbar").getByRole("button", {name:"Save",exact:true})).toBeDisabled();
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(2);
  const copied = (await copiedSelections(page))[1];
  expect(copied.image?.svg).toContain("I(out)");
  expect(copied.image?.svg).toContain("V(1)");
  expect(copied.image?.svg).toContain("V(2)");
  await editCommand(dialog, /^Remove pasted curves/);
  await expect(rows.nth(1).locator("[data-result-curve]")).toHaveCount(1);
  await expect(dialog.getByLabel("Select I(out)", { exact:true })).toHaveCount(0);
  await expect(dialog.getByRole("toolbar").getByRole("button", {name:"Save",exact:true})).toBeEnabled();
});

test("changing pages during paste validation cannot append to the wrong result", async ({page}) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Select I(out)", { exact: true }).check();
  await editCommand(dialog, COPY);
  await expect.poll(() => copyCount(page)).toBe(1);
  await page.evaluate(() => Object.assign(window, { __holdClipboard: true }));
  await editCommand(dialog, /^Paste\b/);
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window, "__releaseClipboard"))).toBe("function");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText("Saved digital");
  await page.evaluate(() => (window as unknown as {__releaseClipboard: () => void}).__releaseClipboard());
  await tabs.getByRole("tab").first().click();
  await expect(dialog.locator("[data-result-curve]")).toHaveCount(2);
  await expect(dialog.getByLabel("Select I(out)", {exact:true})).toBeChecked();
});

test("saved TDR labels follow page and log-axis coordinates across zoom, print and Copy all", async ({ page }) =>
{
  const dialog = await open(page);
  const tools = dialog.getByRole("toolbar", { name: "Results tools" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "labels" }));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = dialog.getByRole("img", { name: "Response interactive plot" });
  const labels = canvas.locator('[aria-label="Text annotation"]');
  await expect(labels).toHaveCount(2);
  const free = labels.first(); const linked = labels.last();
  const position = () => linked.evaluate((group: SVGGElement) =>
  {
    const { e, f } = group.transform.baseVal.getItem(0).matrix;
    return [e, f];
  });
  const save = tools.getByRole("button", { name: "Save", exact: true });
  await expect(save).toBeEnabled();
  await expect(free).toHaveAttribute("transform", "translate(110 100)");
  await expect(free.locator("text").first()).toHaveText("Bias <A> & B");
  await expect(free.locator("text").last()).toHaveText("Measurement");
  await expect(free.locator("[data-result-text-frame]")).toHaveAttribute("fill", "#ffffff");
  await expect(linked.locator("[data-result-text-frame]")).toHaveAttribute("stroke-dasharray", "1 2");
  expect(await position()).toEqual([expect.closeTo(448, 5), expect.closeTo(154, 5)]);
  const endY = () => linked.locator("[data-result-text-leader]").evaluate(line => Number(line.getAttribute("y2")));
  expect(await endY()).toBeCloseTo(31);
  await page.emulateMedia({ media: "print" });
  await expect(linked.locator("text")).toBeVisible();
  await page.emulateMedia({ media: "screen" });
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ image }] = await copiedSelections(page);
  expect(image?.svg).toContain("Bias &lt;A&gt; &amp; B");
  expect(image?.svg).toContain("Reference");
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 263, 107.5); const end = await screenPoint(canvas, 633, 262.5);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  await expect(free).toHaveAttribute("transform", "translate(110 100)");
  expect(await endY()).toBeCloseTo(62, 0);
  await tools.getByRole("button", { name: "100%", exact: true }).click();
  expect(await position()).toEqual([expect.closeTo(448, 5), expect.closeTo(154, 5)]);
  await linked.press("ArrowRight");
  await expect.poll(async () => (await position())[0]).toBeGreaterThan(448);
  await expect(save).toBeEnabled();
  const movedX = (await position())[0];
  const nativeX = 10 ** ((movedX - 78) * 2 / 740);
  await page.evaluate(() => Object.assign(window, { __rejectText: true }));
  await linked.press("Delete");
  await expect(dialog.getByRole("alert")).toContainText("Cannot change this label");
  await expect(labels).toHaveCount(2);
  await page.evaluate(() => Object.assign(window, { __rejectText: false }));
  await linked.press("Delete");
  await expect(labels).toHaveCount(1);
  await free.press("Delete");
  await expect(labels).toHaveCount(0);
  await expect(save).toBeEnabled();
  await save.click();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => ["stage_result_archive_text", "save_result_archive"].includes(call.command)));
  expect(calls.map(call => call.args)).toMatchObject([
    { plot: 0, action: { type: "move", id: 9, position: [expect.closeTo(nativeX, 4), expect.closeTo(6, 5)] } },
    { plot: 0, action: { type: "delete", id: 9 } },
    { plot: 0, action: { type: "delete", id: 9 } },
    { plot: 0, action: { type: "delete", id: 8 } },
    { saveAs: false },
  ]);
});

async function placeText(page: Page, dialog: Locator, canvas: Locator, body: string, x: number, y: number)
{
  await dialog.getByRole("toolbar", { name: "Results tools" }).getByRole("button", { name: "Text", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  await editor.getByRole("textbox", { name: "Text", exact: true }).fill(body);
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  const pos = await screenPoint(canvas, x, y);
  await page.mouse.click(pos.x, pos.y);
}

test("Pointer previews, retries and cancels before committing a log-axis endpoint on mouse down", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "labels"));
  const tools = dialog.getByRole("toolbar", { name: "Results tools" });
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = dialog.getByRole("img", { name: "Response interactive plot" });
  const pointer = tools.getByRole("button", { name: "Pointer", exact: true });
  const free = canvas.locator('[aria-label="Text annotation"]').first();
  const target = await screenPoint(canvas, 263, 262.5);
  const miss = await screenPoint(canvas, 240, 65);
  const actions = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => call.command === "stage_result_archive_text").map(call => call.args));
  await pointer.click();
  await page.mouse.click(target.x, target.y);
  await expect(canvas.locator("[data-pointer-target]")).toHaveCount(0);
  await free.locator("text").first().click();
  await page.mouse.click(miss.x, miss.y);
  await expect(canvas.locator("[data-pointer-preview]")).toBeVisible();
  await page.mouse.move(target.x, target.y);
  await expect(canvas.locator("[data-pointer-target]")).toHaveCSS("cursor", "crosshair");
  await page.keyboard.press("Escape");
  await expect(canvas.locator("[data-pointer-target]")).toHaveCount(0);
  expect(await actions()).toEqual([]);
  await pointer.click();
  await free.locator("text").first().click();
  await page.mouse.move(target.x, target.y);
  await page.mouse.down();
  const leader = free.locator("[data-result-text-leader]");
  await expect(leader).toBeVisible();
  await page.mouse.up();
  await expect(pointer).toHaveAttribute("aria-pressed", "false");
  await expect(free.locator("[data-result-text-arrow]")).toBeVisible();
  expect(await actions()).toMatchObject([{ plot: 0, action: { type: "point", id: 8, row: 0, anchor: 0,
    position: [expect.closeTo(10 ** (32 / 370), 5), expect.closeTo(240 / 31, 5)],
    pointTo: [expect.closeTo(Math.sqrt(10), 1), expect.closeTo(2.5, 1)] } }]);
  const endpoint = () => leader.evaluate(line => {
    const { e, f } = (line.closest('[aria-label="Text annotation"]') as SVGGElement).transform.baseVal.getItem(0).matrix;
    return [e + Number(line.getAttribute("x2")), f + Number(line.getAttribute("y2"))];
  });
  const original = await endpoint();
  await free.press("ArrowRight");
  await expect.poll(actions).toHaveLength(2);
  expect(await endpoint()).toEqual([expect.closeTo(original[0], 3), expect.closeTo(original[1], 3)]);
  await pointer.click();
  await free.locator("text").first().click();
  await page.keyboard.press("Escape");
  expect(await actions()).toHaveLength(2);
  await expect(leader).toBeVisible();
});

test("selected curves own secondary diagram text and Pointer skips gaps in computed samples", async ({ page }) =>
{
  const dialog = await open(page, "ac");
  await dialog.getByLabel("Result diagram").selectOption("1");
  const canvas = dialog.getByRole("img", { name: "Phase interactive plot" });
  await dialog.getByLabel("Select V(out)", { exact: true }).check();
  await placeText(page, dialog, canvas, "Phase peak", 263, 107.5);
  const label = canvas.locator('[aria-label="Text annotation"]');
  await expect(label).toBeVisible();
  await expect(label.locator("[data-result-text-leader]")).toHaveCount(0);
  const tools = dialog.getByRole("toolbar", { name: "Results tools" });
  const save = tools.getByRole("button", { name: "Save", exact: true });
  await expect(save).toBeEnabled();
  await tools.getByRole("button", { name: "Pointer", exact: true }).click();
  await label.click();
  const middle = await screenPoint(canvas, 448, 185);
  await page.mouse.click(middle.x, middle.y);
  await expect(canvas.locator("[data-pointer-target]")).toBeVisible();
  const end = await screenPoint(canvas, 816, 32);
  await page.mouse.click(end.x, end.y);
  await expect(label.locator("[data-result-text-leader]")).toBeVisible();
  await save.click();
  const args = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.find(call => call.command === "save_result_archive")?.args);
  expect(args).toMatchObject({ plots: [expect.anything(), { text: [{ anchor: 0, row: 0, draft: { body: "Phase peak", border: true },
    pointTo: [1000, 170], position: [expect.closeTo(Math.sqrt(1000), 0), expect.closeTo(85, 0)] }] }] });
});

test("a lower row preserves the selected curve identity on placement and collection", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "rows"));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const canvas = dialog.locator('[data-curve-row="1"] svg.result-canvas');
  await dialog.getByLabel("Select V(1)", { exact: true }).check();
  await placeText(page, dialog, canvas, "Slope", 263, 185);
  await expect(canvas.locator('[aria-label="Text annotation"]')).toHaveCount(2);
  const call = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.find(call => call.command === "stage_result_archive_text")?.args);
  expect(call).toMatchObject({ plot: 0, action: { type: "insert", label: { row: 1, anchor: 0,
    position: [expect.closeTo(1.5, 2), expect.closeTo(3, 1)] } } });
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.locator('svg.result-canvas [aria-label="Text annotation"] text')).toHaveText(["Lower trace", "Slope"]);
});


test("archive view settings restore, stage separately from pens and reject stale edits", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture", __hiddenClock: true }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const clock = dialog.getByLabel("Show Clock", { exact: true });
  await expect(clock).toBeVisible();
  await expect(clock).not.toBeChecked();
  const view = dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true });
  await view.click();
  await expect(dialog.getByRole("menuitemcheckbox", { name: "Round X axis scale" })).toHaveAttribute("aria-checked", "true");
  await expect(dialog.getByRole("menuitemcheckbox", { name: "Round Y axis scale" })).toBeDisabled();
  const grid = dialog.getByRole("menuitemcheckbox", { name: "Display grid" });
  await expect(grid).toHaveAttribute("aria-checked", "false");
  await grid.click();
  await clock.check();
  const edits = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => call.command.startsWith("stage_result_archive_")));
  await expect.poll(edits).toMatchObject([
    { command: "stage_result_archive_view", args: { view: { showGrid: true, showAxes: true, adjust: [true, false] } } },
    { command: "stage_result_archive_visibility", args: { plot: 0, curve: 0, visible: true } },
  ]);
  await page.evaluate(() => Object.assign(window, { __rejectView: true }));
  await clock.click();
  await expect(dialog.getByText(/Cannot change this diagram/)).toBeVisible();
  await expect(clock).toBeChecked();
  await dialog.getByRole("tab", { name: "Saved transfer" }).click();
  await view.click();
  await expect(dialog.getByRole("menuitemcheckbox", { name: "Round X axis scale" })).toHaveAttribute("aria-checked", "false");
});

test("computed archive saves each rounding switch and curve checkbox independently", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Show I(out)", { exact: true }).uncheck();
  for (const name of ["Round Y axis scale", "Display axes"])
  {
    await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
    await dialog.getByRole("menuitemcheckbox", { name, exact: true }).click();
  }
  await page.keyboard.press("Control+s");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.find(call => call.command === "save_result_archive")?.args)).toMatchObject({
    plots: [{ view: { showAxes: false, showGrid: true, adjust: [false, true] }, curves: [{ visible: true }, { visible: false }] }],
  });
});


test("hidden computed rows retain the limits of their own data when saved", async ({ page }) =>
{
  const dialog = await open(page, "indexed");
  for (const step of [1, 2]) { await dialog.getByLabel("Show Low::1 [I1=" + step + "]", { exact: true }).uncheck(); }
  await page.keyboard.press("Control+s");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.find(call => call.command === "save_result_archive")?.args)).toMatchObject({
    plots: [{ rows: [
      { indexes: [1, 3], y: { lower: 1, upper: 6 }, unzoomedY: [1, 6] },
      { indexes: [0, 2], y: { lower: 100, upper: 600 }, unzoomedY: [100, 600] },
    ] }],
  });
});


test("TDR drawings retain their pens across print and SVG copy and follow logarithmic zoom", async ({ page }) =>
{
  const dialog = await open(page);
  const tools = dialog.getByRole("toolbar", { name: "Results tools" });
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "labels" }));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = dialog.getByRole("img", { name: "Response interactive plot" });
  const line = canvas.locator("[data-result-figure='37'] polyline");
  const ellipse = canvas.locator("[data-result-figure='38'] ellipse");
  await expect(line).toHaveAttribute("points", "110,50 220,200 660,300");
  await expect(line).toHaveCSS("stroke", "rgb(18, 52, 86)");
  await expect(line).toHaveAttribute("stroke-dasharray", "8 4");
  await expect(line).toHaveAttribute("stroke-width", "3");
  await expect(ellipse).toHaveAttribute("cx", "448");
  await expect(ellipse).toHaveAttribute("rx", "370");
  await expect(ellipse).toHaveAttribute("ry", "62");
  await page.emulateMedia({ media: "print" });
  await expect(ellipse).toBeVisible();
  await expect(line).toBeVisible();
  await page.emulateMedia({ media: "screen" });
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ image }] = await copiedSelections(page);
  expect(image?.svg).toContain("110,50 220,200 660,300");
  expect(image?.svg).toContain('rx="370"');
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 263, 107.5); const end = await screenPoint(canvas, 633, 262.5);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  await expect.poll(async () => Number(await ellipse.getAttribute("rx"))).toBeCloseTo(740, -1);
  await expect(line).toHaveAttribute("points", "110,50 220,200 660,300");
  await dialog.getByLabel("Show V(load)", { exact: true }).uncheck();
  await expect(ellipse).toHaveCount(0);
  await expect(line).toBeVisible();
});

test("saved figures follow the correct stacked trace while free figures appear once", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "rows" }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const upper = dialog.locator('[data-curve-row="0"]');
  const lower = dialog.locator('[data-curve-row="1"]');
  await expect(upper.locator("[data-result-figure='42']")).toHaveCount(1);
  await expect(lower.locator("[data-result-figure='41'] polyline")).toHaveAttribute("points", "78,340 818,30");
  await expect(dialog.locator("[data-result-figure]")).toHaveCount(2);
  await editCommand(dialog, COPY_ALL);
  await expect.poll(() => copyCount(page)).toBe(1);
  const [{ image }] = await copiedSelections(page);
  expect(image?.svg?.match(/<ellipse\b/g)).toHaveLength(1);
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.locator("[data-result-figure]")).toHaveCount(2);
  await expect(lower).toHaveCount(0);
  await dialog.getByLabel("Show V(1)", { exact: true }).uncheck();
  await expect(dialog.locator("[data-result-figure='41']")).toHaveCount(0);
  await expect(dialog.locator("[data-result-figure='42']")).toHaveCount(1);
});

function drawingTools(page: Page, dialog: Locator, row = 0)
{
  const canvas = dialog.locator("[data-result-canvas]").nth(row);
  return {
    canvas,
    async arm(kind: "Line" | "Circle")
    {
      await dialog.getByRole("toolbar", { name: "Results tools" }).getByRole("button", { name: kind, exact: true }).click();
      await expect(canvas.locator("[data-curve-drawing-tool=" + kind.toLowerCase() + "]")).toBeVisible();
    },
    async click(x: number, y: number, button: "left" | "right" = "left")
    {
      const at = await screenPoint(canvas, x, y);
      await page.mouse.click(at.x, at.y, { button });
    },
    async drag(x: number, y: number, endX: number, endY: number)
    {
      const a = await screenPoint(canvas, x, y); const b = await screenPoint(canvas, endX, endY);
      await page.mouse.move(a.x, a.y); await page.mouse.down(); await page.mouse.move(b.x, b.y, { steps: 3 }); await page.mouse.up();
    },
    async save()
    {
      await dialog.press("Control+s");
      const calls = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: { plots: { drawings?: unknown[] }[] } }[] })
        .__calls.filter(call => call.command === "save_result_archive"));
      await expect.poll(async () => (await calls()).length).toBe(1);
      return (await calls())[0].args.plots;
    },
  };
}

test("curve drawing cancels an unfinished line and saves edited free vertices and pen", async ({ page }) =>
{
  const dialog = await open(page);
  const { canvas, click, arm, drag, save } = drawingTools(page, dialog);
  await arm("Line");
  await click(150, 100); await click(260, 100);
  await expect(canvas.locator(".phasor-drawing-preview")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(canvas.locator(".phasor-drawing-preview, [data-result-figure]")).toHaveCount(0);
  await arm("Line");
  await click(150, 100); await click(260, 100); await click(350, 220); await click(350, 220, "right");
  const line = canvas.locator("[data-result-figure] polyline");
  await expect(line).toHaveAttribute("stroke-width", "2");
  const hit = canvas.locator("[data-edit-figure='0']");
  await hit.press("Enter");
  const properties = page.getByRole("dialog", { name: "Line properties" });
  await properties.getByLabel("Line width", { exact: true }).selectOption("4");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(line).toHaveAttribute("stroke-width", "4");
  await click(190, 100);
  await expect(hit).toBeFocused();
  await expect(hit.locator("[data-vertex='1']")).toBeVisible();
  await drag(260, 100, 280, 150);
  await drag(190, 115, 210, 135);
  await hit.press("ArrowRight");
  const [plot] = await save();
  const near = (x: number, y: number) => [expect.closeTo(x, -1), expect.closeTo(y, -1)];
  expect(plot.drawings).toEqual([expect.objectContaining({ kind: "line", pen: expect.objectContaining({ lineWidth: 4 }),
    pixels: [near(171, 120), near(301, 170), near(371, 240)] })]);
  await hit.press("Delete");
  await expect(line).toHaveCount(0);
});

test("curve drawing on a second logarithmic diagram follows its selected channel and persists on that plot", async ({ page }) =>
{
  const dialog = await open(page, "diagrams");
  const { canvas, arm, click, drag, save } = drawingTools(page, dialog);
  const diagram = dialog.getByLabel("Result diagram");
  await arm("Line"); await click(250, 100);
  await diagram.selectOption("1");
  await expect(canvas.locator("[data-curve-drawing-tool]")).toHaveCount(0);
  await arm("Circle"); await drag(150, 80, 450, 180);
  await expect(dialog.getByRole("alert")).toContainText("Select a visible curve");
  await dialog.getByLabel("Select B", { exact: true }).check();
  await drag(263, 108, 633, 263);
  const ellipse = canvas.locator("[data-result-figure] ellipse");
  await expect(ellipse).toBeVisible();
  await dialog.getByLabel("Show B", { exact: true }).uncheck();
  await expect(ellipse).toHaveCount(0);
  await dialog.getByLabel("Show B", { exact: true }).check();
  await expect(ellipse).toBeVisible();
  await diagram.selectOption("0"); await expect(ellipse).toHaveCount(0);
  await diagram.selectOption("1"); await expect(ellipse).toBeVisible();
  const [first, second] = await save();
  expect(first.drawings ?? []).toHaveLength(0);
  expect(second.drawings).toEqual([expect.objectContaining({ kind: "circle", anchor: 1,
    points: [[expect.closeTo(10 ** 1.25, 0), expect.closeTo(1.5, 1)], [expect.closeTo(10 ** 1.75, 0), expect.closeTo(0.5, 1)]] })]);
});

test("curve drawing on an imported page preserves rejected edits and stages successive revisions", async ({ page }) =>
{
  const dialog = await open(page);
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "labels", __rejectFigure: true }));
  await dialog.getByRole("toolbar").getByRole("button", { name: "Open", exact: true }).click();
  const { canvas, arm, drag } = drawingTools(page, dialog);
  const line = canvas.locator("[data-result-figure='37'] polyline");
  const hit = canvas.locator("[data-edit-figure='0']");
  await hit.press("Delete");
  await expect(dialog.getByRole("alert")).toContainText("Cannot change drawing");
  await expect(line).toBeVisible();
  await page.evaluate(() => Reflect.set(window, "__rejectFigure", false));
  await hit.press("ArrowRight");
  await expect.poll(async () => (await line.getAttribute("points"))?.split(/[ ,]/).map(Number))
    .toEqual([111, 50, expect.closeTo(221, 8), 200, 661, 300]);
  await hit.press("Shift+F10");
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(line).toHaveCount(0);
  await arm("Circle");
  await drag(230, 250, 350, 330);
  await expect(canvas.locator("[data-result-figure] ellipse")).toHaveCount(2);
  const edits = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { revision: number } }[] })
    .__calls.filter(call => call.command === "stage_result_archive_figure").map(call => call.args.revision));
  expect(edits).toEqual([0, 0, 1, 2]);
});

test("curve drawing uses the selected trace in its row and resizes one corner before collection", async ({ page }) =>
{
  const dialog = await open(page, "indexed");
  await dialog.getByLabel("Select Low::1 [I1=1]", { exact: true }).check();
  await dialog.getByLabel("Select High::2 [I1=2]", { exact: true }).check();
  const { canvas, click, arm, drag, save } = drawingTools(page, dialog, 1);
  await arm("Circle");
  await drag(240, 100, 560, 260);
  const ellipse = canvas.locator("[data-result-figure] ellipse");
  await expect(ellipse).toBeVisible();
  await expect(dialog.locator("[data-curve-row='0'] [data-result-figure]")).toHaveCount(0);
  await click(400, 100);
  await expect(canvas.locator("[data-vertex='1']")).toBeVisible();
  await drag(560, 260, 600, 300);
  await expect.poll(async () => Number(await ellipse.getAttribute("rx"))).toBeCloseTo(180, -1);
  await expect.poll(async () => Number(await ellipse.getAttribute("ry"))).toBeCloseTo(100, -1);
  await viewCommand(dialog, "Collect curves");
  await expect(dialog.locator("[data-result-figure] ellipse")).toHaveCount(1);
  const [plot] = await save();
  expect(plot.drawings).toEqual([expect.objectContaining({ kind: "circle", anchor: 2,
    pixels: [[expect.closeTo(240, -1), expect.closeTo(100, -1)], [expect.closeTo(600, -1), expect.closeTo(300, -1)]] })]);
});

test("curve drawing switches pages without carrying a draft and zooms a linked line in log coordinates", async ({ page }) =>
{
  const dialog = await open(page);
  const tabs = dialog.getByRole("tablist", { name: "Result pages" });
  const tools = dialog.getByRole("toolbar", { name: "Results tools" });
  const { canvas, click, arm, drag } = drawingTools(page, dialog);
  await arm("Circle"); await drag(240, 100, 560, 260);
  await expect(canvas.locator("[data-result-figure] ellipse")).toHaveCount(1);
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "labels"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await dialog.getByLabel("Select V(load)", { exact: true }).check();
  await arm("Line"); await click(355, 185); await click(540, 220); await click(540, 220, "right");
  const line = canvas.locator("[data-result-figure='102'] polyline");
  await expect(line).toBeVisible();
  const width = () => line.evaluate(element => (element as SVGGraphicsElement).getBBox().width);
  expect(await width()).toBeCloseTo(185, -1);
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  await drag(263, 108, 633, 263);
  await expect.poll(width).toBeCloseTo(370, -1);
  await arm("Line"); await click(250, 220);
  await tabs.getByRole("tab", { name: "DC Transfer Characteristic", exact: true }).click();
  await expect(canvas.locator("[data-result-figure] ellipse")).toHaveCount(1);
  await expect(canvas.locator(".phasor-drawing-preview, [data-curve-drawing-tool], [data-result-figure] polyline")).toHaveCount(0);
  await tabs.getByRole("tab", { name: "Saved labels", exact: true }).click();
  await expect(line).toBeVisible();
  await expect(canvas.locator("[data-result-figure]")).toHaveCount(3);
});

test("black results background changes only screen ink and leaves print and picture export intact", async ({page},info) =>
{
  const dialog = await open(page, "diagrams");
  await dialog.getByRole("combobox", { name: "Theme", exact: true }).selectOption("light");
  const content = dialog.locator(".results-window-content");
  const plot = dialog.locator("[data-result-curve] .curve-line").first();
  const chrome = dialog.locator(".results-window-toolbar");
  const paper = await exportResults(page, dialog, "Picture...");
  const stroke = () => plot.evaluate(line => getComputedStyle(line).stroke);
  const original = await stroke();
  const samples = await plot.getAttribute("points");
  const controls = await chrome.evaluate(node => getComputedStyle(node).backgroundColor);
  await page.emulateMedia({media:"print"});
  const printed = await stroke();
  await page.emulateMedia({media:"screen"});
  const toggle = async () =>
  {
    await dialog.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
    await dialog.getByRole("menuitemcheckbox", { name: "Black results background", exact: true }).click();
  };
  await toggle();
  await expect(content).toHaveCSS("background-color","rgb(0, 0, 0)");
  await expect(page.locator(".canvas-area")).toHaveCSS("background-color","rgb(247, 248, 252)");
  await expect(chrome).toHaveCSS("background-color",controls);
  await expect(plot).toHaveAttribute("points",samples!);
  expect(await stroke()).not.toBe(original);
  await expect(dialog.getByRole("combobox", { name: "Theme", exact: true })).toHaveValue("light");
  const second = await exportResults(page,dialog,"Picture...");
  expect(second.svg).toEqual(paper.svg);
  await dialog.screenshot({path: info.outputPath("black-results.png")});
  await page.emulateMedia({media:"print"});
  expect(await stroke()).toBe(printed);
  await expect(content).toHaveCSS("background-color","rgb(255, 255, 255)");
  await page.emulateMedia({media:"screen"});
  await page.reload();
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  await expect(content).toHaveCSS("background-color","rgb(0, 0, 0)");
  await toggle();
  await expect(content).toHaveCSS("background-color","rgb(247, 248, 252)");
  expect(await stroke()).toBe(original);
});

test("analog markers and horizontal shift follow selection without changing exported samples", async ({ page }) =>
{
  const results = await open(page);
  await results.getByLabel("Select V(out)", { exact: true }).check();
  const button = results.getByRole("button", { name: "Properties...", exact: true });
  const dialog = page.getByRole("dialog", { name: "Curve properties", exact: true });
  const curve = results.locator('[data-result-curve="0"]');
  const line = curve.locator(".curve-line");
  const original = await line.getAttribute("points");
  const values = (await exportResults(page, results, "As Text...")).text;
  await button.click();
  await dialog.getByLabel("Marker type").selectOption("3");
  await dialog.getByLabel("Shift", { exact: true }).fill("2");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(line).toHaveAttribute("points", original!);
  await expect(curve.locator("[data-curve-marker]")).toHaveCount(0);
  await button.click();
  await dialog.getByLabel("Marker type").selectOption("2");
  await dialog.getByLabel("Marker count").fill("4");
  await dialog.getByLabel("Marker size").fill("8");
  await dialog.getByLabel("Shift", { exact: true }).fill("1");
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await page.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/marker-settings.png"}); }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(curve.locator('[data-curve-marker="2"]')).toHaveCount(4);
  await expect(results.locator('[data-result-curve="1"] [data-curve-marker]')).toHaveCount(0);
  await expect(line).not.toHaveAttribute("points", original!);
  const x = Number((await line.getAttribute("points"))!.split(",")[0]);
  expect(x).toBeCloseTo(78 + 740 / 5);
  await expect(curve.locator('[data-curve-marker="2"]').first()).toHaveAttribute("transform", /^translate\(371 /);
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await results.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/marker-view.png"}); }
  expect((await exportResults(page, results, "As Text...")).text).toBe(values);
  await button.click();
  await expect(dialog.getByLabel("Marker count")).toHaveValue("4");
  await expect(dialog.getByLabel("Shift", { exact: true })).toHaveValue("1");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await results.getByLabel("Select I(out)", { exact: true }).check();
  await button.click();
  await dialog.getByLabel("Marker type").selectOption("6");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(results.locator('[data-result-curve="1"] [data-curve-marker="6"]')).toHaveCount(4);
  await expect(results.locator('[data-result-curve="1"] [data-curve-marker="6"]').first()).toHaveAttribute("transform", /^translate\(371 /);
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(page.getByRole("img", { name: "Analysis curves" }).locator('[data-curve-marker="6"]')).toHaveCount(8);
});

test("archived bus settings govern waveform, inspection, selection and coincident events", async ({ page }) =>
{
  const results = await open(page);
  const tools = results.getByRole("toolbar");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture" }));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await results.getByLabel("Select Bus", { exact: true }).check();
  const button = results.getByRole("button", { name: "Properties...", exact: true });
  const dialog = page.getByRole("dialog", { name: "Curve properties", exact: true });
  const canvas = results.getByRole("img", { name: "Digital waveforms" });
  const lane = canvas.locator(".digital-waveform").last();
  await button.click();
  await expect(dialog.getByLabel("Marker type")).toHaveCount(0);
  await dialog.getByLabel("Numbers").selectOption("3");
  await dialog.getByLabel("MSB").uncheck();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(lane).toHaveAttribute("aria-label", "Bus (MSB, LSB)");
  await button.click();
  await expect(dialog.getByLabel("Numbers")).toHaveValue("0");
  await expect(dialog.getByLabel("MSB")).toBeChecked();
  await dialog.getByLabel("Numbers").selectOption("3");
  await dialog.getByLabel("MSB").uncheck();
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await page.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/bus-settings.png"}); }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(lane).toHaveAttribute("aria-label", "Bus (LSB)");
  await expect(lane).toContainText("0h");
  const staged = await page.evaluate(() => (globalThis as unknown as {__calls: {command: string; args: unknown}[]}).__calls
    .slice().reverse().find(call => call.command === "stage_result_archive_pens")?.args);
  expect(staged).toMatchObject({ curves: [3], presentation: {bus: {numbers: 3, checked: [false, true]}} });
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  const at = await screenPoint(canvas, 144 + 714 * 0.1, 35);
  await page.mouse.click(at.x, at.y);
  await expect(results.getByRole("region", { name: "Cursor A readout" })).toContainText("0h (LSB = 0)");
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await results.screenshot({path: process.env.TIARA_TEXT_SCREENSHOTS + "/bus-view.png"}); }
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await results.getByLabel("Curve", { exact: true }).selectOption("3");
  const table = await exportResults(page, results, "As Text...");
  const decimal = await exportDecimal(page);
  expect(table.text).toBe(`Time [s]\tHexadecimal\tLSB\r\n0\t0h\t0\r\n0${decimal}25\t?h\tX\r\n0${decimal}25\t1h\t1\r\n`);
  await results.getByRole("tab", { name: "Curves", exact: true }).click();
  await button.click();
  await expect(dialog.getByLabel("Numbers")).toHaveValue("3");
  await dialog.getByLabel("LSB").uncheck();
  await dialog.getByLabel("Numbers").selectOption("2");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(lane).toHaveAttribute("aria-label", "Bus (MSB, LSB)");
  await expect(lane).toContainText("2");
});

async function placeCursor(page: Page, results: Locator, kind: string, x: number, y: number)
{
  await results.getByRole("button", { name: "Cursor " + kind, exact: true }).click();
  const point = await screenPoint(results.locator("[data-result-canvas]"), x, y);
  await page.mouse.click(point.x, point.y);
}

test("cursor frequency and slope follow navigation, interpolation, gaps and the View setting", async ({ page }) =>
{
  const results = await open(page, "grid");
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 263, 301);
  const all = results.getByRole("button", { name: "All curves", exact: true });
  const selected = results.getByRole("button", { name: "Selected curves", exact: true });
  const grid = results.getByRole("table", { name: "All curves at cursors" });
  const row = (name: string) => grid.getByRole("row").filter({ hasText: name }).locator("td");
  await all.click();
  await expect(grid.getByRole("columnheader")).toHaveText(["Curve", "A"]);
  await expect(row("Gapped")).toHaveText("—");
  await selected.click();
  await placeCursor(page, results, "B", 633, 146);
  const pair = results.getByRole("region", { name: "Cursor differences" });
  await expect(pair.locator("dd")).toHaveText(["2.000000000", "4.000000000", "0.5000000000", "2.000000000"]);
  await all.click();
  await expect(row("Ramp")).toHaveText(["1.000000000", "3.000000000", "2.000000000", "1.000000000"]);
  await expect(row("Gapped")).toHaveText(["—", "2.000000000", "—", "—"]);
  const folder = process.env.TIARA_CURSOR_SCREENSHOTS;
  if (folder) { await results.screenshot({ path: folder + "/cursor-grid.png" }); }
  const toggle = async () =>
  {
    await results.getByRole("menubar").getByRole("menuitem", { name: "View", exact: true }).click();
    await results.getByRole("menuitemcheckbox", { name: "Freq. and slope" }).click();
  };
  await toggle();
  await expect(grid.getByRole("columnheader")).toHaveText(["Curve", "A", "B", "B − A"]);
  await selected.click();
  await expect(pair.locator("dd")).toHaveCount(2);
  await toggle();
  await results.locator("[data-result-canvas]").focus();
  await page.keyboard.press("Control+ArrowLeft");
  await expect(pair.locator("dd")).toHaveText(["1.000000000", "3.000000000", "1.000000000", "3.000000000"]);
  await page.keyboard.press("ArrowRight");
  await expect(pair.locator("dd")).toHaveText(Array(4).fill("0.000000000"));
  await all.click();
  await expect(row("Pulse").last()).toHaveText("—");
});

test("the cursor grid treats tiny intervals as undefined while the selected pair retains the slope", async ({ page }) =>
{
  const results = await open(page, "tiny");
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 78, 340);
  await placeCursor(page, results, "B", 818, 30);
  await expect(results.getByRole("region", { name: "Cursor differences" }).locator("dd").last()).toHaveText("1.000000000e+13");
  await results.getByRole("button", { name: "All curves", exact: true }).click();
  await expect(results.locator(".cursor-grid td:last-child")).toHaveText(["—", "—"]);
});

test("Shift B to A refuses a log shift through zero without moving the curve", async ({ page }) =>
{
  const results = await open(page, "log-shift");
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 78, 340);
  await placeCursor(page, results, "B", 818, 30);
  const line = results.locator(".curve-line").first();
  const before = await line.getAttribute("points");
  await results.getByRole("button", { name: "Shift B to A" }).click();
  await expect(results.getByText("Error: Cannot align this curve outside its X axis range.")).toBeVisible();
  await expect(line).toHaveAttribute("points", before!);
});

test("Move cursor snaps X and Y to measured samples and rejects out-of-range values", async ({ page }) =>
{
  const results = await open(page, "grid");
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 78, 301);
  await placeCursor(page, results, "B", 633, 146);
  const a = results.getByRole("region", { name: "Cursor A readout" });
  const b = results.getByRole("region", { name: "Cursor B readout" });
  const move = a.getByRole("button", { name: "Move cursor A" });
  const dialog = page.getByRole("dialog", { name: "Move cursor A" });
  const input = dialog.getByRole("spinbutton");
  await move.click();
  await input.fill("-1");
  await input.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("between 0 and 4");
  await input.fill("1.1");
  await input.press("Enter");
  await expect(a.locator("dd")).toHaveText(["Gapped", "3", "2.000000000", "2.000000000"]);
  await move.click();
  await dialog.getByLabel("Coordinate").selectOption("1");
  await input.fill("1");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(a.locator("dd").nth(1)).toHaveText("3");
  await move.click();
  await dialog.getByLabel("Coordinate").selectOption("1");
  await input.fill("1");
  const folder = process.env.TIARA_CURSOR_SCREENSHOTS;
  if (folder) { await dialog.screenshot({ path: folder + "/cursor-position.png" }); }
  await input.press("Enter");
  await expect(a.locator("dd").nth(1)).toHaveText("1");
  await expect(b.locator("dd")).toHaveText(["Pulse", "4", "3.000000000", "5.000000000"]);
});

for (const fixture of ["smith", "ac"])
{
  test("Move cursor by frequency skips gaps in " + fixture, async ({ page }) =>
  {
    const results = await open(page, fixture);
    await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
    const smith = fixture === "smith";
    await placeCursor(page, results, "B", smith ? 448 - 0.6 * 155 / 1.12 : 78, smith ? 185 - 0.2 * 155 / 1.12 : 340);
    await results.getByRole("button", { name: "Move cursor B" }).click();
    const input = page.getByRole("spinbutton", { name: "Frequency [Hz]" });
    await expect(input).toHaveValue(smith ? "1000" : "10");
    await input.fill(smith ? "2100" : "800");
    await input.press("Enter");
    await expect(results.getByRole("region", { name: "Cursor B readout" })).toContainText(smith ? "S11 · 3000 Hz" : "1000.000000");
  });
}

test("Smith cursors use full nonreciprocal S matrices, skip gaps and export all four pairs", async ({ page }) =>
{
  const results = await open(page, "smith");
  const toolbar = results.getByRole("toolbar");
  const canvas = results.getByRole("img", { name: "Smith interactive plot" });
  await expect(canvas.locator("[data-smith-grid] circle")).toHaveCount(6);
  await expect(toolbar.getByRole("button", { name: "Save", exact: true })).toBeDisabled();
  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  const radius = 155 / 1.12;
  await placeCursor(page, results, "A", 448 - 0.6 * radius, 185 - 0.2 * radius);
  await placeCursor(page, results, "B", 448 + 0.2 * radius, 185 + 0.4 * radius);
  const a = results.getByRole("region", { name: "Cursor A readout" });
  const b = results.getByRole("region", { name: "Cursor B readout" });
  const diff = results.getByRole("region", { name: "Cursor differences" });
  const pair = (panel: Locator, name: string) => panel.getByRole("row").filter({ hasText: name }).locator("td");
  await expect(a).toContainText("S11 · 1000 Hz");
  await expect(b).toContainText("S22 · 4000 Hz");
  await expect(pair(a, "S12")).toHaveText(["0.5", "53.1301"]);
  await expect(pair(a, "S21")).toHaveText(["0.1", "-53.1301"]);
  await expect(pair(diff, "S21")).toHaveText(["0", "—"]);
  await expect(pair(diff, "S12")).toHaveText(["0.3", "0"]);
  const folder = process.env.TIARA_CURSOR_SCREENSHOTS;
  if (folder) { await results.screenshot({ path: folder + "/smith-cursors.png" }); }
  await results.getByRole("combobox", { name: "Cursor format" }).selectOption("rectangular");
  await expect(pair(a, "S11")).toHaveText(["-0.6", "0.2"]);
  await expect(pair(b, "S22")).toHaveText(["0.2", "-0.4"]);
  await expect(pair(diff, "S11")).toHaveText(["-0.6", "-0.2"]);
  await expect(pair(diff, "S22")).toHaveText(["0.2", "0.4"]);
  await canvas.focus();
  await page.keyboard.press("ArrowRight");
  await expect(a).toContainText("3000 Hz");
  await expect(pair(a, "S21")).toHaveText(["0.1", "0.12"]);
  await page.keyboard.press("Control+ArrowLeft");
  await expect(pair(diff, "S11")).toHaveText(["0", "0"]);
  await expect(b).toContainText("3000 Hz");
  const text = (await exportResults(page, results, "As Text...")).text;
  expect(text).toContain("Frequency [Hz]\tRe S11\tIm S11\tRe S12\tIm S12\tRe S21\tIm S21\tRe S22\tIm S22");
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(results.getByText("Im S21", { exact: true }).first()).toBeVisible();
});

test("Shift B to A aligns effective coordinates without changing samples or the curve selection", async ({ page }) =>
{
  const results = await open(page);
  const original = (await exportResults(page, results, "As Text...")).text;
  const toolbar = results.getByRole("toolbar");
  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 633, 185);
  await placeCursor(page, results, "B", 263, 340);
  const a = results.getByRole("region", { name: "Cursor A readout" });
  const b = results.getByRole("region", { name: "Cursor B readout" });
  const selected = results.getByLabel("Select V(out)", { exact: true });
  await selected.check();
  const shift = results.getByRole("button", { name: "Shift B to A" });
  await expect(b.locator("dd")).toHaveText(["I(out)", "2", "1.000000000", "0.02000000000"]);
  const delta = results.getByRole("region", { name: "Cursor differences" }).locator("dd");
  await expect(delta).toHaveText(["-2.000000000", "—", "0.5000000000", "—"]);
  const folder = process.env.TIARA_CURSOR_SCREENSHOTS;
  if (folder) { await results.screenshot({ path: folder + "/align-before.png" }); }
  await shift.click();
  await expect(b.locator("dd")).toHaveText(["I(out)", "2", "3.000000000", "0.02000000000"]);
  await expect(a.locator("dd")).toHaveText(["V(out)", "4", "3.000000000", "8.000000000"]);
  await expect(shift).toBeDisabled();
  await expect(delta).toHaveText(["0.000000000", "—", "0.000000000", "—"]);
  await expect(selected).toBeChecked();
  const markerX = async (id: string) => Number(await results.locator('[data-result-cursor="' + id + '"] circle').getAttribute("cx"));
  expect(await markerX("A")).toBeCloseTo(78 + 740 * 3 / 6);
  expect(await markerX("B")).toBeCloseTo(await markerX("A"));
  if (folder) { await results.screenshot({ path: folder + "/align-after.png" }); }
  await results.locator("[data-result-canvas]").focus();
  await page.keyboard.press("Control+ArrowRight");
  await expect(b.locator("dd")).toHaveText(["I(out)", "3", "4.000000000", "0.04000000000"]);
  await shift.click();
  await expect(b.locator("dd")).toHaveText(["I(out)", "3", "3.000000000", "0.04000000000"]);
  expect(await markerX("A")).toBeCloseTo(78 + 740 * 3 / 6);
  await selected.uncheck();
  expect((await exportResults(page, results, "As Text...")).text).toBe(original);
});

test("Shift B to A on a shared curve uses the pre-click A position", async ({ page }) =>
{
  const results = await open(page);
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await placeCursor(page, results, "A", 263, 301);
  await placeCursor(page, results, "B", 633, 185);
  await results.getByRole("button", { name: "Shift B to A" }).click();
  await expect(results.getByRole("region", { name: "Cursor A readout" }).locator("dd")).toHaveText(["V(out)", "2", "-1.000000000", "2.000000000"]);
  await expect(results.getByRole("region", { name: "Cursor B readout" }).locator("dd")).toHaveText(["V(out)", "4", "1.000000000", "8.000000000"]);
});

test("cursor context menu removes one analog marker without changing traces, selection or the other cursor", async ({ page }) =>
{
  const results = await open(page);
  const canvas = results.getByRole("img", { name: "DC Transfer Characteristic interactive plot" });
  const selected = results.getByLabel("Select V(out)", { exact: true });
  await selected.check();
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  for (const [kind, x, y] of [["A", 263, 301], ["B", 633, 185]] as const)
  {
    await results.getByRole("button", { name: "Cursor " + kind, exact: true }).click();
    const point = await screenPoint(canvas, x, y);
    await page.mouse.click(point.x, point.y);
  }
  const a = canvas.locator('[data-result-cursor="A"]');
  const b = canvas.locator('[data-result-cursor="B"]');
  const readout = results.getByRole("region", { name: "Cursor B readout" });
  const marker = results.getByRole("menu", { name: "Cursor A actions" });
  const curve = canvas.locator('[data-result-curve="0"] .curve-line');
  const samples = await curve.getAttribute("points");
  await expect(readout).toContainText("8.000000000");
  await a.locator("rect").click({ button: "right" });
  await expect(marker).toBeVisible();
  await expect(results.getByRole("menu")).toHaveCount(1);
  if (process.env.TIARA_CURSOR_SCREENSHOTS)
  {
    await results.screenshot({ path: process.env.TIARA_CURSOR_SCREENSHOTS + "/delete-cursor.png" });
  }
  await page.keyboard.press("Escape");
  await expect(marker).toHaveCount(0);
  await expect(a).toBeFocused();
  await expect(results.getByRole("region", { name: "Cursor differences" })).toBeVisible();
  await a.press("Shift+F10");
  await marker.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(a).toHaveCount(0);
  await expect(results.getByRole("region", { name: "Cursor A readout" })).toContainText("Not placed");
  await expect(results.getByRole("region", { name: "Cursor differences" })).toHaveCount(0);
  await expect(readout).toContainText("8.000000000");
  await b.press("Delete");
  await expect(b).toHaveCount(0);
  await expect(canvas).toBeFocused();
  await expect(selected).toBeChecked();
  await expect(curve).toHaveAttribute("points", samples!);
});

test("digital cursor context actions stay on the original page and never move the active cursor", async ({ page }) =>
{
  const results = await open(page);
  const toolbar = results.getByRole("toolbar");
  await page.evaluate(() => Object.assign(window, { __archiveChoice: "fixture", __cursorPages: true }));
  await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  const canvas = results.getByRole("img", { name: "Digital waveforms" });
  const a = canvas.locator('[data-result-cursor="A"]');
  const b = results.getByRole("region", { name: "Cursor B readout" });
  const menu = results.getByRole("menu", { name: "Cursor A actions" });
  const first = await screenPoint(canvas, 144 + 714 / 4, 35);
  await page.mouse.click(first.x, first.y);
  await b.getByRole("button", { name: "Cursor B" }).click();
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowLeft");
  await expect(b.locator("dd").first()).toHaveText("0.6");
  await a.locator("rect").click({ button: "right" });
  await expect(menu).toBeVisible();
  await expect(b.locator("dd").first()).toHaveText("0.6");
  await results.getByRole("tab", { name: "Second capture" }).click();
  await expect(menu).toHaveCount(0);
  await canvas.focus();
  await page.keyboard.press("Home");
  await expect(a).toHaveCount(1);
  await results.getByRole("tab", { name: "Saved digital" }).click();
  await expect(canvas.locator(".digital-cursor")).toHaveCount(2);
  await a.locator("rect").click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(a).toHaveCount(0);
  await expect(results.getByRole("region", { name: "Cursor differences" })).toHaveCount(0);
  await expect(b.locator("dd").first()).toHaveText("0.6");
  await expect(b.getByRole("button")).toHaveAttribute("aria-pressed", "true");
  await results.getByRole("tab", { name: "Second capture" }).click();
  await expect(results.getByRole("region", { name: "Cursor A readout" }).locator("dd").first()).toHaveText("0");
});

test("cursor extrema follow plateaus, compare X distances, stop at gaps and choose last global ties", async ({ page }) =>
{
  const results = await open(page);
  const tools = results.getByRole("toolbar");
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "extrema"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = results.getByRole("img", { name: "Output voltage interactive plot" });
  const traces = canvas.locator(".curve-line");
  const geometry = () => traces.evaluateAll(lines => lines.map(line => line.getAttribute("points")));
  await expect(traces).toHaveCount(2);
  const original = await geometry();
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  for (const [kind, time, voltage] of [["A", 3, 1], ["B", 1, 4]] as const)
  {
    await results.getByRole("button", { name: "Cursor " + kind, exact: true }).click();
    const point = await screenPoint(canvas, 78 + 740 * (time + 3) / 13, 340 - 31 * voltage);
    await page.mouse.click(point.x, point.y);
  }
  const a = results.getByRole("region", { name: "Cursor A readout" }).locator("dd").nth(2);
  const b = results.getByRole("region", { name: "Cursor B readout" }).locator("dd").nth(2);
  const submenu = results.getByRole("menu", { name: "Jump to" });
  async function jump(kind: "A" | "B", action: string)
  {
    await canvas.locator(`[data-result-cursor="${kind}"]`).press("Shift+F10");
    await results.getByRole("menuitem", { name: "Jump to" }).click();
    await expect(submenu).toBeVisible();
    if (action === "Local maximum" && process.env.TIARA_CURSOR_SCREENSHOTS)
    { await results.screenshot({ path: process.env.TIARA_CURSOR_SCREENSHOTS + "/extrema.png" }); }
    await submenu.getByRole("menuitem", { name: action, exact: true }).click();
  }
  // Both plateaus end two seconds from the valley. The forward candidate wins.
  await jump("A", "Local maximum");
  await expect(a).toHaveText("5.000000000");
  await expect(b).toHaveText("1.000000000");
  // B's nearer valley is two samples forward, not one sample back at −3 s.
  await jump("B", "Local minimum");
  await expect(b).toHaveText("3.000000000");
  await expect(a).toHaveText("5.000000000");
  // Arrow navigation crosses a gap. A local search must stop at that gap.
  await canvas.press("ArrowRight");
  await expect(a).toHaveText("7.000000000");
  await jump("A", "Local minimum");
  await expect(a).toHaveText("8.000000000");
  await jump("B", "Local maximum");
  await expect(b).toHaveText("5.000000000");
  await jump("B", "Global minimum");
  await expect(b).toHaveText("10.00000000");
  await expect(a).toHaveText("8.000000000");
  expect(await geometry()).toEqual(original);
  // Global search sees the full trace even when the target is off screen.
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screenPoint(canvas, 265, 50);
  const end = await screenPoint(canvas, 730, 340);
  await page.mouse.move(start.x, start.y); await page.mouse.down(); await page.mouse.move(end.x, end.y); await page.mouse.up();
  const zoomed = await geometry();
  expect(zoomed).not.toEqual(original);
  await jump("A", "Global maximum");
  await expect(a).toHaveText("9.000000000");
  await expect(b).toHaveText("10.00000000");
  expect(await geometry()).toEqual(zoomed);
});

test("cursor annotation cancels cleanly and keeps the original sample when the cursor moves", async ({ page }) =>
{
  const results = await open(page);
  const tools = results.getByRole("toolbar", { name: "Results tools" });
  const canvas = results.getByRole("img", { name: "DC Transfer Characteristic interactive plot" });
  const other = results.getByLabel("Select I(out)", { exact: true });
  await other.check();
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  await results.getByRole("button", { name: "Cursor B", exact: true }).click();
  const point = await screenPoint(canvas, 633, 185);
  await page.mouse.click(point.x, point.y);
  const cursor = canvas.locator('[data-result-cursor="B"]');
  const sample = await cursor.locator("circle").evaluate(node =>
    [Number(node.getAttribute("cx")), Number(node.getAttribute("cy"))]);
  const label = canvas.locator('[aria-label="Text annotation"]');
  const placement = canvas.locator("[data-result-text-placement]");
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  const text = editor.getByRole("textbox", { name: "Text", exact: true });
  async function annotate(body: string, button: "Cancel" | "OK")
  {
    await cursor.locator("rect").click({ button: "right" });
    await results.getByRole("menuitem", { name: "Annotate curve point...", exact: true }).click();
    await expect(text).toHaveValue("");
    await text.fill(body);
    await editor.getByRole("button", { name: button, exact: true }).click();
  }
  await annotate("Discard", "Cancel");
  await expect(placement).toHaveCount(0);
  await expect(label).toHaveCount(0);
  await annotate("Abandon placement", "OK");
  await expect(placement).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(placement).toHaveCount(0);
  await expect(label).toHaveCount(0);
  await annotate("8 V output", "OK");
  await expect(placement).toHaveCount(1);
  const place = await screenPoint(canvas, 355.5, 95);
  await page.mouse.click(place.x, place.y);
  await expect(label).toContainText("8 V output");
  const leader = label.locator("[data-result-text-leader]");
  const endpoint = () => leader.evaluate(line =>
  {
    const { e, f } = (line.closest('[aria-label="Text annotation"]') as SVGGElement).transform.baseVal.getItem(0).matrix;
    return [e + Number(line.getAttribute("x2")), f + Number(line.getAttribute("y2"))];
  });
  await expect(leader).toBeVisible();
  // The SVG transform matrix rounds its translation to single precision.
  const anchored = await endpoint();
  expect(anchored).toEqual(sample.map(value => expect.closeTo(value, 4)));
  await canvas.press("Control+ArrowLeft");
  await expect(results.getByRole("region", { name: "Cursor B readout" })).toContainText("4.000000000");
  expect(await endpoint()).toEqual(anchored);
  await expect(other).toBeChecked();
  if (process.env.TIARA_CURSOR_SCREENSHOTS)
  { await results.screenshot({ path: process.env.TIARA_CURSOR_SCREENSHOTS + "/cursor-annotation.png" }); }
  await tools.getByRole("button", { name: "Save", exact: true }).click();
  const args = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.find(call => call.command === "save_result_archive")?.args);
  expect(args).toMatchObject({ plots: [{ text: [{ anchor: 0, row: 0, draft: { body: "8 V output", border: true },
    pointTo: [3, 8], position: [expect.closeTo(1.5, 2), expect.closeTo(0.01 + (340 - 95) * (16 - 0.01) / 310, 1)] }] }] });
});

test("archived cursor annotation stays in the cursor row after a failed placement", async ({ page }) =>
{
  const results = await open(page);
  const tools = results.getByRole("toolbar", { name: "Results tools" });
  await page.evaluate(() => Reflect.set(window, "__archiveChoice", "rows"));
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  const top = results.locator('[data-curve-row="0"] svg.result-canvas');
  const bottom = results.locator('[data-curve-row="1"] svg.result-canvas');
  const click = async (svg: Locator, x: number, y: number) =>
  {
    const point = await screenPoint(svg, x, y);
    await page.mouse.click(point.x, point.y);
  };
  await results.getByRole("button", { name: "Cursor A", exact: true }).click();
  await click(top, 818, 185);
  await top.locator('[data-result-cursor="A"]').press("Shift+F10");
  await results.getByRole("menuitem", { name: "Annotate curve point...", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  await editor.getByRole("textbox", { name: "Text", exact: true }).fill("Upper trace");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  const actions = () => page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] })
    .__calls.filter(call => call.command === "stage_result_archive_text").map(call => call.args));
  await click(bottom, 280, 100);
  await expect(results.getByRole("alert")).toContainText("row");
  expect(await actions()).toEqual([]);
  await click(top, 280, 100);
  await expect(top.locator('[aria-label="Text annotation"]')).toContainText("Upper trace");
  await expect(results.getByRole("alert")).toHaveCount(0);
  expect(await actions()).toMatchObject([{ pageId: "owned-result-2", plot: 0, action: { type: "insert",
    label: { draft: { body: "Upper trace" }, anchor: 1, row: 0, pointTo: [3, 1.5] } } }]);
});
