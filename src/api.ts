import { invoke, isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

// Every call to Rust goes through `call()`.
//
// Inside the Tauri window it's exactly `invoke()`, same command names and arguments
// as before. In a normal browser (`npm run dev`, then open http://localhost:1420)
// there is no Rust side, so `invoke()` would fail and every page would stay on
// "Loading…". There, `call()` answers from a small fake backend in mock.ts instead,
// so you can work on the design in the browser with hot reload.
//
// `import("./mock")` is a dynamic import: mock.ts becomes its own file in the build
// and is only downloaded when it's needed, i.e. never inside the real app.
export const inTauri = isTauri();

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(cmd, args);
  const { mockInvoke } = await import("./mock");
  return mockInvoke<T>(cmd, args);
}

// Opens a web page in the default browser (the opener plugin), or a new tab in the preview
export function openLink(url: string) {
  if (inTauri) openUrl(url);
  else window.open(url, "_blank", "noopener");
}
