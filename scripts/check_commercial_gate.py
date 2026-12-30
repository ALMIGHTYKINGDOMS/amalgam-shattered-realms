#!/usr/bin/env python3
"""Report whether Amalgam can be offered for sale yet.

This measures the automated blockers listed in docs/amalgam/MONETIZATION_PLAN.md:
asset-license status in the audit CSV, audit path health, the GPL license file,
required commercial documents, and the release brand gate. Owner decisions
(price, title, seller accounts, signing, hosted servers) are listed as
reminders but cannot be checked by a script.

Exit code 0 means every automated check passed. Exit code 1 means any blocker
remains. Use it before publishing any paid listing.
"""

from __future__ import annotations

import csv
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AUDIT = ROOT / "docs/amalgam/ASSET_AUDIT.csv"
BRAND_CHECK = ROOT / "scripts/check-amalgam-brand.py"
REQUIRED_FILES = [
    "LICENSE",
    "docs/amalgam/MONETIZATION_PLAN.md",
    "docs/amalgam/press/STORE_COPY.md",
    "docs/amalgam/press/FACT_SHEET.md",
    "docs/amalgam/NAME_CLEARANCE.md",
    "website/privacy.html",
]
OWNER_STEPS = [
    "Record the business model, prices, and title decision (MONETIZATION_PLAN.md section 8).",
    "Create the seller account, payout method, and tax details; write the refund policy.",
    "Sign the Windows build and run it in a window on a clean machine.",
    "Host the account service and a game server if online play is sold.",
    "Add the GPL source link to every store listing.",
]


def main() -> int:
    checks: list[tuple[bool, str, str]] = []

    def record(ok: bool, title: str, detail: str) -> None:
        checks.append((ok, title, detail))

    rows: list[dict[str, str]] = []
    if not AUDIT.is_file():
        record(False, "Asset audit exists", "missing docs/amalgam/ASSET_AUDIT.csv")
    else:
        with AUDIT.open(encoding="utf-8-sig", newline="") as handle:
            rows = list(csv.DictReader(handle))
        record(bool(rows), "Asset audit has rows", f"{len(rows)} rows")

    noncommercial = [
        row
        for row in rows
        if row.get("rebrand_status") == "noncommercial_only"
        or row.get("commercial_status") == "noncommercial_only"
    ]
    record(
        not noncommercial,
        "No noncommercial-only assets",
        "0 rows"
        if not noncommercial
        else f"{len(noncommercial)} rows: " + ", ".join(r["asset_path"] for r in noncommercial[:5]),
    )

    uncredited = [row for row in rows if row.get("rebrand_status") == "needs_human_review"]
    record(
        not uncredited,
        "No uncredited assets",
        "0 rows"
        if not uncredited
        else f"{len(uncredited)} rows need a license record (first: {uncredited[0]['asset_path']})",
    )

    missing_paths = [
        row["asset_path"]
        for row in rows
        if row.get("asset_path") and not (ROOT / row["asset_path"]).exists()
    ]
    record(
        not missing_paths,
        "All audit asset paths exist",
        "all exist" if not missing_paths else f"{len(missing_paths)} missing: " + ", ".join(missing_paths[:3]),
    )

    documented = {row.get("asset_path") for row in rows if row.get("rebrand_status") == "documented"}
    ingot_dir = ROOT / "assets/voxygen/voxel/item/mineral/ingot"
    ingot_rel = [f"assets/voxygen/voxel/item/mineral/ingot/{path.name}" for path in sorted(ingot_dir.glob("*.vox"))]
    wood_rel = "assets/voxygen/voxel/sprite/wood/wood.vox"
    uncredited_models = [rel for rel in ingot_rel + [wood_rel] if rel not in documented]
    record(
        bool(ingot_rel) and not uncredited_models,
        "Replacement models are credited",
        f"{len(ingot_rel)} ingots and the wood log have credits rows"
        if ingot_rel and not uncredited_models
        else "missing credits rows for: " + (", ".join(uncredited_models) or "no ingot files found"),
    )

    license_path = ROOT / "LICENSE"
    license_text = license_path.read_text(encoding="utf-8", errors="replace") if license_path.is_file() else ""
    record(
        "GNU GENERAL PUBLIC LICENSE" in license_text and "Version 3" in license_text,
        "GPL-3.0 license file",
        "LICENSE present" if license_text else "LICENSE missing",
    )

    missing_docs = [rel for rel in REQUIRED_FILES if not (ROOT / rel).is_file()]
    record(
        not missing_docs,
        "Required commercial documents",
        "all present" if not missing_docs else "missing: " + ", ".join(missing_docs),
    )

    brand = subprocess.run(
        [sys.executable, str(BRAND_CHECK), "--release"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    lines = [line.strip() for line in (brand.stdout + "\n" + brand.stderr).splitlines() if line.strip()]
    summary = lines[-1] if lines else f"exit {brand.returncode}"
    failures = [line for line in lines if line.startswith("[FAIL]")]
    record(
        brand.returncode == 0,
        "Release brand gate",
        summary if brand.returncode == 0 else ("; ".join(failures[:3]) or summary),
    )

    blocked = 0
    print("Commercial readiness gate (measured blockers)")
    for ok, title, detail in checks:
        print(f"  [{'PASS' if ok else 'BLOCKED'}] {title}: {detail}")
        if not ok:
            blocked += 1

    print("\nOwner steps that this script cannot check:")
    for step in OWNER_STEPS:
        print(f"  - {step}")

    if blocked:
        print(f"\nCommercial gate: BLOCKED - {blocked} open blocker(s). Do not take money yet.")
        return 1
    print("\nCommercial gate: READY for automated checks. Finish the owner steps, then sell.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
