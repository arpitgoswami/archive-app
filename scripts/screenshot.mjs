import { chromium } from "playwright-core";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(root, "docs", "screenshots");

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({
  viewport: { width: 1180, height: 780 },
  deviceScaleFactor: 2,
});

await page.goto("http://localhost:4173/", { waitUntil: "networkidle" });
await page.evaluate(() => document.fonts.ready);
await page.waitForTimeout(500);

await page.screenshot({ path: path.join(out, "open-archive.png") });

await page.click('[data-action="nav"][data-view="create"]');
await page.waitForTimeout(250);
await page.click('[data-action="add-src-files"]');
await page.waitForTimeout(700);
await page.screenshot({ path: path.join(out, "create-archive.png") });

await page.click('[data-action="nav"][data-view="open"]');
await page.waitForTimeout(200);
await page.click('[data-action="close-archive"]');
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(out, "empty-state.png") });

await page.click('[data-action="modal-about"]');
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(out, "about.png") });

await browser.close();
console.log("screenshots written to", out);
