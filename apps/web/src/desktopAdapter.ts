import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { GraphOutput, validateGraphOutput } from "./types";

export function isTauriDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function pickLocalFolder(): Promise<string | null> {
  if (!isTauriDesktop()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Select Repository Folder to Analyze",
  });
  return typeof selected === "string" ? selected : null;
}

export async function analyzeLocalFolder(
  path: string,
  useCache = true
): Promise<GraphOutput> {
  const raw = await invoke<unknown>("analyze_local_folder", {
    path,
    useCache,
  });
  const checked = validateGraphOutput(raw);
  if (!checked.ok) {
    throw new Error(checked.error);
  }
  return checked.data;
}
