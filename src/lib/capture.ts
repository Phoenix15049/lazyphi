// Asks Rust for the next key combination. Meanwhile this window must not react
// to the keys itself (Space would click the focused button, Ctrl+S would save).
import { ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";

/** Keys held so far, e.g. "ctrl+space". */
export const captured = ref("");

const block = (e: KeyboardEvent) => {
  e.preventDefault();
  e.stopImmediatePropagation();
};

export async function captureCombo(): Promise<string | null> {
  captured.value = "";
  (document.activeElement as HTMLElement | null)?.blur();
  const types = ["keydown", "keyup", "keypress"] as const;
  for (const t of types) window.addEventListener(t, block, true);
  const unlisten = await listen<string>("capture-progress", (e) => (captured.value = e.payload));
  try {
    return await api.captureKey();
  } finally {
    unlisten();
    for (const t of types) window.removeEventListener(t, block, true);
  }
}
