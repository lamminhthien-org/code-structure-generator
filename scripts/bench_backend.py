#!/usr/bin/env python3
"""
Backend Performance Benchmark for Code Structure Generator (csg).
Generates realistic synthetic TypeScript + Rust repositories of varying sizes
and measures wall time, CPU time, and peak RSS memory across thread counts
(simulating 2-core 2017-2018 Intel MacBook Air, 4-core 2018-2019 Windows, and modern M4).
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def generate_synthetic_repo(root: Path, total_files: int, ts_ratio: float = 0.75) -> dict:
    """Generate a realistic mixed TS + Rust monorepo."""
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True)

    ts_count = int(total_files * ts_ratio)
    rs_count = total_files - ts_count

    # Create tsconfig.json at root
    (root / "tsconfig.json").write_text(
        '{\n  "compilerOptions": {\n    "target": "ES2020",\n    "module": "ESNext",\n    "strict": true\n  }\n}\n'
    )

    # Create TS packages (modules of ~25 files each)
    ts_modules = max(1, (ts_count + 24) // 25)
    ts_files_created = 0
    for m in range(ts_modules):
        mod_dir = root / "packages" / f"mod_{m:03d}" / "src"
        mod_dir.mkdir(parents=True, exist_ok=True)
        files_in_mod = min(25, ts_count - ts_files_created)
        for i in range(files_in_mod):
            is_test = (i % 10 == 9) and i > 0
            if is_test:
                prev = f"file_{i-1:03d}"
                content = (
                    f"import {{ compute_{m}_{i-1}, Service_{m}_{i-1} }} from './{prev}';\n\n"
                    f"describe('Service_{m}_{i-1}', () => {{\n"
                    f"  it('should compute valid result for module {m}', () => {{\n"
                    f"    const svc = new Service_{m}_{i-1}();\n"
                    f"    const res = compute_{m}_{i-1}(42);\n"
                    f"    if (res < 0 || !svc.run(res)) throw new Error('fail');\n"
                    f"  }});\n"
                    f"}});\n"
                )
                (mod_dir / f"file_{i:03d}.test.ts").write_text(content)
            else:
                imports = []
                calls = []
                # Local module imports
                if i > 0:
                    imports.append(f"import {{ compute_{m}_{i-1}, helper_{m}_{i-1} }} from './file_{i-1:03d}';")
                    calls.append(f"  const a = compute_{m}_{i-1}(x) + helper_{m}_{i-1}(x);")
                if i > 1:
                    imports.append(f"import {{ Service_{m}_{i-2} }} from './file_{i-2:03d}';")
                    calls.append(f"  const s = new Service_{m}_{i-2}();")
                    calls.append(f"  const b = s.run(x);")
                # Cross-module import
                if m > 0:
                    imports.append(f"import {{ compute_{m-1}_0 }} from '../../mod_{m-1:03d}/src/file_000';")
                    calls.append(f"  const c = compute_{m-1}_0(x);")

                body_calls = "\n".join(calls) if calls else "  const a = x * 2;"
                ret_expr = "a + (typeof b === 'number' ? b : 0) + (typeof c === 'number' ? c : 0)" if len(calls) >= 3 else ("a" if calls else "a")

                content = (
                    "\n".join(imports)
                    + "\n\n"
                    + f"export interface Config_{m}_{i} {{\n  id: number;\n  name: string;\n}}\n\n"
                    + f"export function helper_{m}_{i}(v: number): number {{\n  return v + {i + 1};\n}}\n\n"
                    + f"export function compute_{m}_{i}(x: number): number {{\n"
                    + f"{body_calls}\n"
                    + f"  return {ret_expr} + helper_{m}_{i}(x);\n"
                    + f"}}\n\n"
                    + f"export class Service_{m}_{i} {{\n"
                    + f"  run(input: number): number {{\n"
                    + f"    return compute_{m}_{i}(input) + helper_{m}_{i}(input);\n"
                    + f"  }}\n"
                    + f"}}\n"
                )
                (mod_dir / f"file_{i:03d}.ts").write_text(content)
            ts_files_created += 1

    # Create Rust workspace with multiple crates (~25 files per crate)
    rs_crates = max(1, (rs_count + 24) // 25) if rs_count > 0 else 0
    if rs_crates > 0:
        members = [f'"crates/crate_{c:03d}"' for c in range(rs_crates)]
        (root / "Cargo.toml").write_text(
            "[workspace]\nresolver = \"2\"\nmembers = [\n  " + ",\n  ".join(members) + "\n]\n"
        )
        rs_files_created = 0
        for c in range(rs_crates):
            crate_dir = root / "crates" / f"crate_{c:03d}"
            src_dir = crate_dir / "src"
            src_dir.mkdir(parents=True, exist_ok=True)
            (crate_dir / "Cargo.toml").write_text(
                f'[package]\nname = "crate_{c:03d}"\nversion = "0.1.0"\nedition = "2021"\n'
            )
            files_in_crate = min(25, rs_count - rs_files_created)
            mod_decls = []
            for i in range(files_in_crate - 1):
                mod_name = f"mod_{i:03d}"
                mod_decls.append(f"pub mod {mod_name};")
                use_line = f"use crate::mod_{i-1:03d}::compute_{c}_{i-1};\n" if i > 0 else ""
                call_line = f"    let prev = compute_{c}_{i-1}(x);\n    prev + helper_{c}_{i}(x)" if i > 0 else f"    helper_{c}_{i}(x)"
                (src_dir / f"{mod_name}.rs").write_text(
                    f"{use_line}\n"
                    f"pub struct Handler_{c}_{i} {{ pub id: usize }}\n\n"
                    f"pub fn helper_{c}_{i}(v: usize) -> usize {{ v.saturating_add({i + 1}) }}\n\n"
                    f"pub fn compute_{c}_{i}(x: usize) -> usize {{\n{call_line}\n}}\n\n"
                    f"impl Handler_{c}_{i} {{\n"
                    f"    pub fn execute(&self, v: usize) -> usize {{ compute_{c}_{i}(v + self.id) }}\n"
                    f"}}\n"
                )
            (src_dir / "lib.rs").write_text("\n".join(mod_decls) + "\npub fn crate_entry() -> usize { 1 }\n")
            rs_files_created += files_in_crate

    return {"ts_files": ts_files_created, "rs_files": rs_count, "total": total_files}


def run_timed(cmd: list[str], env_overrides: dict[str, str]) -> dict:
    """Run command under /usr/bin/time -l on macOS to capture exact wall time & peak RSS."""
    env = os.environ.copy()
    env.update(env_overrides)

    t0 = time.perf_counter()
    proc = subprocess.run(
        ["/usr/bin/time", "-l"] + cmd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    wall = time.perf_counter() - t0

    if proc.returncode != 0:
        print(f"ERROR running {' '.join(cmd)}: {proc.stderr}", file=sys.stderr)
        return {"wall_s": wall, "peak_rss_mb": -1.0, "user_s": -1.0, "sys_s": -1.0, "ok": False}

    # Parse /usr/bin/time -l output from stderr
    rss_match = re.search(r"(\d+)\s+maximum resident set size", proc.stderr)
    peak_rss_mb = int(rss_match.group(1)) / (1024 * 1024) if rss_match else -1.0

    time_match = re.search(r"([\d.]+)\s+real\s+([\d.]+)\s+user\s+([\d.]+)\s+sys", proc.stderr)
    user_s = float(time_match.group(2)) if time_match else -1.0
    sys_s = float(time_match.group(3)) if time_match else -1.0

    return {
        "wall_s": wall,
        "user_s": user_s,
        "sys_s": sys_s,
        "peak_rss_mb": peak_rss_mb,
        "ok": True,
    }


def main():
    parser = argparse.ArgumentParser(description="Benchmark csg backend performance")
    parser.add_argument(
        "--bin",
        default="target/release/csg",
        help="Path to release csg binary",
    )
    parser.add_argument(
        "--sizes",
        nargs="+",
        type=int,
        default=[200, 1000, 3000],
        help="Repo file counts to benchmark",
    )
    args = parser.parse_args()

    bin_path = Path(args.bin).resolve()
    if not bin_path.exists():
        print(f"Binary not found at {bin_path}. Run `cargo build --release --bin csg` first.", file=sys.stderr)
        sys.exit(1)

    tmp_base = Path(tempfile.mkdtemp(prefix="csg-bench-"))
    print(f"Using binary: {bin_path}")
    print(f"Temp workspace: {tmp_base}\n")

    try:
        print(f"{'Files':>6} | {'Mode':<14} | {'Threads':>7} | {'Wall (s)':>8} | {'User (s)':>8} | {'Sys (s)':>7} | {'Peak RSS (MB)':>13}")
        print("-" * 82)

        for size in args.sizes:
            repo_dir = tmp_base / f"repo_{size}"
            generate_synthetic_repo(repo_dir, size)

            # 1. Scan only (--no-save) across thread counts
            for threads in [10, 4, 2]:
                res = run_timed(
                    [str(bin_path), "scan", str(repo_dir), "--no-save"],
                    {"RAYON_NUM_THREADS": str(threads)},
                )
                print(
                    f"{size:>6} | {'scan-only':<14} | {threads:>7} | {res['wall_s']:>8.3f} | "
                    f"{res['user_s']:>8.3f} | {res['sys_s']:>7.3f} | {res['peak_rss_mb']:>13.1f}"
                )

            # 2. Full scan + export (knowledge pack + architecture + business rules + graph.json)
            for threads in [10, 2]:
                # Clean sibling output dir before each run
                out_dir = tmp_base / f"repo_{size}-code-structure-analyze"
                if out_dir.exists():
                    shutil.rmtree(out_dir)
                res = run_timed(
                    [str(bin_path), "scan", str(repo_dir)],
                    {"RAYON_NUM_THREADS": str(threads)},
                )
                print(
                    f"{size:>6} | {'scan+export':<14} | {threads:>7} | {res['wall_s']:>8.3f} | "
                    f"{res['user_s']:>8.3f} | {res['sys_s']:>7.3f} | {res['peak_rss_mb']:>13.1f}"
                )
            print("-" * 82)
    finally:
        shutil.rmtree(tmp_base, ignore_errors=True)


if __name__ == "__main__":
    main()
