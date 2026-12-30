#!/usr/bin/env python3
"""Build the Amalgam asset audit CSV from assets/credits.ron.

The parser handles the RON subset used by credits.ron: nested objects/lists,
strings (including multiline), identifiers, numbers, and line comments.
It produces one row per asset path, flags explicit upstream-only and
noncommercial restrictions, and adds clearly uncredited soundtrack/font files
for human review. It is an audit aid, not a legal clearance opinion.
"""

from __future__ import annotations

import csv
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CREDITS = ROOT / "assets/credits.ron"
OUT = ROOT / "docs/amalgam/ASSET_AUDIT.csv"

DENY_MARKER = "Should not be used in other games than Veloren"
DEFAULT_LICENSE = "GPL-3.0-or-later (default per assets/credits.ron)"


def strip_comments(text: str) -> str:
    out: list[str] = []
    i = 0
    in_string = False
    escaped = False
    while i < len(text):
        ch = text[i]
        if in_string:
            out.append(ch)
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_string = False
            i += 1
        elif ch == '"':
            in_string = True
            out.append(ch)
            i += 1
        elif ch == "/" and i + 1 < len(text) and text[i + 1] == "/":
            while i < len(text) and text[i] != "\n":
                i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


TOKEN_RE = re.compile(
    r'\s*(?:(?P<string>"(?:\\.|[^"\\])*")|(?P<punct>[()\[\]{}:,])|'
    r"(?P<ident>[A-Za-z_][A-Za-z0-9_]*)|(?P<number>-?\d+(?:\.\d+)?))",
    re.S,
)


def tokenize(text: str) -> list[str]:
    text = strip_comments(text)
    tokens: list[str] = []
    pos = 0
    while pos < len(text):
        match = TOKEN_RE.match(text, pos)
        if not match:
            if text[pos:].strip() == "":
                break
            raise ValueError(f"Unrecognized RON near: {text[pos:pos + 60]!r}")
        tokens.append(match.group(match.lastgroup or 0))
        pos = match.end()
    return tokens


def unquote(token: str) -> str:
    try:
        return json.loads(token)
    except json.JSONDecodeError:
        raw = token[1:-1]
        return (
            raw.replace("\\n", "\n")
            .replace("\\t", "\t")
            .replace('\\"', '"')
            .replace("\\\\", "\\")
        )


class Parser:
    def __init__(self, tokens: list[str]):
        self.tokens = tokens
        self.i = 0

    def peek(self) -> str | None:
        return self.tokens[self.i] if self.i < len(self.tokens) else None

    def pop(self) -> str:
        token = self.tokens[self.i]
        self.i += 1
        return token

    def value(self):
        token = self.pop()
        if token == "[":
            items = []
            while self.peek() != "]":
                items.append(self.value())
                if self.peek() == ",":
                    self.pop()
            self.pop()
            return items
        if token in ("(", "{"):
            close = ")" if token == "(" else "}"
            obj: dict[str, object] = {}
            while self.peek() != close:
                key = self.pop()
                if self.peek() != ":":
                    raise ValueError(f"Expected ':' after {key!r}, got {self.peek()!r}")
                self.pop()
                obj[key] = self.value()
                if self.peek() == ",":
                    self.pop()
            self.pop()
            return obj
        if token.startswith('"'):
            return unquote(token)
        if token == "true":
            return True
        if token == "false":
            return False
        try:
            return int(token)
        except ValueError:
            try:
                return float(token)
            except ValueError:
                return token


def one_line(text: str, limit: int = 220) -> str:
    cleaned = " ".join(str(text).split())
    return cleaned if len(cleaned) <= limit else cleaned[: limit - 3] + "..."


def norm_path(path: str) -> str:
    return path if path.startswith("assets/") else f"assets/{path}"


def soundtrack_metadata(path: Path) -> dict[str, tuple[str, str, str, str]]:
    """Map asset path -> (title, artist, source_link, manifest name)."""
    found: dict[str, tuple[str, str, str, str]] = {}
    if not path.is_file():
        return found
    text = strip_comments(path.read_text(encoding="utf-8", errors="replace"))
    pieces = re.split(r'(?=\btitle:\s*")', text)
    for piece in pieces[1:]:
        title_match = re.match(r'title:\s*"((?:\\.|[^"\\])*)"', piece)
        if not title_match:
            continue
        title = unquote(f'"{title_match.group(1)}"')
        artist_name = ""
        source_link = ""
        artist_match = re.search(
            r'artist:\s*\(\s*"((?:\\.|[^"\\])*)"\s*,\s*(None|"((?:\\.|[^"\\])*)")',
            piece,
        )
        if artist_match:
            artist_name = unquote(f'"{artist_match.group(1)}"')
            if artist_match.group(3) is not None:
                source_link = unquote(f'"{artist_match.group(3)}"')
        for key in re.findall(r'"(voxygen\.audio\.soundtrack\.[^"]+)"', piece):
            rel = f"assets/{key.replace('.', '/')}.ogg"
            found.setdefault(rel, (title, artist_name, source_link, path.name))
    return found


def classify(license_name: str, notes: str) -> tuple[str, str, str]:
    combined = f"{license_name}\n{notes}"
    license_lower = license_name.lower()
    if DENY_MARKER.lower() in combined.lower():
        return (
            "blocked_upstream_only",
            "replace_before_external_build",
            "Explicit upstream restriction blocks use in Amalgam; replace or obtain separate permission.",
        )
    if "nc" in license_lower.replace("-", "").replace("_", "") or "noncommercial" in license_lower:
        return (
            "noncommercial_only",
            "retain_if_noncommercial_else_replace",
            "Noncommercial license: retain with attribution for a noncommercial release, or replace if monetized.",
        )
    if not license_name or "unknown" in license_lower or "unclear" in license_lower:
        return (
            "needs_human_review",
            "human_review",
            "License is missing or unclear; confirm provenance before release.",
        )
    return (
        "documented",
        "retain_with_attribution",
        "License and credit recorded; preserve attribution and license terms.",
    )


def main() -> None:
    credits = Parser(tokenize(CREDITS.read_text(encoding="utf-8"))).value()
    if not isinstance(credits, dict):
        raise SystemExit("credits.ron did not parse to an object")

    rows: dict[tuple[str, str], dict[str, str]] = {}
    contributor_count = len(credits.get("contributors", []) or [])

    def add(row: dict[str, str]) -> None:
        key = (row["category"], row["asset_path"])
        if key in rows:
            existing = rows[key]
            if row["rebrand_status"] != existing["rebrand_status"] and row["rebrand_status"] == "blocked_upstream_only":
                existing.update(row)
            elif row["notes"] and row["notes"] not in existing["notes"]:
                existing["notes"] = one_line(existing["notes"] + " | " + row["notes"])
            return
        rows[key] = row

    def art_row(category: str, entry: dict) -> None:
        license_name = str(entry.get("license") or "").strip()
        license_effective = license_name or DEFAULT_LICENSE
        notes = str(entry.get("notes") or "")
        modifications = str(entry.get("modifications") or "")
        status, action, rationale = classify(license_effective, notes)
        authors = entry.get("authors") or []
        row = {
            "category": category,
            "asset_path": norm_path(str(entry.get("asset_path", ""))),
            "name": one_line(str(entry.get("name") or "")),
            "authors": "; ".join(str(a) for a in authors),
            "source_link": str(entry.get("source_link") or ""),
            "license": license_effective,
            "license_link": str(entry.get("license_link") or ""),
            "rebrand_status": status,
            "commercial_status": "noncommercial_only" if status == "noncommercial_only" else "not_flagged_noncommercial",
            "action": action,
            "rationale": rationale,
            "modifications": one_line(modifications),
            "notes": one_line(notes),
        }
        add(row)

    for entry in credits.get("music", []) or []:
        art_row("music", entry)
    for entry in credits.get("fonts", []) or []:
        art_row("font", entry)
    for entry in credits.get("models", []) or []:
        art_row("model", entry)
    for entry in credits.get("other_art", []) or []:
        art_row("other_art", entry)
    for entry in credits.get("sounds", []) or []:
        license_name = str(entry.get("license") or "").strip()
        license_effective = license_name or DEFAULT_LICENSE
        notes = str(entry.get("notes") or "")
        status, action, rationale = classify(license_effective, notes)
        authors = entry.get("authors") or []
        for file_path in entry.get("files", []) or []:
            add({
                "category": "sound",
                "asset_path": norm_path(f"voxygen/audio/sfx/{file_path}"),
                "name": "Sound effect",
                "authors": "; ".join(str(a) for a in authors),
                "source_link": "",
                "license": license_effective,
                "license_link": str(entry.get("license_link") or ""),
                "rebrand_status": status,
                "commercial_status": "noncommercial_only" if status == "noncommercial_only" else "not_flagged_noncommercial",
                "action": action,
                "rationale": rationale,
                "modifications": "",
                "notes": one_line(notes),
            })

    # Generated Amalgam brand artwork.
    brand_license = "GPL-3.0-or-later"
    brand_authors = "Amalgam project (generated by brand/tools/generate_brand_assets.py)"
    for path in sorted((ROOT / "brand").rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(ROOT).as_posix()
        is_source = rel.startswith("brand/source/") and path.suffix.lower() in {".jpg", ".jpeg"}
        if path.suffix.lower() in {".svg", ".png", ".ico"} or is_source:
            add({
                "category": "brand_generated",
                "asset_path": rel,
                "name": path.name,
                "authors": brand_authors,
                "source_link": "",
                "license": brand_license,
                "license_link": "https://www.gnu.org/licenses/gpl-3.0.html",
                "rebrand_status": "documented",
                "commercial_status": "not_flagged_noncommercial",
                "action": "retain_with_attribution",
                "rationale": (
                    "Project-owned Amalgam source art created with the Freebuff image generator on "
                    "2026-12-30; no upstream Veloren logo or art pixels reused."
                    if is_source
                    else "Original Amalgam brand artwork: project-owned source art in brand/source/ "
                    "(crystal emblem and voxel key art) composited with outlined OFL fonts; no "
                    "upstream Veloren logo pixels reused."
                ),
                "modifications": "",
                "notes": (
                    "Generator input for brand/tools/generate_brand_assets.py and generate_menu_art.py."
                    if is_source
                    else "Source art: brand/source/emblem.jpg and brand/source/key-art.jpg. Generators: "
                    "brand/tools/generate_brand_assets.py and generate_menu_art.py. Fonts used for "
                    "outlines: Metamorphous Regular (OFL) and Open Sans Regular (bundled license in "
                    "assets/voxygen/font/)."
                ),
            })
    for rel, note in (
        ("assets/voxygen/element/v_logo.png", "Runtime copy of brand/logo/amalgam-compact.png."),
        ("assets/voxygen/logo.ico", "Runtime copy of brand/icon/amalgam.ico."),
        ("assets/voxygen/com.amalgam.shatteredrealms.png", "Runtime copy of brand/icon/amalgam-icon-256.png."),
    ):
        add({
            "category": "brand_generated",
            "asset_path": rel,
            "name": Path(rel).name,
            "authors": brand_authors,
            "source_link": "",
            "license": brand_license,
            "license_link": "https://www.gnu.org/licenses/gpl-3.0.html",
            "rebrand_status": "documented",
            "commercial_status": "not_flagged_noncommercial",
            "action": "retain_with_attribution",
            "rationale": "Original Amalgam runtime brand asset.",
            "modifications": "",
            "notes": note,
        })

    # Scan for soundtrack/font files that have no credits row. Pull title and
    # artist metadata from active (non-commented) soundtrack manifests where
    # available so a human reviewer knows who to contact and what is unused.
    covered_paths = {key[1] for key in rows}
    manifest_paths = [
        ROOT / "assets/voxygen/audio/soundtrack.ron",
        ROOT / "assets/voxygen/audio/calendar/christmas/soundtrack.ron",
        ROOT / "assets/voxygen/audio/calendar/halloween/soundtrack.ron",
        ROOT / "assets/voxygen/audio/ambience.ron",
    ]
    track_metadata: dict[str, tuple[str, str, str, str]] = {}
    for manifest in manifest_paths:
        for rel, info in soundtrack_metadata(manifest).items():
            track_metadata.setdefault(rel, info)
    soundtrack_dir = ROOT / "assets/voxygen/audio/soundtrack"
    for path in sorted(soundtrack_dir.rglob("*.ogg")):
        rel = path.relative_to(ROOT).as_posix()
        if rel not in covered_paths:
            info = track_metadata.get(rel)
            add({
                "category": "music_uncredited",
                "asset_path": rel,
                "name": info[0] if info else path.stem.replace("_", " ").title(),
                "authors": info[1] if info else "",
                "source_link": info[2] if info else "",
                "license": "",
                "license_link": "",
                "rebrand_status": "needs_human_review",
                "commercial_status": "unknown",
                "action": "human_review",
                "rationale": "Soundtrack file found on disk with no matching credits.ron entry; provenance and license must be confirmed.",
                "modifications": "",
                "notes": (
                    f"Not in assets/credits.ron; title/artist read from active {info[3]} metadata. License is not stated there - confirm before release."
                    if info
                    else "Not in assets/credits.ron and no active manifest reference found (possibly legacy/commented) - confirm provenance or remove before release."
                ),
            })
    font_dir = ROOT / "assets/voxygen/font"
    for path in sorted(font_dir.rglob("*.ttf")):
        rel = path.relative_to(ROOT).as_posix()
        if rel not in covered_paths:
            add({
                "category": "font_uncredited",
                "asset_path": rel,
                "name": path.name,
                "authors": "",
                "source_link": "",
                "license": "",
                "license_link": "",
                "rebrand_status": "needs_human_review",
                "commercial_status": "unknown",
                "action": "human_review",
                "rationale": "Font file found on disk with no matching credits.ron entry; provenance and license must be confirmed.",
                "modifications": "",
                "notes": "No font credit found in assets/credits.ron.",
            })

    fieldnames = [
        "category", "asset_path", "name", "authors", "source_link", "license",
        "license_link", "rebrand_status", "commercial_status", "action",
        "rationale", "modifications", "notes",
    ]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fieldnames)
        writer.writeheader()
        for key in sorted(rows):
            writer.writerow(rows[key])

    counts: dict[str, int] = {}
    for row in rows.values():
        counts[row["category"]] = counts.get(row["category"], 0) + 1
    status_counts: dict[str, int] = {}
    for row in rows.values():
        status_counts[row["rebrand_status"]] = status_counts.get(row["rebrand_status"], 0) + 1
    print(f"wrote {OUT.relative_to(ROOT)} with {len(rows)} asset rows")
    print("categories:", ", ".join(f"{k}={v}" for k, v in sorted(counts.items())))
    print("status:", ", ".join(f"{k}={v}" for k, v in sorted(status_counts.items())))
    print(f"contributor credit entries preserved in credits.ron: {contributor_count}")


if __name__ == "__main__":
    main()
