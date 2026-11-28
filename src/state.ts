import type { Progress } from "./api";

export type FormatId = "zip" | "7z" | "rar" | "tar" | "tar.gz" | "tar.bz2" | "gz" | "bz2";
export type SortKey = "name" | "size" | "packed" | "modified";
export type View = "open" | "create" | "recent";

export interface Entry {
  index: number;
  name: string;
  isDir: boolean;
  size: number;
  packed: number;
  modified: number | null;
  encrypted: boolean;
  method: string;
}

export interface ArchiveInfo {
  path: string;
  name: string;
  format: string;
  entries: Entry[];
  totalSize: number;
  totalPacked: number;
  fileCount: number;
  dirCount: number;
  encrypted: boolean;
  comment: string | null;
  solid: boolean;
  archiveSize: number;
}

export interface SourceStats {
  files: number;
  dirs: number;
  bytes: number;
}

export interface RecentItem {
  path: string;
  name: string;
  format: string;
  size: number;
  at: number;
}

export interface Toast {
  id: number;
  kind: "success" | "error" | "info";
  title: string;
  detail?: string;
}

export type Modal =
  | {
      kind: "extract";
      dest: string;
      scope: "all" | "selected";
      overwrite: boolean;
      error?: string;
      running?: boolean;
    }
  | { kind: "password"; path: string; error?: string; value?: string }
  | {
      kind: "confirm";
      title: string;
      body: string;
      confirmLabel: string;
      danger?: boolean;
      action: () => void;
    }
  | { kind: "about" }
  | { kind: "tools"; winrar: boolean };

export interface CreateState {
  sources: string[];
  stats: SourceStats | null;
  inspecting: boolean;
  format: FormatId;
  level: number;
  password: string;
  showPassword: boolean;
  output: string;
  outputTouched: boolean;
}

export const CREATE_FORMATS: {
  id: FormatId;
  label: string;
  note: string;
  color: string;
  external?: boolean;
}[] = [
  { id: "zip", label: "ZIP", note: "Deflate · AES-256", color: "amber" },
  { id: "7z", label: "7Z", note: "LZMA2 · solid", color: "blue" },
  { id: "rar", label: "RAR", note: "via WinRAR", color: "red", external: true },
  { id: "tar.gz", label: "TAR.GZ", note: "gzip", color: "green" },
  { id: "tar", label: "TAR", note: "uncompressed", color: "slate" },
  { id: "tar.bz2", label: "TAR.BZ2", note: "bzip2", color: "violet" },
];

export const FORMAT_EXT: Record<FormatId, string> = {
  zip: ".zip",
  "7z": ".7z",
  rar: ".rar",
  tar: ".tar",
  "tar.gz": ".tar.gz",
  "tar.bz2": ".tar.bz2",
  gz: ".gz",
  bz2: ".bz2",
};

export const state = {
  view: "open" as View,
  archive: null as ArchiveInfo | null,
  archiveLoading: false,
  filter: "",
  sortKey: "name" as SortKey,
  sortDir: 1 as 1 | -1,
  selected: new Set<number>(),
  lastIndex: null as number | null,
  create: {
    sources: [],
    stats: null,
    inspecting: false,
    format: "zip" as FormatId,
    level: 6,
    password: "",
    showPassword: false,
    output: "",
    outputTouched: false,
  } as CreateState,
  progress: null as Progress | null,
  toasts: [] as Toast[],
  recent: [] as RecentItem[],
  modal: null as Modal | null,
  dragOver: false,
  winrar: false,
  toastSeq: 1,
};

const RECENT_KEY = "archive.recent.v1";

export function loadRecent(): void {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (raw) state.recent = JSON.parse(raw) as RecentItem[];
  } catch {
    state.recent = [];
  }
}

export function saveRecent(): void {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(state.recent.slice(0, 30)));
  } catch {
    /* storage can be unavailable; recent is a convenience only */
  }
}

export function addRecent(info: ArchiveInfo): void {
  state.recent = [
    {
      path: info.path,
      name: info.name,
      format: info.format,
      size: info.archiveSize,
      at: Date.now(),
    },
    ...state.recent.filter((r) => r.path !== info.path),
  ].slice(0, 30);
  saveRecent();
}

export function toast(kind: Toast["kind"], title: string, detail?: string): void {
  const item: Toast = { id: state.toastSeq++, kind, title, detail };
  state.toasts = [...state.toasts, item].slice(-4);
  window.setTimeout(() => {
    state.toasts = state.toasts.filter((t) => t.id !== item.id);
    document.dispatchEvent(new CustomEvent("archive:toast-expired"));
  }, kind === "error" ? 7000 : 4200);
}

export function clearSelection(): void {
  state.selected = new Set();
  state.lastIndex = null;
}

export function visibleEntries(): Entry[] {
  const archive = state.archive;
  if (!archive) return [];
  const q = state.filter.trim().toLowerCase();
  let rows = q
    ? archive.entries.filter((e) => e.name.toLowerCase().includes(q))
    : archive.entries.slice();

  const dir = state.sortDir;
  const key = state.sortKey;
  const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
  rows.sort((a, b) => {
    if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
    let cmp = 0;
    if (key === "name") cmp = collator.compare(a.name, b.name);
    else if (key === "size") cmp = a.size - b.size;
    else if (key === "packed") cmp = a.packed - b.packed;
    else cmp = (a.modified ?? 0) - (b.modified ?? 0);
    return cmp * dir;
  });
  return rows;
}

export function formatIsModifiable(format: string): boolean {
  return format === "zip";
}

export function isArchivePath(path: string): boolean {
  const p = path.toLowerCase();
  return [
    ".zip",
    ".rar",
    ".7z",
    ".tar",
    ".tar.gz",
    ".tgz",
    ".tar.bz2",
    ".tbz2",
    ".tbz",
    ".gz",
    ".bz2",
  ].some((ext) => p.endsWith(ext));
}

export function suggestedOutput(): string {
  const first = state.create.sources[0];
  if (!first) return "";
  const base = first.split(/[\\/]/).filter(Boolean).pop() ?? "archive";
  const stem = base.includes(".") && !base.startsWith(".") ? base.slice(0, base.lastIndexOf(".")) : base;
  return `${stem || "archive"}${FORMAT_EXT[state.create.format]}`;
}
