import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, errorText, isPasswordError, IS_TAURI, type CreateSpec, type Progress } from "./api";
import {
  addRecent,
  clearSelection,
  formatIsModifiable,
  isArchivePath,
  loadRecent,
  saveRecent,
  state,
  suggestedOutput,
  toast,
  visibleEntries,
} from "./state";
import { basename, dirname, joinPath, stem } from "./format";
import { mock } from "./mock";
import { entryRow, renderShell } from "./views";

const ROW_H = 44;

let progressFrame = 0;
let rowsFrame = 0;

export function render(): void {
  const root = document.getElementById("app");
  if (!root) return;

  const active = document.activeElement as HTMLInputElement | null;
  const focusId = active?.id || null;
  const selStart = active && "selectionStart" in active ? active.selectionStart : null;
  const selEnd = active && "selectionEnd" in active ? active.selectionEnd : null;
  const tbody = document.getElementById("tbody");
  const scrollTop = tbody?.scrollTop ?? 0;

  root.innerHTML = renderShell();

  const nextBody = document.getElementById("tbody");
  if (nextBody) nextBody.scrollTop = scrollTop;
  updateRows();

  if (focusId) {
    const el = document.getElementById(focusId) as HTMLInputElement | null;
    if (el) {
      el.focus({ preventScroll: true });
      try {
        if (selStart !== null && selEnd !== null && typeof el.setSelectionRange === "function") {
          el.setSelectionRange(selStart, selEnd);
        }
      } catch {
        /* some input types do not support selection ranges */
      }
    }
  } else if (state.modal?.kind === "password") {
    const el = document.getElementById("modal-password") as HTMLInputElement | null;
    el?.focus();
  }
}

function updateRows(): void {
  const tbody = document.getElementById("tbody");
  const vlist = document.getElementById("vlist");
  const rowsEl = document.getElementById("rows");
  if (!tbody || !vlist || !rowsEl) return;

  const rows = visibleEntries();
  vlist.style.height = `${rows.length * ROW_H}px`;
  const viewport = tbody.clientHeight || 600;
  const start = Math.max(0, Math.floor(tbody.scrollTop / ROW_H) - 4);
  const end = Math.min(rows.length, start + Math.ceil(viewport / ROW_H) + 9);

  let html = "";
  for (let i = start; i < end; i++) {
    const entry = rows[i];
    html += entryRow(entry, state.selected.has(entry.index), i * ROW_H);
  }
  rowsEl.innerHTML = html;
}

function scheduleRows(): void {
  if (rowsFrame) return;
  rowsFrame = window.requestAnimationFrame(() => {
    rowsFrame = 0;
    updateRows();
  });
}

/* -------------------------------- actions -------------------------------- */

async function pickAndOpen(): Promise<void> {
  const path = await api.pickArchive();
  if (path) await openArchive(path);
}

async function openArchive(path: string, password?: string): Promise<void> {
  state.view = "open";
  state.archiveLoading = true;
  state.modal = null;
  render();
  try {
    const info = await api.list(path, password);
    state.archive = info;
    state.archiveLoading = false;
    state.filter = "";
    state.sortKey = "name";
    state.sortDir = 1;
    clearSelection();
    addRecent(info);
    render();
  } catch (error) {
    state.archiveLoading = false;
    if (isPasswordError(error) && !password) {
      state.modal = { kind: "password", path, error: undefined };
      render();
      return;
    }
    if (isPasswordError(error) && password) {
      state.modal = { kind: "password", path, error: "That password did not work." };
      render();
      return;
    }
    state.modal = null;
    toast("error", "Could not open archive", errorText(error));
    render();
  }
}

async function refreshArchive(path: string): Promise<void> {
  try {
    const info = await api.list(path);
    state.archive = info;
    clearSelection();
    render();
  } catch (error) {
    toast("error", "Could not refresh archive", errorText(error));
  }
}

function openExtract(scope: "all" | "selected"): void {
  const a = state.archive;
  if (!a) return;
  if (scope === "selected" && !state.selected.size) return;
  const folder = joinPath(dirname(a.path), stem(a.name));
  state.modal = {
    kind: "extract",
    dest: folder,
    scope,
    overwrite: false,
  };
  render();
}

async function runExtract(): Promise<void> {
  const a = state.archive;
  const m = state.modal;
  if (!a || !m || m.kind !== "extract") return;

  const destEl = document.getElementById("extract-dest") as HTMLInputElement | null;
  const overwriteEl = document.getElementById("extract-overwrite") as HTMLInputElement | null;
  const passwordEl = document.getElementById("extract-password") as HTMLInputElement | null;
  const dest = destEl?.value.trim() ?? "";
  if (!dest) {
    m.error = "Choose a destination folder.";
    render();
    return;
  }

  const entries = m.scope === "selected" ? Array.from(state.selected) : null;
  if (m.scope === "selected" && (!entries || !entries.length)) {
    m.error = "Select at least one entry first.";
    render();
    return;
  }

  m.running = true;
  m.error = undefined;
  render();

  try {
    await api.extract(a.path, dest, entries, passwordEl?.value || null, overwriteEl?.checked ?? false);
    state.modal = null;
    const count = entries ? `${entries.length} entries` : `${a.entries.length} entries`;
    toast("success", "Extraction complete", `${count} extracted to ${dest}`);
    addRecent(a);
    render();
  } catch (error) {
    if (state.modal?.kind === "extract") {
      state.modal.running = false;
      state.modal.error = isPasswordError(error)
        ? "Wrong password, or the archive is damaged."
        : errorText(error);
    }
    render();
  }
}

async function runTest(): Promise<void> {
  const a = state.archive;
  if (!a) return;
  toast("info", "Testing archive…", "Verifying every entry. This can take a moment.");
  try {
    const report = await api.test(a.path, null);
    if (report.ok) {
      toast("success", "Archive is healthy", `${report.entries} entries verified`);
    } else {
      toast("error", "Archive has problems", report.errors[0] ?? "One or more entries failed verification.");
    }
  } catch (error) {
    toast("error", "Test failed", isPasswordError(error) ? "This archive is encrypted. Use Extract to verify it with a password." : errorText(error));
  }
}

async function addSources(paths: string[]): Promise<void> {
  if (!paths.length) return;
  const c = state.create;
  c.sources = Array.from(new Set([...c.sources, ...paths]));
  if (!c.outputTouched || !c.output) c.output = suggestedOutput();
  c.inspecting = true;
  render();
  try {
    c.stats = await api.stats(c.sources);
  } catch {
    c.stats = null;
  }
  c.inspecting = false;
  render();
}

async function addFilesToArchive(): Promise<void> {
  const a = state.archive;
  if (!a) return;
  const sources = await api.pickSources("files");
  if (!sources.length) return;
  try {
    const added = await api.add(a.path, sources);
    toast("success", "Files added", `${added} ${added === 1 ? "entry" : "entries"} added to ${a.name}`);
    await refreshArchive(a.path);
  } catch (error) {
    toast("error", "Could not add files", errorText(error));
  }
}

function requestDelete(): void {
  const a = state.archive;
  if (!a || !state.selected.size) return;
  const names = a.entries.filter((e) => state.selected.has(e.index)).map((e) => e.name);
  if (!names.length) return;
  state.modal = {
    kind: "confirm",
    title: `Delete ${names.length} ${names.length === 1 ? "entry" : "entries"}?`,
    body: "The selected entries will be removed from the archive and the file will be rewritten. This cannot be undone.",
    confirmLabel: "Delete entries",
    danger: true,
    action: async () => {
      try {
        await api.remove(a.path, names);
        toast("success", "Entries deleted", `${names.length} removed from ${a.name}`);
        await refreshArchive(a.path);
      } catch (error) {
        toast("error", "Could not delete entries", errorText(error));
      }
    },
  };
  render();
}

async function runCreate(): Promise<void> {
  const c = state.create;
  if (!c.sources.length) {
    toast("error", "Add something first", "Choose files or a folder to archive.");
    return;
  }
  const output = (document.getElementById("create-output") as HTMLInputElement | null)?.value.trim() || c.output;
  if (!output) {
    toast("error", "Choose an output file");
    return;
  }
  const spec: CreateSpec = {
    sources: c.sources,
    output,
    format: c.format,
    level: c.level,
    password: c.password && (c.format === "zip" || c.format === "rar") ? c.password : null,
    overwrite: true,
  };
  try {
    const created = await api.create(spec);
    toast("success", "Archive created", `${basename(created)} · ${spec.format.toUpperCase()}`);
    await openArchive(created);
  } catch (error) {
    toast("error", "Could not create archive", errorText(error));
    render();
  }
}

function setFormat(format: CreateSpec["format"]): void {
  const c = state.create;
  c.format = format;
  if (!c.outputTouched) c.output = suggestedOutput();
  if (format !== "zip" && format !== "rar") c.password = "";
  render();
}

function removeSource(index: number): void {
  const c = state.create;
  c.sources.splice(index, 1);
  if (!c.outputTouched) c.output = suggestedOutput();
  c.stats = null;
  c.inspecting = c.sources.length > 0;
  render();
  if (c.sources.length) {
    void api.stats(c.sources).then((stats) => {
      c.stats = stats;
      c.inspecting = false;
      render();
    }).catch(() => {
      c.inspecting = false;
      render();
    });
  }
}

function submitPassword(): void {
  const m = state.modal;
  if (!m || m.kind !== "password") return;
  const input = document.getElementById("modal-password") as HTMLInputElement | null;
  const password = input?.value ?? "";
  if (!password) {
    m.error = "Enter the archive password.";
    render();
    return;
  }
  void openArchive(m.path, password);
}

function closeModal(): void {
  if (state.modal?.kind === "extract" && state.modal.running) return;
  state.modal = null;
  render();
}

function selectRow(index: number, event: MouseEvent): void {
  if (event.shiftKey && state.lastIndex !== null) {
    const rows = visibleEntries();
    const from = rows.findIndex((e) => e.index === state.lastIndex);
    const to = rows.findIndex((e) => e.index === index);
    if (from >= 0 && to >= 0) {
      const [lo, hi] = from < to ? [from, to] : [to, from];
      for (let i = lo; i <= hi; i++) state.selected.add(rows[i].index);
      render();
      return;
    }
  }
  if (event.ctrlKey || event.metaKey) {
    if (state.selected.has(index)) state.selected.delete(index);
    else state.selected.add(index);
  } else {
    state.selected = new Set([index]);
  }
  state.lastIndex = index;
  render();
}

async function handleDrop(paths: string[]): Promise<void> {
  if (!paths.length) return;
  const archives = paths.filter(isArchivePath);

  if (state.view === "create") {
    await addSources(paths);
    return;
  }

  if (state.archive) {
    if (archives.length) {
      await openArchive(archives[0]);
      return;
    }
    if (formatIsModifiable(state.archive.format)) {
      try {
        const added = await api.add(state.archive.path, paths);
        toast("success", "Files added", `${added} ${added === 1 ? "entry" : "entries"} added`);
        await refreshArchive(state.archive.path);
      } catch (error) {
        toast("error", "Could not add files", errorText(error));
      }
      return;
    }
    toast("error", "Cannot add files here", "Adding entries is only supported for ZIP archives.");
    return;
  }

  if (archives.length) await openArchive(archives[0]);
  else toast("error", "Not an archive", "Drop a ZIP, RAR, 7Z, TAR, GZ or BZ2 file.");
}

/* ------------------------------- listeners ------------------------------- */

function onClick(event: MouseEvent): void {
  const target = event.target as HTMLElement;
  const backdrop = target.closest("[data-modal-backdrop]");
  if (backdrop && target === backdrop) {
    closeModal();
    return;
  }

  const el = target.closest<HTMLElement>("[data-action]");
  if (!el) return;
  const action = el.dataset.action;
  if (!action) return;

  switch (action) {
    case "nav": {
      const view = el.dataset.view as typeof state.view;
      state.view = view;
      state.modal = null;
      render();
      break;
    }
    case "open-file":
      void pickAndOpen();
      break;
    case "open-recent": {
      const path = el.dataset.path;
      if (path) void openArchive(path);
      break;
    }
    case "close-archive":
      state.archive = null;
      state.filter = "";
      clearSelection();
      state.view = "open";
      render();
      break;
    case "reveal": {
      const path = el.dataset.path || state.archive?.path;
      if (path) void api.reveal(path);
      break;
    }
    case "test":
      void runTest();
      break;
    case "extract-open":
      openExtract("all");
      break;
    case "extract-selected":
      openExtract("selected");
      break;
    case "extract-scope": {
      if (state.modal?.kind === "extract") {
        state.modal.scope = el.dataset.scope === "selected" ? "selected" : "all";
        state.modal.error = undefined;
        render();
      }
      break;
    }
    case "browse-dest": {
      if (state.modal?.kind !== "extract") return;
      const current = (document.getElementById("extract-dest") as HTMLInputElement | null)?.value;
      void api.pickDestination(current || state.modal.dest).then((picked) => {
        if (picked && state.modal?.kind === "extract") {
          state.modal.dest = picked;
          render();
        }
      });
      break;
    }
    case "extract-run":
      void runExtract();
      break;
    case "password-run":
      submitPassword();
      break;
    case "add-files":
      void addFilesToArchive();
      break;
    case "delete-entries":
      requestDelete();
      break;
    case "confirm-run": {
      if (state.modal?.kind === "confirm") {
        const run = state.modal.action;
        state.modal = null;
        render();
        void run();
      }
      break;
    }
    case "modal-about":
      state.modal = { kind: "about" };
      render();
      break;
    case "modal-close":
      closeModal();
      break;
    case "add-src-files":
      void api.pickSources("files").then((paths) => addSources(paths));
      break;
    case "add-src-folder":
      void api.pickSources("folder").then((paths) => addSources(paths));
      break;
    case "remove-src": {
      const index = Number(el.dataset.index);
      if (Number.isInteger(index)) removeSource(index);
      break;
    }
    case "clear-sources":
      state.create.sources = [];
      state.create.stats = null;
      state.create.output = "";
      state.create.outputTouched = false;
      render();
      break;
    case "set-format": {
      const format = el.dataset.format as CreateSpec["format"];
      if (format) setFormat(format);
      break;
    }
    case "browse-output": {
      const c = state.create;
      const current = (document.getElementById("create-output") as HTMLInputElement | null)?.value || c.output;
      void api.pickSave(current, c.format).then((picked) => {
        if (picked) {
          c.output = picked;
          c.outputTouched = true;
          render();
        }
      });
      break;
    }
    case "toggle-password":
      state.create.showPassword = !state.create.showPassword;
      render();
      break;
    case "create-run":
      void runCreate();
      break;
    case "sort": {
      const key = el.dataset.sort as typeof state.sortKey;
      if (!key) return;
      if (state.sortKey === key) state.sortDir = state.sortDir === 1 ? -1 : 1;
      else {
        state.sortKey = key;
        state.sortDir = 1;
      }
      render();
      break;
    }
    case "clear-filter":
      state.filter = "";
      render();
      break;
    case "dismiss-toast": {
      const id = Number(el.dataset.id);
      state.toasts = state.toasts.filter((t) => t.id !== id);
      render();
      break;
    }
    case "cancel-op":
      void api.cancel().then(() => toast("info", "Cancelling…", "Stopping the current operation."));
      break;
    case "clear-recent":
      state.recent = [];
      saveRecent();
      toast("success", "History cleared");
      render();
      break;
    case "row": {
      const index = Number(el.dataset.index);
      if (Number.isInteger(index)) selectRow(index, event);
      break;
    }
    case "win-min":
      if (IS_TAURI) void getCurrentWindow().minimize();
      break;
    case "win-max":
      if (IS_TAURI) void getCurrentWindow().toggleMaximize();
      break;
    case "win-close":
      if (IS_TAURI) void getCurrentWindow().close();
      break;
    default:
      break;
  }
}

function onInput(event: Event): void {
  const el = event.target as HTMLInputElement;
  const field = el.dataset.field;
  if (!field) return;
  if (field === "filter") {
    state.filter = el.value;
    render();
  } else if (field === "output") {
    state.create.output = el.value;
    state.create.outputTouched = true;
    render();
  } else if (field === "level") {
    state.create.level = Number(el.value);
    render();
  } else if (field === "password") {
    state.create.password = el.value;
  }
}

function onKeydown(event: KeyboardEvent): void {
  const mod = event.ctrlKey || event.metaKey;
  const typing =
    document.activeElement instanceof HTMLInputElement ||
    document.activeElement instanceof HTMLTextAreaElement;

  if (state.modal?.kind === "password" && event.key === "Enter") {
    event.preventDefault();
    submitPassword();
    return;
  }
  if (state.modal?.kind === "extract" && event.key === "Enter" && !typing) {
    event.preventDefault();
    void runExtract();
    return;
  }
  if (event.key === "Escape") {
    if (state.modal) {
      closeModal();
      return;
    }
    if (state.selected.size) {
      clearSelection();
      render();
    }
    return;
  }
  if (mod && event.key.toLowerCase() === "o") {
    event.preventDefault();
    void pickAndOpen();
    return;
  }
  if (mod && event.key.toLowerCase() === "n") {
    event.preventDefault();
    state.view = "create";
    state.modal = null;
    render();
    return;
  }
  if (mod && event.key.toLowerCase() === "e" && state.archive) {
    event.preventDefault();
    openExtract("all");
    return;
  }
  if (mod && event.key.toLowerCase() === "a" && state.archive && !typing) {
    event.preventDefault();
    state.selected = new Set(visibleEntries().map((e) => e.index));
    render();
    return;
  }
  if (event.key === "Delete" && state.archive && !typing && state.selected.size) {
    if (formatIsModifiable(state.archive.format)) {
      event.preventDefault();
      requestDelete();
    }
    return;
  }
  if (event.key === "/" && state.archive && !typing) {
    event.preventDefault();
    document.getElementById("filter")?.focus();
  }
}

function onProgress(progress: Progress): void {
  state.progress = progress.phase === "done" ? null : progress;
  if (progressFrame) return;
  progressFrame = window.requestAnimationFrame(() => {
    progressFrame = 0;
    render();
  });
}

async function setupDragDrop(): Promise<void> {
  if (!IS_TAURI) return;
  try {
    const webview = getCurrentWebview();
    await webview.onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        if (!state.dragOver) {
          state.dragOver = true;
          render();
        }
        return;
      }
      if (payload.type === "leave") {
        if (state.dragOver) {
          state.dragOver = false;
          render();
        }
        return;
      }
      if (payload.type === "drop") {
        state.dragOver = false;
        void handleDrop(payload.paths);
      }
    });
  } catch {
    /* drag and drop is a progressive enhancement */
  }
}

export function mount(): void {
  loadRecent();
  if (!IS_TAURI) state.archive = mock.demoArchive();

  document.addEventListener("click", onClick);
  document.addEventListener("input", onInput);
  document.addEventListener("keydown", onKeydown);
  document.addEventListener("scroll", (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.id === "tbody") scheduleRows();
  }, true);
  document.addEventListener("archive:toast-expired", () => render());
  window.addEventListener("resize", scheduleRows);

  api.onProgress(onProgress);
  render();
  void setupDragDrop();
  void api.hasWinrar().then((found) => {
    state.winrar = found;
    render();
  });
}
