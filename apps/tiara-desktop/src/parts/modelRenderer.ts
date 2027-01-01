import type { Mesh } from "./types";
import { ModelRenderer } from "../wasm.ts";

type Surface = Mesh["surfaces"][number];
export function hasVisibleFaces(s: Surface): boolean {
  return s.material.opacity > 0 && (!s.colors?.length || s.colors.some(c => c[3] > 0));
}

export function createRenderer(canvas: HTMLCanvasElement, mesh: Mesh) {
  // Retain original indices for assembly layer masks without copying invisible meshes.
  const surfaces = mesh.surfaces.map(surface => hasVisibleFaces(surface) ? surface : null);
  let renderer: ModelRenderer | undefined = new ModelRenderer(canvas, JSON.stringify(surfaces), mesh.visible);
  return {
    draw(yaw: number, pitch: number, zoom: number, hidden?: ReadonlySet<number>) {
      if (!renderer) throw new Error("Model renderer: draw() called after dispose()");
      renderer.draw(yaw, pitch, zoom, Uint32Array.from(hidden ?? []));
    },
    dispose() {
      renderer?.free();
      renderer = undefined;
    },
  };
}
