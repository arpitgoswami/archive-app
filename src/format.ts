export function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function fmtBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = n;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  const digits = i === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[i]}`;
}

export function fmtDate(ms: number | null): string {
  if (!ms) return "—";
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return "—";
  return new Intl.DateTimeFormat(undefined, {
    year: "numeric",
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(d);
}

export function fmtShortDate(ms: number | null): string {
  if (!ms) return "—";
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return "—";
  const now = new Date();
  if (d.toDateString() === now.toDateString()) {
    return `Today, ${new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" }).format(d)}`;
  }
  return new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" }).format(d);
}

export function savedPercent(total: number, packed: number): number | null {
  if (!total || !packed || packed >= total) return null;
  return Math.round((1 - packed / total) * 100);
}

export function basename(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function stem(path: string): string {
  const name = basename(path);
  const lower = name.toLowerCase();
  for (const ext of [".tar.gz", ".tar.bz2", ".tbz2", ".tgz", ".tbz"]) {
    if (lower.endsWith(ext)) return name.slice(0, -ext.length);
  }
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

export function dirname(path: string): string {
  const idx = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  if (idx < 0) return path;
  if (idx === 0) return "/";
  if (idx === 2 && /^[A-Za-z]:[\\/]/.test(path)) return path.slice(0, 3);
  return path.slice(0, idx);
}

export function joinPath(dir: string, name: string): string {
  const sep = dir.includes("\\") || /^[A-Za-z]:/.test(dir) ? "\\" : "/";
  return `${dir.replace(/[\\/]+$/, "")}${sep}${name}`;
}

export function extOf(name: string): string {
  const base = basename(name);
  const dot = base.lastIndexOf(".");
  return dot >= 0 ? base.slice(dot + 1).toLowerCase() : "";
}

export type FileKind = "folder" | "image" | "video" | "audio" | "code" | "doc" | "archive" | "file";

const KINDS: Record<string, FileKind> = {};
function register(kind: FileKind, exts: string[]): void {
  for (const ext of exts) KINDS[ext] = kind;
}
register("image", ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif", "heic", "tiff", "psd"]);
register("video", ["mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "flv"]);
register("audio", ["mp3", "wav", "flac", "ogg", "m4a", "aac", "opus", "wma"]);
register("code", [
  "js", "mjs", "cjs", "ts", "tsx", "jsx", "rs", "py", "go", "java", "c", "h", "cpp", "hpp",
  "cs", "rb", "php", "html", "css", "scss", "json", "toml", "yaml", "yml", "sh", "sql", "lua",
  "swift", "kt", "dart", "xml", "env", "lock",
]);
register("doc", ["pdf", "doc", "docx", "txt", "md", "rtf", "xls", "xlsx", "ppt", "pptx", "csv", "epub"]);
register("archive", ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "zst"]);

export function fileKind(name: string, isDir: boolean): FileKind {
  if (isDir) return "folder";
  return KINDS[extOf(name)] ?? "file";
}

export function formatLabel(format: string): string {
  switch (format) {
    case "tar.gz":
      return "TAR.GZ";
    case "tar.bz2":
      return "TAR.BZ2";
    default:
      return format.toUpperCase();
  }
}

export function formatTone(format: string): string {
  switch (format) {
    case "zip":
      return "amber";
    case "rar":
      return "red";
    case "7z":
      return "blue";
    case "tar":
      return "slate";
    case "tar.gz":
    case "gz":
      return "green";
    case "tar.bz2":
    case "bz2":
      return "violet";
    default:
      return "slate";
  }
}

export function methodLabel(method: string): string {
  if (!method) return "—";
  return method;
}
