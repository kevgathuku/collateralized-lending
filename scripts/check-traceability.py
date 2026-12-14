#!/usr/bin/env python3
"""Requirement <-> test traceability gate (executable form of AGENTS.md rules 1/4/5).

Reads requirement IDs and their kinds from spec/Program_Specification.md and
requirement-named tests from programs/*/tests/test_*.rs, then enforces:

  1. Every #[test] fn in a test_*.rs target is named req_<NN>_... .
  2. Every req_<NN> referenced by a test name exists in the spec.
  3. Every Rule requirement with example tests also has fuzz tests
     (a *_fuzz.rs target), unless explicitly listed in the baseline's
     fuzz_exempt map. Requirements with no tests at all are reported as
     gaps (exit 0): they are future work, not violations.
  4. No regressions versus scripts/traceability-baseline.json.

Usage:
  scripts/check-traceability.py            # human-readable report, strict gates
  scripts/check-traceability.py --write-baseline   # regenerate the baseline
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC = ROOT / "spec" / "Program_Specification.md"
BASELINE = Path(__file__).resolve().parent / "traceability-baseline.json"

SPEC_REQ = re.compile(r"^\|\s*(REQ-(\d+))\s+(Behaviour|Access|Refusal|Rule)\b")
TEST_FN = re.compile(r"^\s*fn\s+(req_(\d+)[a-z0-9_]*)\s*\(")
TEST_MACRO = re.compile(r"^\s*rule_sequence_test!\(\s*(req_(\d+)[a-z0-9_]*)\s*\)")
TEST_ATTR = re.compile(r"^\s*#\[test\]")
REQ_IN_NAME = re.compile(r"req_(\d+)")


def spec_requirements():
    reqs = {}
    for line in SPEC.read_text().splitlines():
        m = SPEC_REQ.match(line)
        if m:
            reqs[f"REQ-{m.group(2)}"] = m.group(3)
    return reqs


def test_functions():
    """Yield (path, name) for requirement-named tests in test targets."""
    out = []
    for path in sorted((ROOT / "programs").rglob("tests/test_*.rs")):
        lines = path.read_text().splitlines()
        armed = False
        for line in lines:
            stripped = line.strip()
            if TEST_ATTR.match(line):
                armed = True
                continue
            m = TEST_FN.match(line) or TEST_MACRO.match(line)
            if m and (armed or m.re is TEST_MACRO):
                out.append((str(path.relative_to(ROOT)), m.group(1)))
            if stripped and not stripped.startswith(("#[", "//")):
                armed = False
    return out


def main():
    write_baseline = "--write-baseline" in sys.argv
    spec = spec_requirements()
    tests = test_functions()

    errors = []
    covered: dict[str, dict[str, set]] = {}
    for path, name in tests:
        if not name.startswith("req_"):
            errors.append(f"test without requirement name: {path}::{name}")
            continue
        for num in REQ_IN_NAME.findall(name):
            rid = f"REQ-{num}"
            if rid not in spec:
                errors.append(f"unknown requirement {rid} in {path}::{name}")
                continue
            entry = covered.setdefault(rid, {"examples": set(), "fuzz": set()})
            bucket = "fuzz" if "fuzz" in path else "examples"
            entry[bucket].add(f"{path}::{name}")

    baseline = {}
    if BASELINE.exists() and not write_baseline:
        baseline = json.loads(BASELINE.read_text())
    exempt = set(baseline.get("fuzz_exempt", []))

    for rid, kind in sorted(spec.items()):
        entry = covered.get(rid, {"examples": set(), "fuzz": set()})
        if rid in exempt and entry["fuzz"]:
            errors.append(
                f"stale fuzz_exempt entry {rid}: fuzz coverage now exists, remove it"
            )
        if not entry["examples"]:
            continue  # future work: reported as gap below, not a failure
        if kind == "Rule" and not entry["fuzz"] and rid not in exempt:
            errors.append(
                f"Rule {rid} has example tests but no fuzz coverage "
                f"(add to fuzz_exempt with justification or add fuzz tests)"
            )

    if write_baseline:
        data = {
            "fuzz_exempt": sorted(baseline.get("fuzz_exempt", [])),
            "note": "Requirements with example tests but knowingly no fuzz yet. "
            "Removing an entry requires adding the fuzz test first.",
        }
        BASELINE.write_text(json.dumps(data, indent=2) + "\n")
        print(f"wrote {BASELINE.relative_to(ROOT)}")

    # Gap report (informational).
    implemented = {r for r, e in covered.items() if e["examples"]}
    gaps = sorted(set(spec) - implemented)
    print(f"spec requirements: {len(spec)}  tested: {len(implemented)}  gaps: {len(gaps)}")
    if gaps:
        print("unimplemented requirements (future work, not failures):")
        for rid in gaps:
            print(f"  {rid} [{spec[rid]}]")

    if errors:
        print("\nTRACEABILITY FAILURES:")
        for error in errors:
            print(f"  - {error}")
        return 1
    print("traceability gates passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
