import type { FileKind } from "./format";

const paths: Record<string, string> = {
  layers:
    '<path d="M12 3 21 7.8 12 12.6 3 7.8 12 3Z"/><path d="m3 12 9 4.8 9-4.8"/><path d="m3 16.2 9 4.8 9-4.8"/>',
  folder:
    '<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5h3.2l2 2.2h7.8A2.5 2.5 0 0 1 21 9.7v7.8A2.5 2.5 0 0 1 18.5 20h-13A2.5 2.5 0 0 1 3 17.5v-10Z"/>',
  "folder-open":
    '<path d="M3 8V6.5A2.5 2.5 0 0 1 5.5 4h3.2l2 2.2h7.8A2.5 2.5 0 0 1 21 8.7v1.8"/><path d="M3.2 20 5 11.6a2 2 0 0 1 2-1.6h14.2a1.6 1.6 0 0 1 1.6 1.9L21 18.4a2 2 0 0 1-2 1.6H3.2Z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 1.8"/>',
  info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5"/><path d="M12 8.2h.01"/>',
  minimize: '<path d="M5 12h14"/>',
  maximize: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.2 4.2"/>',
  download:
    '<path d="M12 3.5v11"/><path d="m7.5 10.5 4.5 4.5 4.5-4.5"/><path d="M4.5 20h15"/>',
  check: '<path d="m4.5 12.5 5 5 10-11"/>',
  "check-circle": '<circle cx="12" cy="12" r="8.5"/><path d="m8 12.2 2.7 2.7 5.3-6"/>',
  trash:
    '<path d="M4 7h16"/><path d="M9 7V4.8h6V7"/><path d="m6.2 7 .9 12.2A1.8 1.8 0 0 0 8.9 21h6.2a1.8 1.8 0 0 0 1.8-1.8L17.8 7"/><path d="M10 11v6M14 11v6"/>',
  file:
    '<path d="M13.5 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5L13.5 3Z"/><path d="M13.5 3v5.5H19"/>',
  image:
    '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="m5 17 4.5-4.5 3 3 2.5-2.5 4 4"/>',
  video:
    '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="m10.5 9.2 4.5 2.8-4.5 2.8V9.2Z"/>',
  music:
    '<path d="M9 18V6.5l9-2v11"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="15.5" cy="15.5" r="2.5"/>',
  code: '<path d="m8 8-4 4 4 4"/><path d="m16 8 4 4-4 4"/><path d="m13.5 5-3 14"/>',
  doc:
    '<path d="M13.5 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5L13.5 3Z"/><path d="M13.5 3v5.5H19"/><path d="M8.5 13h7M8.5 16.5h5"/>',
  archive:
    '<rect x="3.5" y="4" width="17" height="5" rx="1.4"/><path d="M5 9v9.2A1.8 1.8 0 0 0 6.8 20h10.4a1.8 1.8 0 0 0 1.8-1.8V9"/><path d="M10 13h4"/>',
  lock:
    '<rect x="4.5" y="10" width="15" height="10" rx="2.2"/><path d="M8 10V7.5a4 4 0 0 1 8 0V10"/><path d="M12 14v2.5"/>',
  eye:
    '<path d="M2.8 12S6 5.8 12 5.8 21.2 12 21.2 12 18 18.2 12 18.2 2.8 12 2.8 12Z"/><circle cx="12" cy="12" r="2.8"/>',
  "eye-off":
    '<path d="m3 3 18 18"/><path d="M10.6 6.1A9.9 9.9 0 0 1 12 6c6 0 9.2 6 9.2 6a16 16 0 0 1-3 3.7"/><path d="M6.2 6.9A16 16 0 0 0 2.8 12S6 18 12 18a9.6 9.6 0 0 0 3.3-.6"/><path d="M9.9 9.9a3 3 0 0 0 4.2 4.2"/>',
  "chevron-down": '<path d="m6 9.5 6 6 6-6"/>',
  "arrow-up": '<path d="M12 19V5"/><path d="m6 11 6-6 6 6"/>',
  "arrow-down": '<path d="M12 5v14"/><path d="m6 13 6 6 6-6"/>',
  "arrow-right": '<path d="M5 12h14"/><path d="m13 6 6 6-6 6"/>',
  alert:
    '<path d="M12 4 2.8 20h18.4L12 4Z"/><path d="M12 9.5v4.5"/><path d="M12 17.2h.01"/>',
  refresh: '<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 4v4.5h-4.5"/>',
  external:
    '<path d="M14 4h6v6"/><path d="M20 4 10.5 13.5"/><path d="M19 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 4 18.5v-12A1.5 1.5 0 0 1 5.5 5H10"/>',
  keyboard:
    '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 9.5h.01M9.5 9.5h.01M13 9.5h.01M16.5 9.5h.01M6 12.8h.01M9.5 12.8h.01M13 12.8h.01M16.5 12.8h.01M7.5 15.8h9"/>',
  shield:
    '<path d="M12 3.2 19 6v5.4c0 4.5-3 7.7-7 9.4-4-1.7-7-4.9-7-9.4V6l7-2.8Z"/>',
  box:
    '<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z"/><path d="m4 7.5 8 4.5 8-4.5"/><path d="M12 12v9"/>',
  stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/>',
};

export function icon(name: string, size = 16, cls = ""): string {
  const body = paths[name] ?? paths.file;
  return `<svg class="ico${cls ? ` ${cls}` : ""}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

const kindMap: Record<FileKind, string> = {
  folder: "folder",
  image: "image",
  video: "video",
  audio: "music",
  code: "code",
  doc: "doc",
  archive: "archive",
  file: "file",
};

export function kindIcon(kind: FileKind, size = 16): string {
  return icon(kindMap[kind], size);
}
