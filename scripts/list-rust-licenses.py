#!/usr/bin/env python3
"""Lists every Rust crate in Cargo.lock with its declared license, as docs/third-party/rust-dependencies.csv.
Run from the repository root:  python3 scripts/list-rust-licenses.py
Uses `cargo metadata --locked` (all platforms), so Windows-only crates are included.
The CSV shows what each crate *declares*; the license texts themselves ship inside each crate's source."""
import csv, json, subprocess, sys, collections
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--manifest-path", "src-tauri/Cargo.toml"], text=True))
rows = sorted(
    (p["name"], p["version"], p.get("license") or ("(see " + p["license_file"] + ")" if p.get("license_file") else "UNDECLARED"), p.get("repository") or "")
    for p in meta["packages"] if p["name"] != "lunetto")
out = "docs/third-party/rust-dependencies.csv"
with open(out, "w", newline="") as f:
    w = csv.writer(f, lineterminator="\n"); w.writerow(["crate", "version", "declared license", "repository"]); w.writerows(rows)
counts = collections.Counter(r[2] for r in rows)
print(f"{len(rows)} crates written to {out}")
for lic, n in counts.most_common(): print(f"{n:5d}  {lic}")
