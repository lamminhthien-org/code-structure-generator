#!/usr/bin/env node
/**
 * Builds the static landing & download site into dist-site/:
 * - Copies website/ HTML, CSS, JS
 * - Reuses existing logo & screenshots from the repo (no duplicate PNGs in git)
 * - Generates dist-site/releases.json from GitHub Releases
 */
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const ROOT = process.cwd();
const OUT_DIR = path.join(ROOT, "dist-site");

fs.rmSync(OUT_DIR, { recursive: true, force: true });
fs.mkdirSync(path.join(OUT_DIR, "assets", "screenshots"), { recursive: true });

for (const file of ["index.html", "download.html", "styles.css", "downloads.js"]) {
  fs.copyFileSync(path.join(ROOT, "website", file), path.join(OUT_DIR, file));
}

fs.copyFileSync(
  path.join(ROOT, "apps", "desktop", "src-tauri", "icons", "icon.png"),
  path.join(OUT_DIR, "assets", "icon.png")
);

const screenshotsDir = path.join(ROOT, "docs", "screenshots");
for (const entry of fs.readdirSync(screenshotsDir)) {
  if (entry.endsWith(".png")) {
    fs.copyFileSync(
      path.join(screenshotsDir, entry),
      path.join(OUT_DIR, "assets", "screenshots", entry)
    );
  }
}

execFileSync(
  process.execPath,
  [path.join(ROOT, "scripts", "generate-releases-manifest.mjs"), "--out", path.join(OUT_DIR, "releases.json")],
  { stdio: "inherit" }
);

console.log(`Built static site into ${OUT_DIR}`);
