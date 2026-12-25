#!/usr/bin/env python3
"""End-to-end capture for OVM Desktop (Rune).

Runs the debug binary headlessly — Rune's ``--snap`` renders the view tree
offscreen to PNG at a virtual timestamp, so no window, no Screen Recording
permission, and no real display are needed. OVM_MOCK=1 renders canned tool
data (see src/data.rs). Theme is forced with RUNE_THEME=light|dark.

    python3 e2e/capture.py

Output: e2e/screenshots/{light,dark}/NN-name.png
"""

import argparse
import os
import subprocess
import sys
from pathlib import Path

APP_DIR = Path(__file__).resolve().parent.parent
E2E_DIR = Path(__file__).resolve().parent
SHOTS = E2E_DIR / "screenshots"
DEFAULT_BINARY = APP_DIR / "target" / "debug" / "ovm-desktop"

SCENARIOS = [
    ("01-overview", {}),
]

SIZE = "1180x760"  # AppSpec window size (main.rs)
SCALE = "2"
AT = "2"


def run(binary: Path, theme: str, name: str, extra: dict) -> bool:
    env = dict(os.environ)
    env["RUNE_THEME"] = theme
    env["OVM_MOCK"] = "1"
    env.update(extra)
    out = SHOTS / theme / f"{name}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(binary),
        "--snap", str(out),
        "--at", AT,
        "--size", SIZE,
        "--scale", SCALE,
    ]
    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=120)
    if proc.returncode != 0 or not out.exists():
        print(f"FAIL {theme}/{name}: rc={proc.returncode}\n{proc.stderr[-800:]}")
        return False
    print(f"shot {out}")
    return True


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", choices=["light", "dark", "both"], default="both")
    ap.add_argument("--scenario", help="run scenarios whose name starts with this")
    args = ap.parse_args()

    binary = DEFAULT_BINARY
    if not binary.exists():
        sys.exit(f"error: no binary at {binary}; run `cargo build` first")

    themes = ["light", "dark"] if args.theme == "both" else [args.theme]
    results = []
    for theme in themes:
        for name, extra in SCENARIOS:
            if args.scenario and not name.startswith(args.scenario):
                continue
            results.append(run(binary, theme, name, extra))

    ok = all(results)
    print(f"\n{'PASS' if ok else 'FAIL'}: {sum(results)}/{len(results)} scenarios")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
