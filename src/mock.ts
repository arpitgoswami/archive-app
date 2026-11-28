import type { ArchiveInfo, Entry, SourceStats } from "./state";

const raw: [string, number, number, string][] = [
  ["brand/", 0, 0, "folder"],
  ["brand/logo-mark.svg", 12_480, 3_120, "2026-10-02T09:14:00Z"],
  ["brand/logo-wordmark.svg", 8_940, 2_480, "2026-10-02T09:14:00Z"],
  ["brand/palette.ase", 4_216, 3_010, "2026-10-03T11:02:00Z"],
  ["brand/type-scale.pdf", 1_284_300, 1_102_440, "2026-10-04T15:40:00Z"],
  ["brand/guidelines.pdf", 8_442_910, 7_911_220, "2026-10-06T10:22:00Z"],
  ["exports/", 0, 0, "folder"],
  ["exports/hero-4k.png", 8_421_377, 7_988_112, "2026-10-11T18:30:00Z"],
  ["exports/hero-2x.jpg", 2_104_882, 1_842_004, "2026-10-11T18:30:00Z"],
  ["exports/og-card.png", 684_220, 601_884, "2026-10-11T18:34:00Z"],
  ["exports/social-square.jpg", 442_119, 388_240, "2026-10-11T18:36:00Z"],
  ["exports/app-icon-1024.png", 212_448, 198_302, "2026-10-12T08:05:00Z"],
  ["exports/press-kit.zip", 14_882_004, 14_201_882, "2026-10-12T09:12:00Z"],
  ["source/", 0, 0, "folder"],
  ["source/tokens.json", 6_112, 1_802, "2026-10-09T13:10:00Z"],
  ["source/theme.css", 18_442, 3_412, "2026-10-09T13:12:00Z"],
  ["source/motion.ts", 12_090, 3_008, "2026-10-10T16:45:00Z"],
  ["source/hero-scene.tsx", 34_882, 8_440, "2026-10-10T17:02:00Z"],
  ["source/README.md", 4_820, 1_760, "2026-10-10T17:30:00Z"],
  ["audio/", 0, 0, "folder"],
  ["audio/brand-theme.mp3", 4_884_220, 4_602_118, "2026-10-08T12:00:00Z"],
  ["audio/ui-clicks.wav", 922_004, 811_442, "2026-10-08T12:06:00Z"],
  ["audio/voiceover-final.wav", 18_442_880, 17_902_112, "2026-10-08T14:20:00Z"],
  ["docs/", 0, 0, "folder"],
  ["docs/handoff-notes.md", 9_440, 2_980, "2026-10-13T10:10:00Z"],
  ["docs/changelog.md", 5_220, 1_910, "2026-10-13T10:12:00Z"],
  ["docs/licensing.txt", 2_104, 902, "2026-10-13T10:12:00Z"],
  ["fonts/", 0, 0, "folder"],
  ["fonts/InterVariable.woff2", 352_240, 351_002, "2026-10-01T09:00:00Z"],
  ["fonts/JetBrainsMono-Regular.woff2", 92_380, 91_440, "2026-10-01T09:00:00Z"],
  ["fonts/JetBrainsMono-Medium.woff2", 94_284, 93_310, "2026-10-01T09:00:00Z"],
  ["preview.mp4", 24_882_004, 24_102_884, "2026-10-12T19:20:00Z"],
  ["archive-manifest.json", 3_882, 1_204, "2026-10-13T11:00:00Z"],
];

function build(path: string): ArchiveInfo {
  const entries: Entry[] = raw.map(([name, size, packed, stamp], index) => {
    const isDir = stamp === "folder";
    return {
      index,
      name,
      isDir,
      size,
      packed: isDir ? 0 : packed,
      modified: isDir ? null : Date.parse(stamp),
      encrypted: false,
      method: isDir ? "Store" : name.endsWith(".mp4") ? "Store" : "Deflate",
    };
  });
  const totalSize = entries.reduce((sum, e) => sum + e.size, 0);
  const totalPacked = entries.reduce((sum, e) => sum + e.packed, 0);
  const name = path.split(/[\\/]/).pop() || "brand-refresh.zip";
  return {
    path,
    name,
    format: "zip",
    entries,
    totalSize,
    totalPacked,
    fileCount: entries.filter((e) => !e.isDir).length,
    dirCount: entries.filter((e) => e.isDir).length,
    encrypted: false,
    comment: "Q3 brand refresh — final handoff. Fonts are licensed for web use only.",
    solid: false,
    archiveSize: totalPacked + 4_210,
  };
}

const DEMO_PATH = "C:\\Users\\Arpit\\Desktop\\brand-refresh.zip";

export const mock = {
  demoPath: DEMO_PATH,
  demoArchive: (): ArchiveInfo => build(DEMO_PATH),

  async list(path: string): Promise<ArchiveInfo> {
    await delay(320);
    return build(path);
  },

  async stats(sources: string[]): Promise<SourceStats> {
    await delay(180);
    return {
      files: sources.length ? 18 + sources.length : 0,
      dirs: sources.length ? 6 : 0,
      bytes: sources.length ? 62_884_220 + sources.length * 1_204_882 : 0,
    };
  },

  async extract(): Promise<void> {
    await delay(900);
  },

  async create(): Promise<void> {
    await delay(1100);
  },

  async test(): Promise<{ entries: number; ok: boolean; errors: string[] }> {
    await delay(700);
    return { entries: 33, ok: true, errors: [] };
  },

  async add(): Promise<number> {
    await delay(600);
    return 1;
  },

  async remove(): Promise<number> {
    await delay(600);
    return 1;
  },

  async tools(): Promise<boolean> {
    return false;
  },
};

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}
