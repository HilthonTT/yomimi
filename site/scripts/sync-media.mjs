import { cpSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(site, "..");
const out = join(site, "public", "media");

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "brand"), { recursive: true });
mkdirSync(join(out, "screenshots"), { recursive: true });

for (const file of ["mark.svg", "mark-flat.svg", "banner.png", "social-preview.png"]) {
  cpSync(join(repo, "assets", "brand", file), join(out, "brand", file));
}

const shots = join(repo, "docs", "screenshots");
for (const file of readdirSync(shots).filter((f) => f.endsWith(".png") || f.endsWith(".gif"))) {
  cpSync(join(shots, file), join(out, "screenshots", file));
}

console.log(`Media copied to ${out}`);
