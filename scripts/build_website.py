#!/usr/bin/env python3
"""Build and check the static Amalgam website in website/.

Default mode regenerates derived files:
- website/credits.html from docs/amalgam/ASSET_AUDIT.csv
- the server registry table in website/play.html from website/servers.json
- website/assets/* copies of brand artwork

`--check` verifies those outputs are current and checks the site for broken
links, missing metadata, scripts, and unencrypted links. Only the Python
standard library is required.
"""

from __future__ import annotations

import argparse
import csv
import html
import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "website"
AUDIT_CSV = ROOT / "docs/amalgam/ASSET_AUDIT.csv"
SERVERS_JSON = SITE / "servers.json"
SERVERS_SCHEMA = SITE / "servers.schema.json"

PAGES = [
    "index.html",
    "play.html",
    "self-host.html",
    "news.html",
    "credits.html",
    "privacy.html",
]

BRAND_ASSETS = {
    "brand/logo/amalgam-horizontal.svg": "website/assets/amalgam-horizontal.svg",
    "brand/icon/amalgam-icon-256.png": "website/assets/amalgam-icon-256.png",
    "brand/banner/amalgam-banner.png": "website/assets/amalgam-banner.png",
}

SERVERS_START = "<!-- SERVERS:START -->"
SERVERS_END = "<!-- SERVERS:END -->"

CATEGORY_ORDER = [
    "brand_generated",
    "music",
    "music_uncredited",
    "sound",
    "font",
    "font_uncredited",
    "model",
]
CATEGORY_LABELS = {
    "brand_generated": "Amalgam brand assets",
    "music": "Music (credited)",
    "music_uncredited": "Music without a recorded license",
    "sound": "Sound effects",
    "font": "Fonts",
    "font_uncredited": "Fonts without a recorded credit",
    "model": "3D models",
}
STATUS_LABELS = {
    "documented": "Documented",
    "needs_human_review": "Needs review",
    "noncommercial_only": "Noncommercial only",
}
STATUS_CLASSES = {
    "documented": "badge ok",
    "needs_human_review": "badge warn",
    "noncommercial_only": "badge stop",
}

AUTH_VALUES = {"amalgam": "Amalgam account", "veloren": "Veloren account", "none": "No auth"}
MODE_VALUES = {"pve", "pvp", "social", "events"}
REQUIRED_SERVER_KEYS = {"name", "address", "region", "modes", "auth", "description"}
OPTIONAL_SERVER_KEYS = {"version", "max_players", "whitelist", "contact"}
ADDRESS_RE = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9.-]*[A-Za-z0-9])?:([1-9][0-9]{0,4})$")
DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")

FAILURES: list[str] = []
PASSES = 0


def check(condition: bool, message: str) -> None:
    global PASSES
    if condition:
        PASSES += 1
    else:
        FAILURES.append(message)
        print(f"[FAIL] {message}")


# ---------------------------------------------------------------------------
# Page shell (must stay in sync with the hand-written pages)
# ---------------------------------------------------------------------------

def page_shell(title: str, description: str, body: str) -> str:
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="description" content="{html.escape(description, quote=True)}">
<title>{html.escape(title)} | Amalgam: The Shattered Realms</title>
<link rel="stylesheet" href="style.css">
<link rel="icon" href="assets/amalgam-icon-256.png" type="image/png">
</head>
<body>
<a class="skip-link" href="#main">Skip to main content</a>
<header class="site-header">
  <a class="brand" href="index.html"><img src="assets/amalgam-horizontal.svg" alt="Amalgam: The Shattered Realms - home" width="220" height="73"></a>
  <nav aria-label="Main">
    <ul>
      <li><a href="index.html">Home</a></li>
      <li><a href="play.html">Play</a></li>
      <li><a href="self-host.html">Self-host</a></li>
      <li><a href="news.html">News</a></li>
      <li><a href="credits.html">Credits</a></li>
    </ul>
  </nav>
</header>
<main id="main">
{body}
</main>
<footer class="site-footer">
  <p>Amalgam: The Shattered Realms is an independent community rebrand of <a href="https://veloren.net" rel="noopener noreferrer">Veloren</a>. It is not affiliated with or endorsed by the Veloren project. Code is licensed under GPL-3.0-or-later.</p>
  <p><a href="privacy.html">Privacy</a> &middot; <a href="credits.html">Credits and licenses</a> &middot; <a href="self-host.html">Self-host a server</a></p>
  <p><a href="https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms" rel="noopener noreferrer">Source code on GitHub</a> &middot; <a href="https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues" rel="noopener noreferrer">Report an issue</a></p>
</footer>
</body>
</html>
"""


# ---------------------------------------------------------------------------
# Credits page
# ---------------------------------------------------------------------------

def escape(value: str) -> str:
    return html.escape(value, quote=True)


def https_link(url: str, text: str) -> str:
    if url.startswith("https://") and '"' not in url and " " not in url and "<" not in url:
        return f'<a href="{escape(url)}" rel="noopener noreferrer">{escape(text)}</a>'
    return ""


def license_cell(row: dict[str, str]) -> str:
    license_name = row["license"].strip()
    if not license_name:
        return '<span class="muted">Not recorded</span>'
    link = https_link(row["license_link"].strip(), license_name)
    return link or escape(license_name)


def source_cell(row: dict[str, str]) -> str:
    url = row["source_link"].strip()
    if not url:
        return '<span class="muted">&mdash;</span>'
    link = https_link(url, "Source")
    if link:
        return link
    # Legacy plain-HTTP links are shown as text, not as mixed-content links.
    return f'<span class="muted">{escape(url)}</span>'


def issue_text(row: dict[str, str]) -> str:
    status = row["rebrand_status"]
    if status == "noncommercial_only":
        return (
            "Noncommercial license only. Replace it or record an owner decision on the "
            "business model before a public release."
        )
    if status == "needs_human_review":
        return "No license recorded in credits.ron. Confirm permission or replace it."
    return "&mdash;"


def render_credits() -> str:
    with AUDIT_CSV.open(encoding="utf-8", newline="") as handle:
        rows = list(csv.DictReader(handle))

    categories: dict[str, list[dict[str, str]]] = {}
    for row in rows:
        categories.setdefault(row["category"], []).append(row)
    ordered = [c for c in CATEGORY_ORDER if c in categories] + sorted(
        c for c in categories if c not in CATEGORY_ORDER
    )

    status_counts: dict[str, int] = {}
    for row in rows:
        status_counts[row["rebrand_status"]] = status_counts.get(row["rebrand_status"], 0) + 1
    flagged = [row for row in rows if row["rebrand_status"] != "documented"]

    summary_rows = "\n".join(
        f'<tr><th scope="row">{escape(CATEGORY_LABELS.get(cat, cat))}</th>'
        f'<td><a href="#cat-{escape(cat)}">{len(categories[cat])}</a></td></tr>'
        for cat in ordered
    )
    status_line = ", ".join(
        f"{count} {STATUS_LABELS.get(status, status).lower()}"
        for status, count in sorted(status_counts.items())
    )

    flagged_rows = "\n".join(
        "<tr>"
        f"<td>{escape(row['name'] or row['asset_path'])}</td>"
        f"<td><code>{escape(row['asset_path'])}</code></td>"
        f"<td>{escape(row['authors']) if row['authors'].strip() else '<span class=\"muted\">Not recorded</span>'}</td>"
        f"<td>{license_cell(row)}</td>"
        f"<td>{issue_text(row)}</td>"
        "</tr>"
        for row in flagged
    )

    details = []
    for cat in ordered:
        cat_rows = categories[cat]
        body_rows = []
        for row in cat_rows:
            status = row["rebrand_status"]
            body_rows.append(
                "<tr>"
                f"<td>{escape(row['name'] or Path(row['asset_path']).name)}</td>"
                f"<td><code>{escape(row['asset_path'])}</code></td>"
                f"<td>{escape(row['authors']) if row['authors'].strip() else '<span class=\"muted\">Not recorded</span>'}</td>"
                f"<td>{license_cell(row)}</td>"
                f"<td>{source_cell(row)}</td>"
                f'<td><span class="{STATUS_CLASSES.get(status, "badge")}">{escape(STATUS_LABELS.get(status, status))}</span></td>'
                "</tr>"
            )
        label = CATEGORY_LABELS.get(cat, cat)
        details.append(
            f'<details id="cat-{escape(cat)}">\n'
            f"<summary>{escape(label)} &mdash; {len(cat_rows)} {'entry' if len(cat_rows) == 1 else 'entries'}</summary>\n"
            '<div class="table-wrap"><table>\n'
            '<thead><tr><th scope="col">Name</th><th scope="col">Asset</th><th scope="col">Authors</th>'
            '<th scope="col">License</th><th scope="col">Source</th><th scope="col">Status</th></tr></thead>\n'
            "<tbody>\n" + "\n".join(body_rows) + "\n</tbody>\n</table></div>\n</details>"
        )

    if flagged:
        review_section = (
            '<section aria-labelledby="review-heading">\n'
            '<h2 id="review-heading">Needs review before public release</h2>\n'
            f"<p>These {len(flagged)} entries have no recorded license or a noncommercial-only license. They stay flagged until the project replaces them or records a decision.</p>\n"
            '<div class="table-wrap"><table>\n'
            '<thead><tr><th scope="col">Name</th><th scope="col">Asset</th><th scope="col">Authors</th><th scope="col">License</th><th scope="col">Issue</th></tr></thead>\n'
            f"<tbody>\n{flagged_rows}\n</tbody>\n</table></div>\n"
            "</section>"
        )
    else:
        review_section = (
            '<section aria-labelledby="review-heading">\n'
            '<h2 id="review-heading">Review status</h2>\n'
            "<p>No entries are flagged for review: every asset in the audit has a recorded license and no asset is noncommercial-only.</p>\n"
            "</section>"
        )

    body = f"""<h1>Credits and licenses</h1>
<p>This page is generated by <code>scripts/build_website.py</code> from <code>assets/credits.ron</code> and the audit table <code>docs/amalgam/ASSET_AUDIT.csv</code>. It shows what the game uses, who made it, and which entries still need review before a public release.</p>
<p>The code of Amalgam is licensed under GPL-3.0-or-later. Art, sound, music, fonts, and models keep the licenses recorded by their authors. Amalgam is an independent community rebrand of Veloren and is not affiliated with or endorsed by the Veloren project.</p>

<section class="card" aria-labelledby="summary-heading">
<h2 id="summary-heading">Summary</h2>
<p>{len(rows)} asset rows in the audit: {escape(status_line)}.</p>
<div class="table-wrap"><table>
<thead><tr><th scope="col">Category</th><th scope="col">Entries</th></tr></thead>
<tbody>
{summary_rows}
</tbody>
</table></div>
</section>

{review_section}

<h2>All recorded assets</h2>
<p>Open a category to see every row. Status meanings: <strong>Documented</strong> means the license is recorded; <strong>Needs review</strong> means a license record is missing; <strong>Noncommercial only</strong> means the license forbids commercial use.</p>
{chr(10).join(details)}
"""
    return page_shell(
        "Credits and licenses",
        "Credits, licenses, and release-review status for every asset recorded in the Amalgam asset audit.",
        body,
    )


# ---------------------------------------------------------------------------
# Server registry
# ---------------------------------------------------------------------------

def validate_registry(data: object) -> list[str]:
    errors: list[str] = []
    if not isinstance(data, dict):
        return ["servers.json must be a JSON object"]
    if data.get("schema_version") != 1:
        errors.append("servers.json: schema_version must be 1")
    updated = data.get("updated")
    if not isinstance(updated, str) or not DATE_RE.match(updated):
        errors.append("servers.json: updated must be a YYYY-MM-DD date")
    servers = data.get("servers")
    if not isinstance(servers, list):
        errors.append("servers.json: servers must be a list")
        return errors
    seen_addresses: set[str] = set()
    for index, server in enumerate(servers):
        where = f"servers.json: servers[{index}]"
        if not isinstance(server, dict):
            errors.append(f"{where} must be an object")
            continue
        keys = set(server.keys())
        missing = REQUIRED_SERVER_KEYS - keys
        unknown = keys - REQUIRED_SERVER_KEYS - OPTIONAL_SERVER_KEYS
        if missing:
            errors.append(f"{where} is missing keys: {', '.join(sorted(missing))}")
        if unknown:
            errors.append(f"{where} has unknown keys: {', '.join(sorted(unknown))}")
        name = server.get("name")
        if not isinstance(name, str) or not (1 <= len(name) <= 60):
            errors.append(f"{where}.name must be a 1-60 character string")
        address = server.get("address")
        if not isinstance(address, str) or not ADDRESS_RE.match(address):
            errors.append(f"{where}.address must look like host:port")
        else:
            port = int(address.rsplit(":", 1)[1])
            if port > 65535:
                errors.append(f"{where}.address port must be 65535 or lower")
            if address.lower() in seen_addresses:
                errors.append(f"{where}.address is listed twice")
            seen_addresses.add(address.lower())
        region = server.get("region")
        if not isinstance(region, str) or not (1 <= len(region) <= 40):
            errors.append(f"{where}.region must be a 1-40 character string")
        modes = server.get("modes")
        if (
            not isinstance(modes, list)
            or not modes
            or any(not isinstance(mode, str) or mode not in MODE_VALUES for mode in modes)
            or len(set(modes)) != len(modes)
        ):
            errors.append(f"{where}.modes must be a non-empty list of: {', '.join(sorted(MODE_VALUES))}")
        if server.get("auth") not in AUTH_VALUES:
            errors.append(f"{where}.auth must be one of: {', '.join(sorted(AUTH_VALUES))}")
        description = server.get("description")
        if not isinstance(description, str) or not (1 <= len(description) <= 200):
            errors.append(f"{where}.description must be a 1-200 character string")
        if "version" in server and (
            not isinstance(server["version"], str) or not (1 <= len(server["version"]) <= 32)
        ):
            errors.append(f"{where}.version must be a 1-32 character string")
        if "max_players" in server and (
            not isinstance(server["max_players"], int)
            or isinstance(server["max_players"], bool)
            or not (1 <= server["max_players"] <= 10000)
        ):
            errors.append(f"{where}.max_players must be an integer from 1 to 10000")
        if "whitelist" in server and not isinstance(server["whitelist"], bool):
            errors.append(f"{where}.whitelist must be true or false")
        contact = server.get("contact")
        if "contact" in server and (not isinstance(contact, str) or not contact.startswith("https://")):
            errors.append(f"{where}.contact must be an https:// URL")
    return errors


def render_servers(data: dict) -> str:
    servers = data.get("servers", [])
    if not servers:
        return (
            '<p class="empty">No public Amalgam servers are listed yet. The registry is open for '
            "community servers that follow the rules below.</p>"
        )
    rows = []
    for server in servers:
        modes = ", ".join(server["modes"])
        players = str(server["max_players"]) if "max_players" in server else "&mdash;"
        auth_label = AUTH_VALUES.get(server["auth"], server["auth"])
        if server.get("whitelist"):
            auth_label += " (whitelist)"
        contact = server.get("contact")
        contact_html = (
            f'<a href="{escape(contact)}" rel="noopener noreferrer">Info</a>' if contact else "&mdash;"
        )
        rows.append(
            "<tr>"
            f"<td>{escape(server['name'])}</td>"
            f"<td><code>{escape(server['address'])}</code></td>"
            f"<td>{escape(server['region'])}</td>"
            f"<td>{escape(modes)}</td>"
            f"<td>{escape(auth_label)}</td>"
            f"<td>{escape(players)}</td>"
            f"<td>{escape(server['description'])} {contact_html}</td>"
            "</tr>"
        )
    return (
        '<div class="table-wrap"><table>\n'
        '<thead><tr><th scope="col">Name</th><th scope="col">Address</th><th scope="col">Region</th>'
        '<th scope="col">Modes</th><th scope="col">Accounts</th><th scope="col">Max players</th>'
        '<th scope="col">Notes</th></tr></thead>\n'
        "<tbody>\n" + "\n".join(rows) + "\n</tbody>\n</table></div>"
    )


def servers_block_pattern() -> re.Pattern[str]:
    return re.compile(
        re.escape(SERVERS_START) + r".*?" + re.escape(SERVERS_END),
        re.DOTALL,
    )


def load_servers() -> tuple[dict, list[str]]:
    try:
        data = json.loads(SERVERS_JSON.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        return {"servers": []}, [f"servers.json cannot be read as JSON: {error}"]
    return data, validate_registry(data)


def render_play_with_servers(current_play: str, data: dict) -> str:
    pattern = servers_block_pattern()
    if not pattern.search(current_play):
        raise ValueError("play.html is missing the SERVERS:START/SERVERS:END markers")
    block = f"{SERVERS_START}\n{render_servers(data)}\n{SERVERS_END}"
    return pattern.sub(lambda _match: block, current_play, count=1)


# ---------------------------------------------------------------------------
# Build and check
# ---------------------------------------------------------------------------

def write_if_changed(path: Path, content: str) -> bool:
    if path.is_file() and path.read_text(encoding="utf-8") == content:
        return False
    path.write_text(content, encoding="utf-8", newline="\n")
    return True


def build() -> int:
    changed: list[str] = []
    data, errors = load_servers()
    if errors:
        for error in errors:
            print(f"[FAIL] {error}")
        return 1

    credits = render_credits()
    if write_if_changed(SITE / "credits.html", credits):
        changed.append("website/credits.html")

    play_path = SITE / "play.html"
    if not play_path.is_file():
        print("[FAIL] website/play.html is missing")
        return 1
    play = render_play_with_servers(play_path.read_text(encoding="utf-8"), data)
    if write_if_changed(play_path, play):
        changed.append("website/play.html")

    for source_rel, dest_rel in BRAND_ASSETS.items():
        source = ROOT / source_rel
        dest = ROOT / dest_rel
        if not source.is_file():
            print(f"[FAIL] missing brand asset: {source_rel}")
            return 1
        dest.parent.mkdir(parents=True, exist_ok=True)
        if not dest.is_file() or dest.read_bytes() != source.read_bytes():
            shutil.copyfile(source, dest)
            changed.append(dest_rel)

    if changed:
        print("website build updated:", ", ".join(changed))
    else:
        print("website build is up to date")
    return 0


LINK_RE = re.compile(r'(?:href|src)="([^"]*)"')
ANCHOR_RE = re.compile(r"<a\b[^>]*>")
ID_RE = re.compile(r'id="([^"]+)"')


def check_pages() -> None:
    page_texts: dict[str, str] = {}
    page_ids: dict[str, set[str]] = {}
    for name in PAGES:
        path = SITE / name
        check(path.is_file(), f"missing website page: {name}")
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        page_texts[name] = text
        page_ids[name] = set(ID_RE.findall(text))

    for name, text in page_texts.items():
        for needle in (
            "<!doctype html>",
            '<html lang="en">',
            '<meta name="viewport"',
            '<meta name="description"',
            'href="style.css"',
            'class="skip-link" href="#main"',
            'id="main"',
            'href="privacy.html"',
        ):
            check(needle in text, f"{name} is missing required markup: {needle}")
        for forbidden in ("<script", "javascript:", "autoplay", "onclick=", "onload=", "server.veloren.net", "auth.veloren.net"):
            check(forbidden not in text.lower(), f"{name} contains forbidden text: {forbidden}")
        for other in PAGES:
            if other != name:
                check(
                    f'href="{other}"' in text,
                    f"{name} does not link to {other}",
                )

        for tag in ANCHOR_RE.findall(text):
            href_match = re.search(r'href="([^"]*)"', tag)
            if href_match and href_match.group(1).startswith("https://"):
                check(
                    'rel="noopener noreferrer"' in tag,
                    f"{name} external link is missing rel=\"noopener noreferrer\": {tag[:80]}",
                )

        for target in LINK_RE.findall(text):
            if target.startswith("https://"):
                continue
            if target.startswith(("http://", "mailto:", "tel:", "javascript:", "data:")):
                check(False, f"{name} contains a disallowed link scheme: {target}")
                continue
            if target.startswith("/") or ".." in target:
                check(False, f"{name} link must stay inside website/: {target}")
                continue
            page_part, _, anchor = target.partition("#")
            if not page_part:
                if anchor:
                    check(anchor in page_ids[name], f"{name} links to missing anchor #{anchor}")
                continue
            resolved = SITE / page_part
            check(resolved.is_file(), f"{name} links to missing file: {target}")
            if anchor and page_part in page_ids:
                check(anchor in page_ids[page_part], f"{name} links to missing anchor: {target}")

    style = SITE / "style.css"
    check(style.is_file(), "missing website/style.css")
    if style.is_file():
        css = style.read_text(encoding="utf-8")
        check(":focus-visible" in css, "style.css must style keyboard focus (:focus-visible)")
        check("@import" not in css, "style.css must not use @import")
        check("url(http" not in css, "style.css must not load remote resources")
        check("@media" in css, "style.css must include a small-screen layout")


def check_website() -> int:
    global PASSES, FAILURES
    PASSES = 0
    FAILURES = []

    data, errors = load_servers()
    for error in errors:
        check(False, error)

    schema_path = SERVERS_SCHEMA
    check(schema_path.is_file(), "missing website/servers.schema.json")
    if schema_path.is_file():
        try:
            schema = json.loads(schema_path.read_text(encoding="utf-8"))
            check(str(schema.get("$schema", "")).startswith("https://json-schema.org/"), "servers.schema.json must declare $schema")
        except json.JSONDecodeError as error:
            check(False, f"servers.schema.json does not parse: {error}")

    credits_path = SITE / "credits.html"
    check(credits_path.is_file(), "missing website/credits.html (run python scripts/build_website.py)")
    if credits_path.is_file() and AUDIT_CSV.is_file():
        check(
            credits_path.read_text(encoding="utf-8") == render_credits(),
            "website/credits.html is out of date; run python scripts/build_website.py",
        )

    play_path = SITE / "play.html"
    if play_path.is_file() and not errors:
        try:
            expected = render_play_with_servers(play_path.read_text(encoding="utf-8"), data)
            check(
                expected == play_path.read_text(encoding="utf-8"),
                "website/play.html server list is out of date; run python scripts/build_website.py",
            )
        except ValueError as error:
            check(False, str(error))
    elif play_path.is_file():
        check(servers_block_pattern().search(play_path.read_text(encoding="utf-8")) is not None, "play.html is missing the SERVERS markers")

    for source_rel, dest_rel in BRAND_ASSETS.items():
        source = ROOT / source_rel
        dest = ROOT / dest_rel
        check(source.is_file(), f"missing brand source asset: {source_rel}")
        check(dest.is_file(), f"missing copied website asset: {dest_rel} (run python scripts/build_website.py)")
        if source.is_file() and dest.is_file():
            check(
                source.read_bytes() == dest.read_bytes(),
                f"{dest_rel} does not match {source_rel}; run python scripts/build_website.py",
            )

    check((SITE / "README.md").is_file(), "missing website/README.md")
    check_pages()

    print(f"\nWebsite check: {PASSES} passed, {len(FAILURES)} failed")
    if FAILURES:
        print("Failed checks:")
        for failure in FAILURES:
            print(f"  - {failure}")
        return 1
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify generated files and site structure without writing")
    args = parser.parse_args()
    if args.check:
        return check_website()
    return build()


if __name__ == "__main__":
    sys.exit(main())
