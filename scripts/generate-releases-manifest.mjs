#!/usr/bin/env node
/**
 * Generates website/releases.json from GitHub Releases so the download page
 * always links to the latest CI-built assets for each OS and chip architecture.
 */
import fs from "node:fs";
import path from "node:path";

const DEFAULT_REPO = "lamminhthien-org/code-structure-generator";
const TARGETS = [
  { key: "macos_arm64", os: "macos", arch: "arm64", osLabel: "macOS", archLabel: "Apple Silicon (M1–M4 / arm64)" },
  { key: "macos_amd64", os: "macos", arch: "amd64", osLabel: "macOS", archLabel: "Intel (x86_64 / amd64)" },
  { key: "windows_amd64", os: "windows", arch: "amd64", osLabel: "Windows", archLabel: "64-bit Intel / AMD (amd64)" },
  { key: "windows_arm64", os: "windows", arch: "arm64", osLabel: "Windows", archLabel: "ARM64 (Snapdragon)" },
  { key: "linux_amd64", os: "linux", arch: "amd64", osLabel: "Linux", archLabel: "x86_64 (Intel / AMD)" },
  { key: "linux_arm64", os: "linux", arch: "arm64", osLabel: "Linux", archLabel: "ARM64 (aarch64)" },
];

const EXT_PRIORITY = {
  dmg: 1,
  exe: 1,
  msi: 2,
  AppImage: 1,
  deb: 2,
  rpm: 3,
  "app.tar.gz": 4,
  "tar.gz": 1,
  zip: 1,
};

const EXT_LABELS = {
  dmg: "macOS Installer (.dmg)",
  "app.tar.gz": "macOS App Archive (.app.tar.gz)",
  exe: "Windows Setup (.exe)",
  msi: "Windows MSI Installer (.msi)",
  AppImage: "Linux AppImage",
  deb: "Debian / Ubuntu (.deb)",
  rpm: "Fedora / RHEL (.rpm)",
  "tar.gz": "CLI Archive (.tar.gz)",
  zip: "CLI Archive (.zip)",
};

function parseArgs(argv) {
  const args = { repo: process.env.GITHUB_REPOSITORY || DEFAULT_REPO, out: "website/releases.json" };
  for (let i = 2; i < argv.length; i++) {
    if (argv[i] === "--repo" && argv[i + 1]) args.repo = argv[++i];
    else if (argv[i] === "--out" && argv[i + 1]) args.out = argv[++i];
  }
  return args;
}

function parseAsset(asset) {
  const name = asset.name || "";
  const desktopMatch = name.match(
    /^Code-Structure-Generator_([^_]+)_(macos|windows|linux)_(arm64|amd64)\.(app\.tar\.gz|dmg|exe|msi|AppImage|deb|rpm)$/
  );
  if (desktopMatch) {
    const [, version, os, arch, ext] = desktopMatch;
    return {
      kind: "desktop",
      version,
      os,
      arch,
      key: `${os}_${arch}`,
      ext,
      label: EXT_LABELS[ext] || ext,
      priority: EXT_PRIORITY[ext] ?? 99,
      name,
      size: asset.size ?? 0,
      downloadUrl: asset.browser_download_url,
    };
  }

  const cliMatch = name.match(
    /^csg_([^_]+)_(macos|windows|linux)_(arm64|amd64)\.(tar\.gz|zip)$/
  );
  if (cliMatch) {
    const [, version, os, arch, ext] = cliMatch;
    return {
      kind: "cli",
      version,
      os,
      arch,
      key: `${os}_${arch}`,
      ext,
      label: EXT_LABELS[ext] || ext,
      priority: EXT_PRIORITY[ext] ?? 99,
      name,
      size: asset.size ?? 0,
      downloadUrl: asset.browser_download_url,
    };
  }

  return null;
}

function buildManifest(repo, rawReleases) {
  const releases = (rawReleases || [])
    .filter((r) => !r.draft && !r.prerelease)
    .sort((a, b) => new Date(b.published_at || b.created_at) - new Date(a.published_at || a.created_at));

  const desktop = {};
  const cli = {};
  let latestDesktopTag = null;
  let latestCliTag = null;

  const summarizedReleases = [];

  for (const rel of releases) {
    const tag = rel.tag_name;
    const version = tag.replace(/^v/, "");
    const publishedAt = rel.published_at || rel.created_at || null;
    const releaseUrl = rel.html_url;

    const grouped = { desktop: {}, cli: {} };
    let desktopCount = 0;
    let cliCount = 0;

    for (const rawAsset of rel.assets || []) {
      const parsed = parseAsset(rawAsset);
      if (!parsed) continue;
      if (parsed.kind === "desktop") desktopCount++;
      else cliCount++;

      if (!grouped[parsed.kind][parsed.key]) grouped[parsed.kind][parsed.key] = [];
      grouped[parsed.kind][parsed.key].push({
        name: parsed.name,
        ext: parsed.ext,
        label: parsed.label,
        size: parsed.size,
        downloadUrl: parsed.downloadUrl,
        priority: parsed.priority,
      });
    }

    if (desktopCount > 0 && !latestDesktopTag) latestDesktopTag = tag;
    if (cliCount > 0 && !latestCliTag) latestCliTag = tag;

    for (const target of TARGETS) {
      if (!desktop[target.key] && grouped.desktop[target.key]?.length) {
        const assets = grouped.desktop[target.key]
          .sort((a, b) => a.priority - b.priority)
          .map(({ priority, ...rest }) => rest);
        desktop[target.key] = {
          ...target,
          tag,
          version,
          publishedAt,
          releaseUrl,
          assets,
        };
      }
      if (!cli[target.key] && grouped.cli[target.key]?.length) {
        const assets = grouped.cli[target.key]
          .sort((a, b) => a.priority - b.priority)
          .map(({ priority, ...rest }) => rest);
        cli[target.key] = {
          ...target,
          tag,
          version,
          publishedAt,
          releaseUrl,
          assets,
        };
      }
    }

    if (summarizedReleases.length < 10) {
      summarizedReleases.push({
        tag,
        name: rel.name || tag,
        publishedAt,
        url: releaseUrl,
        desktopCount,
        cliCount,
      });
    }
  }

  return {
    generatedAt: new Date().toISOString(),
    repo,
    latestReleaseTag: releases[0]?.tag_name || null,
    latestDesktopTag,
    latestCliTag,
    desktop,
    cli,
    releases: summarizedReleases,
  };
}

async function main() {
  const { repo, out } = parseArgs(process.argv);
  const url = `https://api.github.com/repos/${repo}/releases?per_page=20`;
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "csg-website-generator",
  };
  const token = process.env.GITHUB_TOKEN || process.env.GH_TOKEN;
  if (token) headers.Authorization = `Bearer ${token}`;

  const res = await fetch(url, { headers });
  if (!res.ok) {
    throw new Error(`GitHub API request failed (${res.status} ${res.statusText})`);
  }
  const rawReleases = await res.json();
  const manifest = buildManifest(repo, rawReleases);

  const outPath = path.resolve(out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");
  console.log(
    `Wrote ${outPath} (latest=${manifest.latestReleaseTag}, desktop=${manifest.latestDesktopTag}, cli=${manifest.latestCliTag})`
  );
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
