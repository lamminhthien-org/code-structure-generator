#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";

function parseArgs(argv) {
  const args = {};
  for (let i = 2; i < argv.length; i += 1) {
    const token = argv[i];
    if (!token.startsWith("--")) continue;
    const key = token.slice(2);
    const value = argv[i + 1];
    if (!value || value.startsWith("--")) {
      throw new Error(`Missing value for --${key}`);
    }
    args[key] = value;
    i += 1;
  }
  return args;
}

function requireArg(args, key) {
  const val = args[key];
  if (!val) {
    throw new Error(`Missing required argument --${key}`);
  }
  return val;
}

function renderCask({ version, assetVersion, tag, repo, macosArm64Sha256, macosAmd64Sha256 }) {
  const releaseTag = tag === `v${version}` ? "v#{version}" : tag;
  const fileVersion = assetVersion === version ? "#{version}" : assetVersion;
  return `cask "code-structure-generator" do
  arch arm: "arm64", intel: "amd64"

  version "${version}"
  sha256 arm:   "${macosArm64Sha256}",
         intel: "${macosAmd64Sha256}"

  url "https://github.com/${repo}/releases/download/${releaseTag}/Code-Structure-Generator_${fileVersion}_macos_#{arch}.dmg"
  name "Code Structure Generator"
  desc "Blazing-fast, deterministic code structure mapper & symbol reference graph"
  homepage "https://github.com/${repo}"

  livecheck do
    url :url
    strategy :github_latest
  end

  app "Code Structure Generator.app"

  zap trash: [
    "~/Library/Application Support/dev.csg.desktop",
    "~/Library/Caches/dev.csg.desktop",
    "~/Library/Preferences/dev.csg.desktop.plist",
    "~/Library/Saved Application State/dev.csg.desktop.savedState",
  ]
end
`;
}

function renderDesktopFormula({ version, assetVersion, tag, repo, linuxAmd64Sha256, linuxArm64Sha256 }) {
  const releaseTag = tag === `v${version}` ? "v#{version}" : tag;
  const fileVersion = assetVersion === version ? "#{version}" : assetVersion;
  return `class CodeStructureGenerator < Formula
  desc "Blazing-fast, deterministic code structure mapper & symbol reference graph"
  homepage "https://github.com/${repo}"
  version "${version}"

  depends_on :linux

  on_linux do
    on_intel do
      url "https://github.com/${repo}/releases/download/${releaseTag}/Code-Structure-Generator_${fileVersion}_linux_amd64.AppImage"
      sha256 "${linuxAmd64Sha256}"
    end

    on_arm do
      url "https://github.com/${repo}/releases/download/${releaseTag}/Code-Structure-Generator_${fileVersion}_linux_arm64.AppImage"
      sha256 "${linuxArm64Sha256}"
    end
  end

  def install
    appimage = Dir["Code-Structure-Generator_*.AppImage"].first
    chmod 0755, appimage
    libexec.install appimage => "code-structure-generator.AppImage"
    (bin/"code-structure-generator").write <<~EOS
      #!/bin/bash
      exec "#{libexec}/code-structure-generator.AppImage" "$@"
    EOS
  end

  def caveats
    <<~EOS
      On macOS, install the desktop app via Cask instead:
        brew install --cask lamminhthien-org/tap/code-structure-generator
    EOS
  end

  test do
    assert_predicate libexec/"code-structure-generator.AppImage", :exist?
    assert_predicate bin/"code-structure-generator", :executable?
  end
end
`;
}

function renderCliFormula({
  version,
  cliAssetVersion,
  tag,
  repo,
  cliMacosArm64Sha256,
  cliMacosAmd64Sha256,
  cliLinuxAmd64Sha256,
  cliLinuxArm64Sha256,
}) {
  const releaseTag = tag === `v${version}` ? "v#{version}" : tag;
  const fileVersion = cliAssetVersion === version ? "#{version}" : cliAssetVersion;
  return `class Csg < Formula
  desc "Blazing-fast, deterministic code structure mapper & symbol reference graph CLI"
  homepage "https://github.com/${repo}"
  version "${version}"

  on_macos do
    on_arm do
      url "https://github.com/${repo}/releases/download/${releaseTag}/csg_${fileVersion}_macos_arm64.tar.gz"
      sha256 "${cliMacosArm64Sha256}"
    end

    on_intel do
      url "https://github.com/${repo}/releases/download/${releaseTag}/csg_${fileVersion}_macos_amd64.tar.gz"
      sha256 "${cliMacosAmd64Sha256}"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/${repo}/releases/download/${releaseTag}/csg_${fileVersion}_linux_amd64.tar.gz"
      sha256 "${cliLinuxAmd64Sha256}"
    end

    on_arm do
      url "https://github.com/${repo}/releases/download/${releaseTag}/csg_${fileVersion}_linux_arm64.tar.gz"
      sha256 "${cliLinuxArm64Sha256}"
    end
  end

  def install
    bin.install "csg"
  end

  test do
    assert_predicate bin/"csg", :executable?
  end
end
`;
}

function main() {
  const args = parseArgs(process.argv);
  const version = requireArg(args, "version").replace(/^v/, "");
  const assetVersion = (args["asset-version"] || version).replace(/^v/, "");
  const cliAssetVersion = (args["cli-asset-version"] || assetVersion).replace(/^v/, "");
  const tag = args.tag || `v${version}`;
  const repo = args.repo || "lamminhthien-org/code-structure-generator";
  const outDir = requireArg(args, "out-dir");

  const macosArm64Sha256 = requireArg(args, "macos-arm64-sha256");
  const macosAmd64Sha256 = requireArg(args, "macos-amd64-sha256");
  const linuxAmd64Sha256 = requireArg(args, "linux-amd64-sha256");
  const linuxArm64Sha256 = requireArg(args, "linux-arm64-sha256");

  const cliMacosArm64Sha256 = requireArg(args, "cli-macos-arm64-sha256");
  const cliMacosAmd64Sha256 = requireArg(args, "cli-macos-amd64-sha256");
  const cliLinuxAmd64Sha256 = requireArg(args, "cli-linux-amd64-sha256");
  const cliLinuxArm64Sha256 = requireArg(args, "cli-linux-arm64-sha256");

  const casksDir = path.join(outDir, "Casks");
  const formulaDir = path.join(outDir, "Formula");
  fs.mkdirSync(casksDir, { recursive: true });
  fs.mkdirSync(formulaDir, { recursive: true });

  const caskPath = path.join(casksDir, "code-structure-generator.rb");
  const desktopFormulaPath = path.join(formulaDir, "code-structure-generator.rb");
  const cliFormulaPath = path.join(formulaDir, "csg.rb");

  fs.writeFileSync(
    caskPath,
    renderCask({ version, assetVersion, tag, repo, macosArm64Sha256, macosAmd64Sha256 }),
    "utf8",
  );
  fs.writeFileSync(
    desktopFormulaPath,
    renderDesktopFormula({ version, assetVersion, tag, repo, linuxAmd64Sha256, linuxArm64Sha256 }),
    "utf8",
  );
  fs.writeFileSync(
    cliFormulaPath,
    renderCliFormula({
      version,
      cliAssetVersion,
      tag,
      repo,
      cliMacosArm64Sha256,
      cliMacosAmd64Sha256,
      cliLinuxAmd64Sha256,
      cliLinuxArm64Sha256,
    }),
    "utf8",
  );

  console.log(`Generated ${caskPath}`);
  console.log(`Generated ${desktopFormulaPath}`);
  console.log(`Generated ${cliFormulaPath}`);
}

main();
