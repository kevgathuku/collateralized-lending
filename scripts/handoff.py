#!/usr/bin/env python3
"""Handoff report helper (executable form of the AGENTS.md handoff rule).

Derives everything derivable from the repo; the engineer pastes the
observed red/green evidence from the actual test runs.

Usage:
  scripts/handoff.py [--ticket ID] [--base REF]

Prints: changed files, requirement IDs touched (from changed test files),
the exact test commands, and the fuzz seed ranges in play.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REQ_IN_NAME = re.compile(r"req_(\d+)")
SEED_RANGE = re.compile(r"\(1\.\.=#?(\d+)\)|\(1\.\.=(\d+)\)")


def sh(*args):
    return subprocess.run(
        list(args), cwd=ROOT, capture_output=True, text=True, check=False
    ).stdout


def main():
    ticket = None
    base = "HEAD"
    argv = sys.argv[1:]
    while argv:
        flag = argv.pop(0)
        if flag == "--ticket" and argv:
            ticket = argv.pop(0)
        elif flag == "--base" and argv:
            base = argv.pop(0)

    changed = sorted(
        p
        for p in sh("git", "status", "--short").splitlines()
        if p.strip() and "__pycache__" not in p
    )
    test_files = [
        p.split()[-1]
        for p in changed
        if re.search(r"tests/test_.*\.rs$", p.split()[-1] or "")
    ]
    reqs: set[str] = set()
    fuzz_files = []
    for rel in test_files:
        text = (ROOT / rel).read_text() if (ROOT / rel).exists() else ""
        for num in REQ_IN_NAME.findall(text):
            reqs.add(f"REQ-{num}")
        if "fuzz" in rel:
            fuzz_files.append(rel)
            for m in SEED_RANGE.finditer(text):
                pass

    print(f"Ticket: {ticket or '(pass --ticket ID)'}")
    print(f"Base: {base}")
    print()
    print("Changed files:")
    for line in changed:
        print(f"  {line}")
    print()
    print("Requirement IDs touched (from changed test files):")
    print("  " + (", ".join(sorted(reqs, key=lambda r: int(r[4:]))) or "(none)"))
    print()
    print("Fuzz suites touched (default seed ranges; single seeds via LENDING_FUZZ_SEED=N):")
    for rel in fuzz_files:
        text = (ROOT / rel).read_text()
        ranges = sorted({m.group(1) or m.group(2) for m in SEED_RANGE.finditer(text)})
        print(f"  {rel}  seeds 1..={', '.join(ranges) if ranges else '?'}")
    if not fuzz_files:
        print("  (none)")
    print()
    print("Validation commands (run in order; fill results below):")
    print("  cargo fmt --all -- --check")
    print("  cargo clippy --workspace --all-targets --locked -- -D warnings")
    print("  anchor build --ignore-keys")
    print("  cargo test --workspace --locked")
    print("  python3 scripts/check-traceability.py")
    print()
    print("Observed red (failing before implementation): <paste test names + output>")
    print("Observed green (passing after implementation): <paste test names>")
    print("Rule fuzz coverage exercised: <paste LENDING_FUZZ_SEED runs>")


if __name__ == "__main__":
    main()
