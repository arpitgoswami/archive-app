import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const svg = path.join(root, "assets", "app-icon.svg");
const out = path.join(root, "assets", "app-icon.png");

await sharp(svg, { density: 384 })
  .resize(1024, 1024)
  .png({ compressionLevel: 9 })
  .toFile(out);

console.log(`wrote ${path.relative(root, out)}`);
