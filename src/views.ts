import { state, CREATE_FORMATS, FORMAT_EXT, formatIsModifiable, visibleEntries, type Entry } from "./state";
import {
  basename,
  escapeHtml,
  fileKind,
  fmtBytes,
  fmtDate,
  fmtShortDate,
  formatLabel,
  formatTone,
  savedPercent,
} from "./format";
import { icon, kindIcon } from "./icons";

const VIEW_LABEL: Record<string, string> = {
  open: "Open",
  create: "Create",
  recent: "Recent",
};

export function renderShell(): string {
  return `
    <div class="app">
      ${titlebar()}
      <div class="shell-body">
        ${sidebar()}
        <main class="main">${mainView()}</main>
      </div>
      ${statusbar()}
      ${state.modal ? modalView() : ""}
      ${toastsView()}
      ${dragOverlay()}
    </div>
  `;
}

function titlebar(): string {
  const p = state.progress;
  const pct = p ? Math.max(0, Math.min(100, p.percent)) : 0;
  return `
    <header class="titlebar" data-tauri-drag-region>
      <div class="tb-brand" data-tauri-drag-region>
        <span class="tb-mark">${icon("layers", 17)}</span>
        <span class="tb-name">Archive</span>
        <span class="tb-divider"></span>
        <span class="tb-view">${VIEW_LABEL[state.view] ?? ""}</span>
      </div>
      <div class="tb-drag" data-tauri-drag-region></div>
      <div class="tb-actions">
        <button class="winbtn" data-action="win-min" aria-label="Minimize" title="Minimize">${icon("minimize", 12)}</button>
        <button class="winbtn" data-action="win-max" aria-label="Maximize" title="Maximize">${icon("maximize", 11)}</button>
        <button class="winbtn win-close" data-action="win-close" aria-label="Close" title="Close">${icon("close", 12)}</button>
      </div>
      ${p ? `<div class="top-progress"><span style="width:${pct}%"></span></div>` : ""}
    </header>
  `;
}

function sidebar(): string {
  const mac = navigator.userAgent.includes("Mac");
  const nav = (view: string, label: string, ico: string, hint: string) => `
    <button class="nav-item ${state.view === view ? "active" : ""}" data-action="nav" data-view="${view}">
      ${icon(ico, 17)}
      <span class="nav-label">${label}</span>
      ${hint ? `<kbd>${hint}</kbd>` : ""}
    </button>`;

  const formats = ["ZIP", "RAR", "7Z", "TAR", "GZ", "BZ2"];
  return `
    <aside class="sidebar">
      <div class="side-label">Workspace</div>
      <nav class="nav">
        ${nav("open", "Open archive", "folder-open", mac ? "⌘O" : "Ctrl O")}
        ${nav("create", "Create archive", "plus", mac ? "⌘N" : "Ctrl N")}
        ${nav("recent", "Recent", "clock", "")}
      </nav>
      <div class="side-label">Formats</div>
      <div class="fmt-chips">
        ${formats.map((f) => `<span class="mini-chip tone-${f.toLowerCase()}">${f}</span>`).join("")}
      </div>
      <div class="side-note">
        <span class="pulse-dot"></span>
        Native Rust engine
      </div>
      <div class="side-spacer"></div>
      <button class="side-foot" data-action="modal-about">
        ${icon("info", 15)}<span>About & shortcuts</span>
      </button>
      <div class="side-version">v0.1.0 · local only</div>
    </aside>
  `;
}

function mainView(): string {
  if (state.view === "create") return createView();
  if (state.view === "recent") return recentView();
  return openView();
}

/* ------------------------------- open view ------------------------------- */

function openView(): string {
  if (state.archiveLoading) return loadingView();
  return state.archive ? archiveView() : emptyView();
}

function loadingView(): string {
  return `
    <section class="view view-empty">
      <div class="loading-state">
        <span class="spinner"></span>
        <h2>Reading archive</h2>
        <p>Indexing entries and checking the directory…</p>
      </div>
    </section>
  `;
}

function emptyView(): string {
  const recents = state.recent.slice(0, 3);
  return `
    <section class="view view-empty">
      <div class="empty-wrap">
        <div class="dropzone ${state.dragOver ? "over" : ""}">
          <div class="drop-art">${icon("layers", 46)}</div>
          <h1>Open an archive</h1>
          <p>Drop a file anywhere, or choose one from your computer.</p>
          <div class="drop-actions">
            <button class="btn primary lg" data-action="open-file">${icon("folder-open", 16)} Choose archive</button>
            <button class="btn lg" data-action="nav" data-view="create">${icon("plus", 16)} New archive</button>
          </div>
          <div class="drop-formats">ZIP · RAR · 7Z · TAR · TAR.GZ · TAR.BZ2 · GZ · BZ2</div>
        </div>
        ${
          recents.length
            ? `<div class="recent-strip">
                <div class="strip-head"><span>Recent</span><button class="link-btn" data-action="nav" data-view="recent">View all</button></div>
                <div class="strip-grid">
                  ${recents
                    .map(
                      (r) => `
                    <button class="recent-card" data-action="open-recent" data-path="${escapeHtml(r.path)}" title="${escapeHtml(r.path)}">
                      <span class="rc-icon tone-${formatTone(r.format)}">${icon("archive", 18)}</span>
                      <span class="rc-body">
                        <span class="rc-name">${escapeHtml(r.name)}</span>
                        <span class="rc-meta">${formatLabel(r.format)} · ${fmtBytes(r.size)} · ${fmtShortDate(r.at)}</span>
                      </span>
                      ${icon("arrow-right", 14, "rc-arrow")}
                    </button>`,
                    )
                    .join("")}
                </div>
              </div>`
            : ""
        }
        <div class="empty-meta">${icon("shield", 13)} Files never leave your machine</div>
      </div>
    </section>
  `;
}

function archiveView(): string {
  const a = state.archive;
  if (!a) return "";
  const filtered = visibleEntries();
  const canModify = formatIsModifiable(a.format);
  const shown = filtered.length;
  const saved = savedPercent(a.totalSize, a.totalPacked);
  const selectedCount = state.selected.size;

  return `
    <section class="view view-archive">
      <div class="page-head">
        <div class="ph-main">
          <div class="ph-title-row">
            <h1 title="${escapeHtml(a.name)}">${escapeHtml(a.name)}</h1>
            <span class="chip tone-${formatTone(a.format)}">${formatLabel(a.format)}</span>
            ${a.encrypted ? `<span class="chip tone-red">${icon("lock", 10)} encrypted</span>` : ""}
            ${a.solid ? `<span class="chip">solid</span>` : ""}
          </div>
          <div class="ph-sub" title="${escapeHtml(a.path)}">
            ${escapeHtml(a.path)}
            <span class="dot-sep">·</span>${fmtBytes(a.archiveSize)} on disk
          </div>
        </div>
        <div class="ph-actions">
          <button class="btn" data-action="test">${icon("check-circle", 15)} Test</button>
          <button class="btn primary" data-action="extract-open">${icon("download", 15)} Extract</button>
          <button class="icon-btn" data-action="reveal" title="Show in folder" aria-label="Show in folder">${icon("external", 15)}</button>
          <button class="icon-btn" data-action="close-archive" title="Close archive" aria-label="Close archive">${icon("close", 15)}</button>
        </div>
      </div>

      <div class="toolbar">
        <div class="search">
          ${icon("search", 14)}
          <input id="filter" data-field="filter" placeholder="Filter entries…" value="${escapeHtml(state.filter)}" spellcheck="false" autocomplete="off" aria-label="Filter entries" />
          <kbd>/</kbd>
        </div>
        <div class="toolbar-spacer"></div>
        ${selectedCount ? `<span class="sel-count">${selectedCount} selected</span>` : ""}
        ${
          canModify
            ? `<button class="btn ghost" data-action="add-files">${icon("plus", 14)} Add</button>
               <button class="btn ghost danger" data-action="delete-entries" ${selectedCount ? "" : "disabled"}>${icon("trash", 14)} Delete</button>`
            : ""
        }
        <button class="btn ghost" data-action="extract-selected" ${selectedCount ? "" : "disabled"}>Extract selected</button>
      </div>

      ${
        a.comment
          ? `<div class="comment-bar">${icon("info", 13)}<span>${escapeHtml(a.comment)}</span></div>`
          : ""
      }

      <div class="table-card">
        <div class="thead grid-row">
          ${th("Name", "name")}
          ${th("Size", "size", true)}
          ${th("Packed", "packed", true)}
          <span class="th static right">Saved</span>
          ${th("Modified", "modified")}
        </div>
        <div class="tbody" id="tbody">
          ${
            shown
              ? `<div class="vlist" id="vlist"><div class="rows" id="rows"></div></div>`
              : `<div class="table-empty">${icon("search", 26)}<p>No entries match “${escapeHtml(state.filter)}”</p><button class="link-btn" data-action="clear-filter">Clear filter</button></div>`
          }
        </div>
        <div class="table-foot">
          <span>${shown} of ${a.entries.length} entries</span>
          <span class="foot-dot">·</span>
          <span>${a.fileCount} files, ${a.dirCount} folders</span>
          <span class="toolbar-spacer"></span>
          <span>${fmtBytes(a.totalSize)} → ${fmtBytes(a.totalPacked)}</span>
          ${saved !== null ? `<span class="saved-pill">${saved}% smaller</span>` : ""}
        </div>
      </div>
    </section>
  `;
}

function th(label: string, key: string, right = false): string {
  const active = state.sortKey === key;
  return `<button class="th ${right ? "right" : ""} ${active ? "active" : ""}" data-action="sort" data-sort="${key}" aria-label="Sort by ${label}">
    <span>${label}</span>${active ? icon(state.sortDir === 1 ? "arrow-up" : "arrow-down", 11) : ""}
  </button>`;
}

export function entryRow(entry: Entry, selected: boolean, top: number): string {
  const kind = fileKind(entry.name, entry.isDir);
  const saved = entry.isDir ? null : savedPercent(entry.size, entry.packed);
  const name = entry.isDir && !entry.name.endsWith("/") ? `${entry.name}/` : entry.name;
  return `
    <div class="tr grid-row ${selected ? "selected" : ""} ${entry.isDir ? "is-dir" : ""}"
         data-action="row" data-index="${entry.index}" role="row" aria-selected="${selected}"
         style="transform:translateY(${top}px)" title="${escapeHtml(entry.name)}">
      <div class="td name" role="gridcell">
        <span class="ficon kind-${kind}">${kindIcon(kind, 15)}</span>
        <span class="fname">${escapeHtml(name)}</span>
        ${entry.encrypted ? `<span class="row-lock" title="Encrypted">${icon("lock", 11)}</span>` : ""}
      </div>
      <div class="td num" role="gridcell">${entry.isDir ? "—" : fmtBytes(entry.size)}</div>
      <div class="td num muted" role="gridcell">${entry.isDir || !entry.packed ? "—" : fmtBytes(entry.packed)}</div>
      <div class="td num muted" role="gridcell">${saved !== null ? `${saved}%` : "—"}</div>
      <div class="td muted date" role="gridcell">${fmtDate(entry.modified)}</div>
    </div>
  `;
}

/* ------------------------------ create view ------------------------------ */

function createView(): string {
  const c = state.create;
  const stats = c.stats;
  const fmt = CREATE_FORMATS.find((f) => f.id === c.format);
  const rarBlocked = c.format === "rar" && !state.winrar;
  const canEncrypt = c.format === "zip" || c.format === "rar";
  const levelDisabled = c.format === "tar";
  const output = c.output || suggestedName();

  return `
    <section class="view view-scroll">
      <div class="create-wrap">
        <div class="page-head plain">
          <div class="ph-main">
            <h1>Create archive</h1>
            <p class="ph-sub">Bundle files and folders into one clean archive.</p>
          </div>
          <div class="ph-actions">
            <button class="btn ghost" data-action="clear-sources" ${c.sources.length ? "" : "disabled"}>Clear</button>
          </div>
        </div>

        <div class="create-grid">
          <div class="col">
            <div class="card">
              <div class="card-head">
                <h2>Sources <span class="count-badge">${c.sources.length}</span></h2>
                <div class="card-actions">
                  <button class="btn sm" data-action="add-src-files">${icon("file", 13)} Add files</button>
                  <button class="btn sm" data-action="add-src-folder">${icon("folder", 13)} Add folder</button>
                </div>
              </div>
              ${
                c.sources.length
                  ? `<div class="src-list">
                      ${c.sources
                        .map((src, i) => {
                          const isDir = !basename(src).includes(".");
                          return `<div class="src-row">
                            <span class="ficon ${isDir ? "kind-folder" : "kind-file"}">${kindIcon(isDir ? "folder" : "file", 15)}</span>
                            <span class="src-name">${escapeHtml(basename(src))}</span>
                            <span class="src-path" title="${escapeHtml(src)}">${escapeHtml(src)}</span>
                            <button class="icon-btn xs" data-action="remove-src" data-index="${i}" aria-label="Remove ${escapeHtml(basename(src))}">${icon("close", 12)}</button>
                          </div>`;
                        })
                        .join("")}
                    </div>`
                  : `<button class="mini-drop" data-action="add-src-files">
                      <span class="mini-drop-icon">${icon("plus", 20)}</span>
                      <span><strong>Drop files here</strong><small>or click to browse — folders welcome</small></span>
                    </button>`
              }
            </div>

            <div class="card">
              <div class="card-head"><h2>Options</h2></div>
              <div class="opt">
                <div class="opt-row">
                  <label class="field-label" for="create-output">Save as</label>
                  <div class="field-row">
                    <input id="create-output" class="field mono" data-field="output" value="${escapeHtml(output)}" spellcheck="false" autocomplete="off" />
                    <button class="btn" data-action="browse-output">Browse</button>
                  </div>
                </div>

                <div class="opt-row">
                  <span class="field-label">Format</span>
                  <div class="fmt-grid">
                    ${CREATE_FORMATS.map((f) => {
                      const disabled = f.id === "rar" && !state.winrar;
                      return `<button class="fmt-card ${c.format === f.id ? "selected" : ""} ${disabled ? "disabled" : ""}"
                        data-action="set-format" data-format="${f.id}" ${disabled ? "disabled" : ""}>
                        <span class="fmt-badge tone-${f.color}">${f.label}</span>
                        <span class="fmt-note">${disabled ? "WinRAR not found" : f.note}</span>
                        ${c.format === f.id ? `<span class="fmt-check">${icon("check", 11)}</span>` : ""}
                      </button>`;
                    }).join("")}
                  </div>
                </div>

                <div class="opt-row">
                  <div class="field-label-row">
                    <label class="field-label" for="level">Compression</label>
                    <span class="level-pill">${levelName(c.level)}</span>
                  </div>
                  <input id="level" class="slider" type="range" min="0" max="9" step="1" value="${c.level}"
                    style="--fill:${(c.level / 9) * 100}%"
                    data-field="level" ${levelDisabled ? "disabled" : ""} aria-label="Compression level" />
                  <div class="slider-scale"><span>Store</span><span>Fast</span><span>Balanced</span><span>Maximum</span></div>
                </div>

                <div class="opt-row">
                  <div class="field-label-row">
                    <span class="field-label">Encryption</span>
                    ${canEncrypt ? "" : `<span class="hint">Not available for ${formatLabel(c.format)}</span>`}
                  </div>
                  <div class="field-row ${canEncrypt ? "" : "disabled"}">
                    <span class="field-icon">${icon("lock", 14)}</span>
                    <input id="create-password" class="field with-icon" type="${c.showPassword ? "text" : "password"}"
                      data-field="password" value="${escapeHtml(c.password)}" placeholder="Optional password"
                      autocomplete="new-password" ${canEncrypt ? "" : "disabled"} />
                    <button class="icon-btn field-btn" data-action="toggle-password" aria-label="Show password" ${canEncrypt ? "" : "disabled"}>
                      ${icon(c.showPassword ? "eye-off" : "eye", 15)}
                    </button>
                  </div>
                  ${c.format === "7z" ? `<p class="field-help">${icon("info", 12)} The 7z writer creates unencrypted archives; extraction supports passwords.</p>` : ""}
                </div>
              </div>
            </div>
          </div>

          <aside class="col">
            <div class="card summary">
              <div class="card-head"><h2>Summary</h2><span class="chip tone-${fmt?.color ?? "slate"}">${fmt?.label ?? ""}</span></div>
              <div class="summary-list">
                <div><span>Format</span><strong>${formatLabel(c.format)}</strong></div>
                <div><span>Files</span><strong>${stats ? stats.files : "—"}</strong></div>
                <div><span>Folders</span><strong>${stats ? stats.dirs : "—"}</strong></div>
                <div><span>Source size</span><strong>${stats ? fmtBytes(stats.bytes) : "—"}</strong></div>
                <div><span>Compression</span><strong>${levelDisabled ? "None" : levelName(c.level)}</strong></div>
                <div><span>Encryption</span><strong>${c.password && canEncrypt ? "AES-256" : "Off"}</strong></div>
              </div>
              ${c.inspecting ? `<div class="summary-loading"><span></span>Scanning sources…</div>` : ""}
              ${rarBlocked ? `<div class="callout warn">${icon("alert", 14)} WinRAR was not found. Install WinRAR to create RAR archives, or pick another format.</div>` : ""}
              <button class="btn primary block lg" data-action="create-run" ${!c.sources.length || !output || rarBlocked ? "disabled" : ""}>
                ${icon("archive", 16)} Create archive
              </button>
              <p class="summary-foot">${icon("shield", 12)} Written locally. Nothing uploaded.</p>
            </div>

            <div class="card tips">
              <div class="card-head"><h2>Good to know</h2></div>
              <ul class="tip-list">
                <li><span class="tip-dot"></span>ZIP uses Deflate and optional AES-256 encryption.</li>
                <li><span class="tip-dot"></span>7Z gives the best ratio with solid LZMA2 compression.</li>
                <li><span class="tip-dot"></span>RAR creation is delegated to your installed WinRAR.</li>
                <li><span class="tip-dot"></span>GZ and BZ2 are single-file formats; use TAR.GZ for trees.</li>
              </ul>
            </div>
          </aside>
        </div>
      </div>
    </section>
  `;
}

function levelName(level: number): string {
  if (level === 0) return "Store";
  if (level <= 3) return "Fast";
  if (level <= 6) return "Balanced";
  if (level <= 8) return "Strong";
  return "Maximum";
}

function suggestedName(): string {
  const first = state.create.sources[0];
  if (!first) return `archive${FORMAT_EXT[state.create.format]}`;
  const base = basename(first);
  const stem = base.includes(".") ? base.slice(0, base.lastIndexOf(".")) : base;
  return `${stem || "archive"}${FORMAT_EXT[state.create.format]}`;
}

/* ------------------------------ recent view ------------------------------ */

function recentView(): string {
  return `
    <section class="view view-scroll">
      <div class="recent-wrap">
        <div class="page-head plain">
          <div class="ph-main">
            <h1>Recent</h1>
            <p class="ph-sub">Archives you opened on this machine.</p>
          </div>
          ${state.recent.length ? `<button class="btn ghost danger" data-action="clear-recent">${icon("trash", 14)} Clear history</button>` : ""}
        </div>
        ${
          state.recent.length
            ? `<div class="recent-table">
                ${state.recent
                  .map(
                    (r) => `
                  <div class="recent-row">
                    <span class="ficon tone-${formatTone(r.format)}">${icon("archive", 16)}</span>
                    <button class="recent-main" data-action="open-recent" data-path="${escapeHtml(r.path)}">
                      <span class="rr-name">${escapeHtml(r.name)}</span>
                      <span class="rr-path" title="${escapeHtml(r.path)}">${escapeHtml(r.path)}</span>
                    </button>
                    <span class="chip tone-${formatTone(r.format)}">${formatLabel(r.format)}</span>
                    <span class="rr-size">${fmtBytes(r.size)}</span>
                    <span class="rr-time">${fmtShortDate(r.at)}</span>
                    <button class="icon-btn xs" data-action="reveal" data-path="${escapeHtml(r.path)}" aria-label="Show in folder">${icon("external", 13)}</button>
                  </div>`,
                  )
                  .join("")}
              </div>`
            : `<div class="blank-state">
                ${icon("clock", 34)}
                <h2>No recent archives</h2>
                <p>Open an archive and it will show up here.</p>
                <button class="btn primary" data-action="open-file">${icon("folder-open", 15)} Open archive</button>
              </div>`
        }
      </div>
    </section>
  `;
}

/* ------------------------------- statusbar ------------------------------- */

function statusbar(): string {
  const p = state.progress;
  if (p) {
    const label = p.op === "create" ? "Creating" : p.op === "extract" ? "Extracting" : p.op === "test" ? "Testing" : "Working";
    return `
      <footer class="statusbar progress">
        <span class="sb-op">${label}</span>
        <span class="sb-file" title="${escapeHtml(p.file)}">${escapeHtml(p.file || "Preparing…")}</span>
        <span class="sb-bar"><span style="width:${Math.max(2, Math.min(100, p.percent))}%"></span></span>
        <span class="sb-pct">${Math.round(p.percent)}%</span>
        <button class="btn xs ghost" data-action="cancel-op">${icon("stop", 11)} Cancel</button>
      </footer>
    `;
  }

  if (state.view === "create") {
    const c = state.create;
    return `
      <footer class="statusbar">
        <span class="sb-format tone-${formatTone(c.format)}">${formatLabel(c.format)}</span>
        <span class="sb-path">${escapeHtml(c.output || "No output selected")}</span>
        <span class="toolbar-spacer"></span>
        <span class="sb-meta">${c.sources.length} ${c.sources.length === 1 ? "source" : "sources"}</span>
        <span class="sb-sep"></span>
        <span class="sb-meta">Create mode</span>
      </footer>
    `;
  }

  if (state.view === "recent") {
    return `
      <footer class="statusbar">
        <span class="sb-format">History</span>
        <span class="sb-path">${state.recent.length} recent ${state.recent.length === 1 ? "archive" : "archives"}</span>
        <span class="toolbar-spacer"></span>
        <span class="sb-meta">Stored locally</span>
      </footer>
    `;
  }

  const a = state.archive;
  return `
    <footer class="statusbar">
      <span class="sb-format ${a ? `tone-${formatTone(a.format)}` : ""}">${a ? formatLabel(a.format) : "Ready"}</span>
      <span class="sb-path" title="${a ? escapeHtml(a.path) : ""}">${a ? escapeHtml(a.path) : "No archive open"}</span>
      <span class="toolbar-spacer"></span>
      ${a ? `<span class="sb-meta">${a.fileCount} files · ${a.dirCount} folders</span><span class="sb-sep"></span><span class="sb-meta">${fmtBytes(a.totalSize)}</span>` : `<span class="sb-meta">ZIP · RAR · 7Z · TAR · GZ · BZ2</span>`}
    </footer>
  `;
}

/* --------------------------------- modals -------------------------------- */

function modalView(): string {
  const m = state.modal;
  if (!m) return "";
  if (m.kind === "extract") return extractModal(m);
  if (m.kind === "password") return passwordModal(m);
  if (m.kind === "confirm") return confirmModal(m);
  if (m.kind === "about") return aboutModal();
  return "";
}

function modalShell(inner: string, cls = ""): string {
  return `<div class="modal-backdrop" data-modal-backdrop><div class="modal ${cls}" role="dialog" aria-modal="true">${inner}</div></div>`;
}

function extractModal(m: Extract<NonNullable<typeof state.modal>, { kind: "extract" }>): string {
  const a = state.archive;
  if (!a) return "";
  const selectedCount = state.selected.size;
  return modalShell(`
    <div class="modal-head">
      <div class="modal-icon">${icon("download", 18)}</div>
      <div class="modal-title"><h2>Extract archive</h2><p>${escapeHtml(a.name)}</p></div>
      <button class="icon-btn" data-action="modal-close" aria-label="Close">${icon("close", 14)}</button>
    </div>
    <div class="modal-body">
      <label class="field-label" for="extract-dest">Destination</label>
      <div class="field-row">
        <input id="extract-dest" class="field mono" value="${escapeHtml(m.dest)}" spellcheck="false" autocomplete="off" />
        <button class="btn" data-action="browse-dest">Browse</button>
      </div>
      <label class="field-label">Scope</label>
      <div class="seg">
        <button class="seg-item ${m.scope === "all" ? "selected" : ""}" data-action="extract-scope" data-scope="all">All entries</button>
        <button class="seg-item ${m.scope === "selected" ? "selected" : ""}" data-action="extract-scope" data-scope="selected" ${selectedCount ? "" : "disabled"}>Selected (${selectedCount})</button>
      </div>
      <label class="check">
        <input type="checkbox" id="extract-overwrite" ${m.overwrite ? "checked" : ""} />
        <span class="box">${icon("check", 10)}</span>
        <span>Overwrite existing files</span>
      </label>
      ${
        a.encrypted
          ? `<label class="field-label" for="extract-password">Password</label>
             <div class="field-row">
               <span class="field-icon">${icon("lock", 14)}</span>
               <input id="extract-password" class="field with-icon" type="password" placeholder="Archive password" autocomplete="off" />
             </div>`
          : ""
      }
      ${m.error ? `<div class="callout error">${icon("alert", 14)} ${escapeHtml(m.error)}</div>` : ""}
    </div>
    <div class="modal-foot">
      <button class="btn ghost" data-action="modal-close" ${m.running ? "disabled" : ""}>Cancel</button>
      <button class="btn primary" data-action="extract-run" ${m.running ? "disabled" : ""}>
        ${m.running ? "Extracting…" : `${icon("download", 14)} Extract`}
      </button>
    </div>
  `);
}

function passwordModal(m: Extract<NonNullable<typeof state.modal>, { kind: "password" }>): string {
  return modalShell(`
    <div class="modal-head">
      <div class="modal-icon">${icon("lock", 18)}</div>
      <div class="modal-title"><h2>Password required</h2><p>${escapeHtml(basename(m.path))}</p></div>
      <button class="icon-btn" data-action="modal-close" aria-label="Close">${icon("close", 14)}</button>
    </div>
    <div class="modal-body">
      <p class="modal-copy">This archive is encrypted. Enter the password to read its contents.</p>
      <label class="field-label" for="modal-password">Password</label>
      <div class="field-row">
        <span class="field-icon">${icon("lock", 14)}</span>
        <input id="modal-password" class="field with-icon" type="password" placeholder="Archive password" autocomplete="off" autofocus />
      </div>
      ${m.error ? `<div class="callout error">${icon("alert", 14)} ${escapeHtml(m.error)}</div>` : ""}
    </div>
    <div class="modal-foot">
      <button class="btn ghost" data-action="modal-close">Cancel</button>
      <button class="btn primary" data-action="password-run">${icon("lock", 14)} Unlock</button>
    </div>
  `, "modal-sm");
}

function confirmModal(m: Extract<NonNullable<typeof state.modal>, { kind: "confirm" }>): string {
  return modalShell(`
    <div class="modal-head">
      <div class="modal-icon ${m.danger ? "danger" : ""}">${icon(m.danger ? "trash" : "info", 18)}</div>
      <div class="modal-title"><h2>${escapeHtml(m.title)}</h2></div>
      <button class="icon-btn" data-action="modal-close" aria-label="Close">${icon("close", 14)}</button>
    </div>
    <div class="modal-body"><p class="modal-copy">${escapeHtml(m.body)}</p></div>
    <div class="modal-foot">
      <button class="btn ghost" data-action="modal-close">Cancel</button>
      <button class="btn ${m.danger ? "danger-solid" : "primary"}" data-action="confirm-run">${escapeHtml(m.confirmLabel)}</button>
    </div>
  `, "modal-sm");
}

function aboutModal(): string {
  const rows: [string, string, string][] = [
    ["ZIP", "Full", "Full · AES-256"],
    ["RAR", "Full", state.winrar ? "Via WinRAR" : "Needs WinRAR"],
    ["7Z", "Full", "Full · no password"],
    ["TAR", "Full", "Full"],
    ["TAR.GZ", "Full", "Full"],
    ["TAR.BZ2", "Full", "Full"],
    ["GZ / BZ2", "Full", "Single file"],
  ];
  return modalShell(`
    <div class="about-hero">
      <div class="about-mark">${icon("layers", 34)}</div>
      <div>
        <h2>Archive <span class="about-ver">0.1.0</span></h2>
        <p>A fast, minimal archive manager built with Rust and Tauri.</p>
      </div>
    </div>
    <div class="about-section">
      <h3>Format support</h3>
      <div class="matrix">
        <div class="matrix-row head"><span>Format</span><span>Extract</span><span>Create</span></div>
        ${rows.map(([f, x, c]) => `<div class="matrix-row"><span>${f}</span><span class="ok">${x}</span><span class="${c.startsWith("Needs") ? "warn" : "ok"}">${c}</span></div>`).join("")}
      </div>
    </div>
    <div class="about-section">
      <h3>Keyboard</h3>
      <div class="keys">
        <div><kbd>Ctrl</kbd><kbd>O</kbd><span>Open archive</span></div>
        <div><kbd>Ctrl</kbd><kbd>N</kbd><span>Create archive</span></div>
        <div><kbd>Ctrl</kbd><kbd>E</kbd><span>Extract all</span></div>
        <div><kbd>Ctrl</kbd><kbd>A</kbd><span>Select all entries</span></div>
        <div><kbd>/</kbd><span>Filter entries</span></div>
        <div><kbd>Del</kbd><span>Remove selected (ZIP)</span></div>
      </div>
    </div>
    <div class="about-section">
      <h3>Notes</h3>
      <ul class="tip-list">
        <li><span class="tip-dot"></span>RAR is proprietary: reading is native, writing shells out to WinRAR's <code>rar.exe</code>.</li>
        <li><span class="tip-dot"></span>7z passwords are supported when extracting, not when creating.</li>
        <li><span class="tip-dot"></span>Everything runs locally. No accounts, analytics or uploads.</li>
      </ul>
    </div>
    <div class="modal-foot">
      <span class="about-license">MIT licensed · Built by Arpit Goswami</span>
      <button class="btn primary" data-action="modal-close">Done</button>
    </div>
  `, "modal-about");
}

/* --------------------------------- toasts -------------------------------- */

function toastsView(): string {
  if (!state.toasts.length) return "";
  return `<div class="toasts">${state.toasts
    .map(
      (t) => `
      <div class="toast ${t.kind}">
        <span class="toast-icon">${icon(t.kind === "success" ? "check-circle" : t.kind === "error" ? "alert" : "info", 16)}</span>
        <div class="toast-body"><strong>${escapeHtml(t.title)}</strong>${t.detail ? `<span>${escapeHtml(t.detail)}</span>` : ""}</div>
        <button class="icon-btn xs" data-action="dismiss-toast" data-id="${t.id}" aria-label="Dismiss">${icon("close", 11)}</button>
      </div>`,
    )
    .join("")}</div>`;
}

function dragOverlay(): string {
  if (!state.dragOver) return "";
  const target = state.view === "create" ? "Add to sources" : state.archive ? "Add files to archive" : "Open archive";
  return `<div class="drag-overlay"><div class="drag-box">${icon("layers", 36)}<strong>${target}</strong><span>Drop anywhere in the window</span></div></div>`;
}
