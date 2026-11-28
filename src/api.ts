import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { mock } from "./mock";
import type { ArchiveInfo, FormatId, SourceStats } from "./state";

export const IS_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface Progress {
  op: string;
  phase: "start" | "progress" | "done";
  current: number;
  total: number;
  file: string;
  bytes: number;
  totalBytes: number;
  percent: number;
}

export interface CreateSpec {
  sources: string[];
  output: string;
  format: FormatId;
  level: number;
  password: string | null;
  overwrite: boolean;
}

export interface TestReport {
  entries: number;
  ok: boolean;
  errors: string[];
}

const ARCHIVE_EXTENSIONS = [
  "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "tbz2", "tbz",
];

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

export function isPasswordError(error: unknown): boolean {
  const text = errorText(error).toLowerCase();
  return (
    text.includes("password") ||
    text.includes("encrypted") ||
    text.includes("decrypt") ||
    text.includes("crc")
  );
}

export const api = {
  async list(path: string, password?: string): Promise<ArchiveInfo> {
    if (!IS_TAURI) return mock.list(path);
    return invoke<ArchiveInfo>("list_archive", { path, password: password || null });
  },

  async extract(
    path: string,
    dest: string,
    entries: number[] | null,
    password: string | null,
    overwrite: boolean,
  ): Promise<void> {
    if (!IS_TAURI) return mock.extract();
    await invoke("extract_archive", { path, dest, entries, password, overwrite });
  },

  async create(spec: CreateSpec): Promise<string> {
    if (!IS_TAURI) {
      await mock.create();
      return spec.output;
    }
    return invoke<string>("create_archive", { spec });
  },

  async test(path: string, password: string | null): Promise<TestReport> {
    if (!IS_TAURI) return mock.test();
    return invoke<TestReport>("test_archive", { path, password });
  },

  async add(path: string, sources: string[]): Promise<number> {
    if (!IS_TAURI) return mock.add();
    return invoke<number>("add_to_zip", { path, sources });
  },

  async remove(path: string, names: string[]): Promise<number> {
    if (!IS_TAURI) return mock.remove();
    return invoke<number>("delete_from_zip", { path, names });
  },

  async stats(sources: string[]): Promise<SourceStats> {
    if (!IS_TAURI) return mock.stats(sources);
    return invoke<SourceStats>("inspect_sources", { sources });
  },

  async hasWinrar(): Promise<boolean> {
    if (!IS_TAURI) return mock.tools();
    return invoke<boolean>("has_winrar");
  },

  async cancel(): Promise<void> {
    if (!IS_TAURI) return;
    await invoke("cancel_operation");
  },

  onProgress(callback: (progress: Progress) => void): () => void {
    if (!IS_TAURI) return () => {};
    let unlisten: UnlistenFn | null = null;
    let disposed = false;
    void listen<Progress>("archive-progress", (event) => callback(event.payload)).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  },

  async pickArchive(): Promise<string | null> {
    if (!IS_TAURI) return mock.demoPath;
    const picked = await open({
      multiple: false,
      directory: false,
      title: "Open archive",
      filters: [{ name: "Archives", extensions: ARCHIVE_EXTENSIONS }],
    });
    return typeof picked === "string" ? picked : null;
  },

  async pickSources(kind: "files" | "folder"): Promise<string[]> {
    if (!IS_TAURI) {
      return kind === "folder"
        ? ["C:\\Users\\Arpit\\Desktop\\brand-refresh"]
        : [mock.demoPath, "C:\\Users\\Arpit\\Desktop\\guidelines.pdf"];
    }
    const picked = await open({
      multiple: kind === "files",
      directory: kind === "folder",
      title: kind === "folder" ? "Add folder" : "Add files",
    });
    if (!picked) return [];
    return Array.isArray(picked) ? picked : [picked];
  },

  async pickSave(defaultPath: string, format: FormatId): Promise<string | null> {
    if (!IS_TAURI) return defaultPath || "C:\\Users\\Arpit\\Desktop\\archive.zip";
    const ext = format === "tar.gz" ? "tar.gz" : format === "tar.bz2" ? "tar.bz2" : format;
    const picked = await save({
      title: "Save archive",
      defaultPath,
      filters: [{ name: `${format.toUpperCase()} archive`, extensions: [ext] }],
    });
    return picked ?? null;
  },

  async pickDestination(defaultPath: string): Promise<string | null> {
    if (!IS_TAURI) return defaultPath;
    const picked = await open({
      multiple: false,
      directory: true,
      title: "Extract to folder",
      defaultPath,
    });
    return typeof picked === "string" ? picked : null;
  },

  async reveal(path: string): Promise<void> {
    if (!IS_TAURI) return;
    await revealItemInDir(path);
  },
};
