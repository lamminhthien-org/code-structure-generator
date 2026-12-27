const REPO = "lamminhthien-org/code-structure-generator";
const TARGETS = [
  { key: "macos_arm64", os: "macos", arch: "arm64", osLabel: "macOS", archLabel: "Apple Silicon (M1–M4 / arm64)" },
  { key: "macos_amd64", os: "macos", arch: "amd64", osLabel: "macOS", archLabel: "Intel (x86_64 / amd64)" },
  { key: "windows_amd64", os: "windows", arch: "amd64", osLabel: "Windows", archLabel: "64-bit Intel / AMD (amd64)" },
  { key: "windows_arm64", os: "windows", arch: "arm64", osLabel: "Windows", archLabel: "ARM64 (Snapdragon)" },
  { key: "linux_amd64", os: "linux", arch: "amd64", osLabel: "Linux", archLabel: "x86_64 (Intel / AMD)" },
  { key: "linux_arm64", os: "linux", arch: "arm64", osLabel: "Linux", archLabel: "ARM64 (aarch64)" },
];

const EXT_PRIORITY = { dmg: 1, exe: 1, msi: 2, AppImage: 1, deb: 2, rpm: 3, "app.tar.gz": 4, "tar.gz": 1, zip: 1 };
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

function formatBytes(bytes) {
  if (!bytes) return "";
  const mb = bytes / (1024 * 1024);
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
}

function formatDate(iso) {
  if (!iso) return "";
  try {
    return new Date(iso).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
  } catch {
    return "";
  }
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
  const cliMatch = name.match(/^csg_([^_]+)_(macos|windows|linux)_(arm64|amd64)\.(tar\.gz|zip)$/);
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

function buildManifestFromApi(rawReleases) {
  const releases = (rawReleases || [])
    .filter((r) => !r.draft && !r.prerelease)
    .sort((a, b) => new Date(b.published_at || b.created_at) - new Date(a.published_at || a.created_at));

  const desktop = {};
  const cli = {};
  let latestDesktopTag = null;
  let latestCliTag = null;
  const summarized = [];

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
      grouped[parsed.kind][parsed.key].push(parsed);
    }

    if (desktopCount > 0 && !latestDesktopTag) latestDesktopTag = tag;
    if (cliCount > 0 && !latestCliTag) latestCliTag = tag;

    for (const target of TARGETS) {
      if (!desktop[target.key] && grouped.desktop[target.key]?.length) {
        desktop[target.key] = {
          ...target,
          tag,
          version,
          publishedAt,
          releaseUrl,
          assets: grouped.desktop[target.key].sort((a, b) => a.priority - b.priority),
        };
      }
      if (!cli[target.key] && grouped.cli[target.key]?.length) {
        cli[target.key] = {
          ...target,
          tag,
          version,
          publishedAt,
          releaseUrl,
          assets: grouped.cli[target.key].sort((a, b) => a.priority - b.priority),
        };
      }
    }

    if (summarized.length < 10) {
      summarized.push({ tag, name: rel.name || tag, publishedAt, url: releaseUrl, desktopCount, cliCount });
    }
  }

  return {
    generatedAt: new Date().toISOString(),
    repo: REPO,
    latestReleaseTag: releases[0]?.tag_name || null,
    latestDesktopTag,
    latestCliTag,
    desktop,
    cli,
    releases: summarized,
  };
}

async function detectPlatform() {
  const ua = navigator.userAgent.toLowerCase();
  let os = "macos";
  if (ua.includes("win")) os = "windows";
  else if (ua.includes("linux") && !ua.includes("android")) os = "linux";
  else if (ua.includes("mac")) os = "macos";

  let arch = os === "macos" ? "arm64" : "amd64";
  try {
    if (navigator.userAgentData?.getHighEntropyValues) {
      const info = await navigator.userAgentData.getHighEntropyValues(["architecture"]);
      if (info.architecture === "arm") arch = "arm64";
      else if (info.architecture === "x86") arch = "amd64";
    } else if (ua.includes("arm64") || ua.includes("aarch64")) {
      arch = "arm64";
    }
  } catch {
    // Fallback to OS default
  }
  return { os, arch, key: `${os}_${arch}` };
}

function renderChipBlock(entry, fallbackLabel) {
  if (!entry || !entry.assets?.length) {
    return `
      <div class="chip-block">
        <div class="chip-head">
          <span class="chip-name">${fallbackLabel}</span>
        </div>
        <div class="empty-note">No CI build available yet for this target.</div>
      </div>
    `;
  }
  const buttons = entry.assets
    .map(
      (a) => `
      <a class="asset-btn" href="${a.downloadUrl}" rel="noopener">
        <span>⬇ ${a.label}</span>
        <span class="asset-meta">${formatBytes(a.size)}</span>
      </a>`
    )
    .join("");

  return `
    <div class="chip-block">
      <div class="chip-head">
        <span class="chip-name">${entry.archLabel}</span>
        <a class="version-badge" href="${entry.releaseUrl}" target="_blank" rel="noopener" title="Published ${formatDate(entry.publishedAt)}">
          ✓ ${entry.tag}
        </a>
      </div>
      <div class="asset-list">${buttons}</div>
    </div>
  `;
}

function renderOsCards(containerId, map) {
  const el = document.getElementById(containerId);
  if (!el) return;
  const groups = [
    { os: "macos", title: "macOS", icon: "", chips: ["macos_arm64", "macos_amd64"] },
    { os: "windows", title: "Windows", icon: "⊞", chips: ["windows_amd64", "windows_arm64"] },
    { os: "linux", title: "Linux", icon: "🐧", chips: ["linux_amd64", "linux_arm64"] },
  ];

  el.innerHTML = groups
    .map((g) => {
      const blocks = g.chips
        .map((key) => {
          const meta = TARGETS.find((t) => t.key === key);
          return renderChipBlock(map?.[key], meta?.archLabel || key);
        })
        .join("");

      return `
        <div class="os-card">
          <div class="os-card-head">
            <div class="os-title"><span>${g.icon}</span><span>${g.title}</span></div>
          </div>
          ${blocks}
        </div>
      `;
    })
    .join("");
}

function renderReleasesTable(releases) {
  const tbody = document.getElementById("releases-tbody");
  if (!tbody || !releases?.length) return;
  tbody.innerHTML = releases
    .map(
      (r) => `
      <tr>
        <td><a href="${r.url}" target="_blank" rel="noopener" style="color: var(--accent); font-weight: 600;">${r.tag}</a></td>
        <td>${formatDate(r.publishedAt)}</td>
        <td class="num">${r.desktopCount}</td>
        <td class="num">${r.cliCount}</td>
        <td class="num"><a class="btn btn-secondary btn-sm" href="${r.url}" target="_blank" rel="noopener">Release Notes ↗</a></td>
      </tr>`
    )
    .join("");
}

async function renderRecommended(manifest) {
  const box = document.getElementById("recommended-box");
  if (!box) return;
  const detected = await detectPlatform();
  const entry = manifest.desktop?.[detected.key] || manifest.desktop?.macos_arm64;
  if (!entry || !entry.assets?.length) {
    box.style.display = "none";
    return;
  }
  const primary = entry.assets[0];
  box.innerHTML = `
    <div>
      <h2>Recommended for your machine: ${entry.osLabel} — ${entry.archLabel}</h2>
      <p>Latest successful CI build <strong>${entry.tag}</strong> · ${primary.label} (${formatBytes(primary.size)})</p>
    </div>
    <a class="btn btn-primary btn-lg" href="${primary.downloadUrl}" rel="noopener">
      ⬇ Download ${entry.tag}
    </a>
  `;
  box.style.display = "flex";
}

function renderSyncStatus(manifest, sourceLabel) {
  const el = document.getElementById("sync-status");
  if (!el) return;
  const desktopVer = manifest.latestDesktopTag || "—";
  const cliVer = manifest.latestCliTag || "—";
  el.textContent = `Desktop ${desktopVer} · CLI ${cliVer} · Synced from GitHub CI (${sourceLabel})`;
}

async function loadManifest() {
  let manifest = null;
  try {
    const res = await fetch("./releases.json", { cache: "no-cache" });
    if (res.ok) {
      manifest = await res.json();
      renderAll(manifest, "CI manifest");
    }
  } catch {
    // Ignore local fetch failure and try live GitHub API
  }

  try {
    const liveRes = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=15`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (liveRes.ok) {
      const liveRaw = await liveRes.json();
      const liveManifest = buildManifestFromApi(liveRaw);
      renderAll(liveManifest, "live GitHub API");
    }
  } catch {
    // Keep CI manifest if offline or rate-limited
  }
}

function renderAll(manifest, sourceLabel) {
  renderSyncStatus(manifest, sourceLabel);
  renderRecommended(manifest);
  renderOsCards("desktop-grid", manifest.desktop);
  renderOsCards("cli-grid", manifest.cli);
  renderReleasesTable(manifest.releases);
}

document.addEventListener("DOMContentLoaded", loadManifest);
