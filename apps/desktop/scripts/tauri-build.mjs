#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
const env = { ...process.env };

const tauriBin = process.platform === 'win32' ? 'npx.cmd' : 'npx';
const result = spawnSync(tauriBin, ['tauri', 'build', ...args], {
  stdio: 'inherit',
  env,
});

if (result.status !== 0) {
  process.exit(result.status ?? 1);
}

if (process.platform === 'darwin') {
  const targetIdx = args.indexOf('--target');
  const target = targetIdx !== -1 ? args[targetIdx + 1] : null;
  const profile = args.includes('--debug') ? 'debug' : 'release';
  const appPath = target
    ? path.join('src-tauri', 'target', target, profile, 'bundle', 'macos', 'Code Structure Generator.app')
    : path.join('src-tauri', 'target', profile, 'bundle', 'macos', 'Code Structure Generator.app');

  if (fs.existsSync(appPath)) {
    spawnSync('xattr', ['-cr', appPath], { stdio: 'inherit' });
  }
}
