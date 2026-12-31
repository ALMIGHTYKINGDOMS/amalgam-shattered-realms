#!/usr/bin/env python3
"""Validate the Amalgam: The Shattered Realms rebrand.

Default mode checks the identity pass that is safe to keep in development.
`--release` adds gates that must pass before any public Amalgam build ships.
"""

from __future__ import annotations

import argparse
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

try:
    from PIL import Image
except ImportError as exc:  # pragma: no cover
    print("Pillow is required: python -m pip install Pillow")
    raise SystemExit(2) from exc

ROOT = Path(__file__).resolve().parents[1]
FAILURES: list[str] = []
PASSES = 0


def check(condition: bool, message: str) -> None:
    global PASSES
    if condition:
        PASSES += 1
    else:
        FAILURES.append(message)
        print(f"[FAIL] {message}")


def require_text(rel: str, *needles: str) -> str:
    path = ROOT / rel
    check(path.is_file(), f"missing required file: {rel}")
    if not path.is_file():
        return ""
    text = path.read_text(encoding="utf-8", errors="replace")
    for needle in needles:
        check(needle in text, f"{rel} does not contain expected text: {needle!r}")
    return text


def forbid_text(rel: str, *needles: str) -> str:
    path = ROOT / rel
    check(path.is_file(), f"missing required file: {rel}")
    if not path.is_file():
        return ""
    text = path.read_text(encoding="utf-8", errors="replace")
    for needle in needles:
        check(needle not in text, f"{rel} still contains stale text: {needle!r}")
    return text


def image_size(rel: str, size: tuple[int, int], *, alpha: bool = False) -> None:
    path = ROOT / rel
    check(path.is_file(), f"missing image: {rel}")
    if not path.is_file():
        return
    with Image.open(path) as image:
        check(image.size == size, f"{rel} is {image.size}, expected {size}")
        if alpha:
            check("A" in image.getbands(), f"{rel} must have an alpha channel")


def check_assets() -> None:
    image_size("brand/logo/amalgam-horizontal.png", (1200, 400), alpha=True)
    image_size("brand/logo/amalgam-compact.png", (900, 300), alpha=True)
    image_size("brand/icon/amalgam-icon-1024.png", (1024, 1024), alpha=True)
    image_size("brand/icon/amalgam-icon-256.png", (256, 256), alpha=True)
    image_size("brand/banner/amalgam-banner.png", (1600, 600))
    image_size("assets/voxygen/element/v_logo.png", (900, 300), alpha=True)
    image_size("assets/voxygen/com.amalgam.shatteredrealms.png", (256, 256), alpha=True)

    ico = ROOT / "brand/icon/amalgam.ico"
    check(ico.is_file(), "missing brand/icon/amalgam.ico")
    if ico.is_file():
        with Image.open(ico) as image:
            sizes = set(image.info.get("sizes", set()))
        for required in ((16, 16), (32, 32), (48, 48), (256, 256)):
            check(required in sizes, f"amalgam.ico is missing {required[0]}px size")

    for svg in (
        "brand/logo/amalgam-mark.svg",
        "brand/logo/amalgam-compact.svg",
        "brand/logo/amalgam-horizontal.svg",
        "brand/icon/amalgam-icon.svg",
    ):
        text = require_text(svg, "<svg", "</svg>", "viewBox=")
        check(len(text) > 500, f"{svg} looks unexpectedly small")
        check("<text" not in text, f"{svg} must keep text as outlines, not <text>")

    for obsolete in (
        "assets/voxygen/net.veloren.veloren.desktop",
        "assets/voxygen/net.veloren.veloren.metainfo.xml",
        "assets/voxygen/net.veloren.veloren.png",
        "assets/voxygen/element/v_logo.vox",
    ):
        check(not (ROOT / obsolete).exists(), f"obsolete upstream brand asset still present: {obsolete}")


def check_code() -> None:
    require_text(
        "common/src/brand.rs",
        'pub const PRODUCT_NAME: &str = "Amalgam: The Shattered Realms";',
        'pub const PRODUCT_SHORT_NAME: &str = "Amalgam";',
        'pub const TAGLINE: &str = "The Shattered Realms";',
        'pub const APP_ID: &str = "com.amalgam.shatteredrealms";',
        'pub const WINDOW_CLASS: &str = "amalgam";',
    )
    require_text("common/src/lib.rs", "pub mod brand;")
    require_text(
        "common/src/brand.rs",
        "pub const AUTH_SERVER_URL",
        "pub const OFFICIAL_SERVER_ADDRESS",
    )

    require_text("Cargo.toml", '"services/amalgam-auth"')
    for rel in (
        "services/amalgam-auth/Cargo.toml",
        "services/amalgam-auth/src/main.rs",
        "services/amalgam-auth/src/store.rs",
        "services/amalgam-auth/src/http.rs",
        "services/amalgam-auth/src/portal.rs",
        "services/amalgam-auth/tests/service.rs",
    ):
        check((ROOT / rel).is_file(), f"missing Amalgam auth service file: {rel}")

    window = forbid_text("voxygen/src/window.rs", '.with_title("Veloren")', '"net.veloren.veloren", "veloren"')
    check(".with_title(common::brand::WINDOW_TITLE)" in window, "window.rs must use brand::WINDOW_TITLE")
    check(
        ".with_name(common::brand::APP_ID, common::brand::WINDOW_CLASS)" in window,
        "window.rs must use brand::APP_ID and brand::WINDOW_CLASS",
    )

    for rel in (
        "voxygen/src/menu/main/ui/mod.rs",
        "voxygen/src/menu/char_selection/ui.rs",
        "voxygen/src/hud/mod.rs",
    ):
        text = forbid_text(rel, 'format!("Veloren {}"')
        check("common::brand::PRODUCT_SHORT_NAME" in text, f"{rel} must build the version label from PRODUCT_SHORT_NAME")

    forbid_text(
        "voxygen/src/panic_handler.rs",
        ".set_title(\"Veloren has crashed!\")",
        "on the Veloren \\\n            issue tracker",
    )
    require_text(
        "voxygen/src/panic_handler.rs",
        "common::brand::PRODUCT_NAME",
        "common::brand::PRODUCT_SHORT_NAME",
    )
    require_text("voxygen/src/cli.rs", 'name = "amalgam"', "Amalgam: The Shattered Realms")
    require_text("server-cli/src/cli.rs", 'name = "Amalgam server TUI"', 'name = "Amalgam server CLI"')
    require_text("server/src/settings/mod.rs", 'server_name: "Amalgam Server".into()')
    require_text("server/src/settings/server_description.rs", "This is the best Amalgam server")
    require_text(
        "server/src/settings/mod.rs",
        'auth_server_address: Some(common::brand::AUTH_SERVER_URL.into())',
    )
    require_text(
        "voxygen/src/settings/networking.rs",
        "brand::OFFICIAL_SERVER_ADDRESS",
        "brand::AUTH_SERVER_URL",
    )
    forbid_text("voxygen/src/settings/networking.rs", "server.veloren.net", "auth.veloren.net")
    require_text("voxygen/Cargo.toml", 'desktopFile = "./assets/voxygen/com.amalgam.shatteredrealms.desktop"')


def check_copy_and_packaging() -> None:
    en_main = require_text(
        "assets/voxygen/i18n/en/main.ftl",
        "Welcome to the pre-alpha build of Amalgam: The Shattered Realms!",
        "Amalgam is a community rebrand built on the open-source Veloren project.",
        "Amalgam servers use Amalgam accounts.",
        "Online play uses Amalgam's own account service by default.",
    )
    check(
        re.search(r"https?://[^\s]+/account/", en_main) is not None,
        "assets/voxygen/i18n/en/main.ftl multiplayer note must give an account URL ending in /account/",
    )
    check("Welcome to the alpha version of Veloren!" not in en_main, "English welcome notice still uses the old Veloren intro")
    check(
        "https://veloren.net/account/" not in en_main,
        "English multiplayer note still points at the upstream Veloren account page",
    )
    check(".a14 = Veloren" not in en_main, "English loading tip a14 still brands the game as Veloren")
    check(
        "https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues" in en_main,
        "English welcome notice must give the Amalgam issue tracker URL as the support destination",
    )
    for locale in ("de", "es", "fr", "pt-BR", "ru"):
        locale_path = ROOT / "assets" / "voxygen" / "i18n" / locale / "main.ftl"
        locale_main = locale_path.read_text(encoding="utf-8", errors="replace")
        check(
            "http://localhost:8081/account/" in locale_main
            and "Welcome to the pre-alpha build of Amalgam" not in locale_main
            and "Amalgam servers use Amalgam accounts." not in locale_main,
            f"assets/voxygen/i18n/{locale}/main.ftl needs a translated notice, login note, and account URL",
        )
    forbid_text("assets/voxygen/i18n/en/item/armor/armor.ftl", "byways of Veloren.")

    desktop = require_text(
        "assets/voxygen/com.amalgam.shatteredrealms.desktop",
        "Name=Amalgam: The Shattered Realms",
        "Exec=amalgam",
        "Icon=com.amalgam.shatteredrealms",
        "StartupWMClass=amalgam",
    )
    check("Name=Veloren" not in desktop, "desktop entry still uses the upstream Name")

    metainfo_rel = "assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml"
    metainfo = require_text(metainfo_rel, "<id>com.amalgam.shatteredrealms</id>", "<name>Amalgam: The Shattered Realms</name>")
    if metainfo:
        try:
            tree = ET.fromstring(metainfo)
            launchable = tree.findtext("launchable")
            check(
                launchable == "com.amalgam.shatteredrealms.desktop",
                "metainfo launchable must match the new desktop file",
            )
            check(
                tree.find(".//url[@type='homepage']") is None
                or "veloren.net" not in (tree.find(".//url[@type='homepage']").text or ""),
                "metainfo homepage must not point at the upstream Veloren site",
            )
            check(
                "s3.eu-central-2.wasabisys.com" not in metainfo,
                "metainfo still embeds upstream Veloren screenshots",
            )
        except ET.ParseError as exc:
            check(False, f"metainfo XML does not parse: {exc}")

    readme = require_text("README.md", "brand/banner/amalgam-banner.png", "Amalgam: The Shattered Realms", "docs/amalgam/ROADMAP.md")
    check("veloren-blog" not in readme, "README still embeds upstream Veloren banner artwork")
    for doc in (
        "brand/README.md",
        "docs/amalgam/BRAND.md",
        "docs/amalgam/PROVENANCE.md",
        "docs/amalgam/ROADMAP.md",
        "docs/amalgam/GAME_VISION.md",
        "docs/amalgam/EXPANSION_ATLAS.md",
        "docs/amalgam/KINGDOMS_AND_STRUCTURES.md",
        "docs/amalgam/TECH_ROADMAP.md",
        "docs/amalgam/EXPANSION_LIBRARY.md",
        "docs/superpowers/specs/2026-12-29-amalgam-rebrand-design.md",
        "docs/superpowers/plans/2026-12-29-amalgam-rebrand.md",
    ):
        check((ROOT / doc).is_file(), f"missing rebrand document: {doc}")

    credits = ROOT / "assets/credits.ron"
    check(credits.is_file(), "assets/credits.ron must be preserved")
    if credits.is_file():
        text = credits.read_text(encoding="utf-8", errors="replace")
        check("GeekyGami" in text, "upstream music credits were removed")


PLAYER_VISIBLE_ALLOWED_LEGACY = (
    "based on veloren",
    "rebrand of veloren",
    "community rebrand",
    "built on veloren",
    "derived from veloren",
    "upstream veloren",
    "veloren project",
    "veloren contributors",
    "includes veloren contributors",
    "not affiliated with or endorsed by",
    "veloren 0.18.0",
    "veloren-only",
    "restricted veloren",
    "veloren title tune",
    "veloren discord",
    "veloren account",
    "veloren.net",
    "gitlab.com/veloren",
    "moved from veloren to amalgam",
    "from veloren to amalgam",
    "unmodified upstream veloren",
)


def legacy_line_allowed(line: str) -> bool:
    low = line.lower()
    return any(hint in low for hint in PLAYER_VISIBLE_ALLOWED_LEGACY)


def check_player_visible_names() -> None:
    """Fail if the old Veloren name or Voxygen engine name leaks into player-visible text."""
    # Rust string literals in runtime crates, excluding comments.
    for folder in ("voxygen/src", "server/src", "server-cli/src", "common/src"):
        for path in sorted((ROOT / folder).rglob("*.rs")):
            rel = path.relative_to(ROOT).as_posix()
            for lineno, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
                stripped = line.lstrip()
                if stripped.startswith("//"):
                    continue
                for literal in re.findall(r'"((?:[^"\\]|\\.)*)"', line):
                    if "Voxygen" in literal:
                        check(False, f"{rel}:{lineno} player-visible string uses old engine name: {literal!r}")
                        continue
                    if "Veloren" not in literal:
                        continue
                    if rel == "common/src/brand.rs" and literal == "Veloren":
                        continue
                    check(
                        legacy_line_allowed(literal),
                        f"{rel}:{lineno} player-visible string uses old Veloren name: {literal!r}",
                    )

    # All localization values: old name is allowed only in the first-run lineage
    # notice of main.ftl and in asset/credit text. Armor flavor, loading tips,
    # and character-selection text must use Amalgam.
    for path in sorted((ROOT / "assets/voxygen/i18n").rglob("*.ftl")):
        rel = path.relative_to(ROOT).as_posix()
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        notice_start = None
        notice_end = len(lines)
        if path.name == "main.ftl":
            for index, line in enumerate(lines):
                if line.startswith("main-notice ="):
                    notice_start = index
                elif notice_start is not None and index > notice_start and re.match(r"^[A-Za-z0-9_.-]+\s*=", line):
                    notice_end = index
                    break
        for index, line in enumerate(lines):
            stripped = line.lstrip()
            if stripped.startswith("#"):
                continue
            value = line.split("=", 1)[1] if "=" in line else line
            if "Voxygen" in value:
                check(False, f"{rel}:{index + 1} localization value uses old engine name: {value.strip()!r}")
            if "Veloren" not in value:
                continue
            in_notice = notice_start is not None and notice_start <= index < notice_end
            if in_notice or legacy_line_allowed(value):
                continue
            check(False, f"{rel}:{index + 1} player-visible localization uses Veloren: {value.strip()!r}")

    # Packaging, install, CI, and user docs must use Amalgam binary and data names.
    forbidden_binary_tokens = (
        "veloren-voxygen.exe",
        "veloren-server-cli.exe",
        "--bin veloren-voxygen",
        "--bin veloren-server-cli",
        "Exec=veloren-voxygen",
        "<binary>veloren-voxygen",
        "<binary>veloren-server-cli",
        "/opt/amalgam/veloren-server-cli",
        "release/veloren-voxygen",
        "release/veloren-server-cli",
    )
    for rel in (
        "installer/Amalgam-Setup.nsi",
        "scripts/build-windows-installer.ps1",
        "scripts/package_windows_portable.py",
        "packaging/launchers/amalgam.cmd",
        "packaging/launchers/amalgam-server.cmd",
        "assets/voxygen/com.amalgam.shatteredrealms.desktop",
        "assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml",
        ".cargo/config.toml",
        ".github/workflows/amalgam-checks.yml",
        "ops/README.md",
        "ops/amalgam-server.service.example",
        "README.md",
        "RELEASE.md",
        "website/index.html",
        "website/play.html",
        "website/self-host.html",
        "docs/amalgam/SELF_HOSTING.md",
        "docs/amalgam/PLATFORM_PORT_PLAN.md",
    ):
        text = require_text(rel)
        for token in forbidden_binary_tokens:
            check(token not in text, f"{rel} still uses old binary name: {token}")

    require_text("packaging/launchers/amalgam.cmd", "amalgam.exe")
    require_text("packaging/launchers/amalgam-server.cmd", "amalgam-server.exe")
    require_text("installer/Amalgam-Setup.nsi", '!define PRODUCT_EXE "amalgam.exe"', '!define PRODUCT_SERVER "amalgam-server.exe"')
    require_text("scripts/package_windows_portable.py", '"amalgam.exe": "amalgam.cmd"', '"amalgam-server.exe": "amalgam-server.cmd"')
    require_text(".github/workflows/amalgam-checks.yml", "name: amalgam-linux-x64", "-p veloren-server-cli --bin amalgam-server", "-p veloren-voxygen --bin amalgam")
    require_text("server-cli/src/web/ui/ui.html", 'value="Amalgam Server"')
    forbid_text("server-cli/src/web/ui/ui.html", 'value="Veloren Alpha"')
    forbid_text("voxygen/Cargo.toml", "Voxygen engine")
    require_text("voxygen/Cargo.toml", "Amalgam engine")
    require_text("voxygen/build.rs", '"ProductName", "Amalgam: The Shattered Realms"', '"OriginalFilename", "amalgam.exe"')
    require_text("common/base/src/userdata_dir.rs", '"amalgam", "amalgam"', '"veloren", "veloren"', "migrate_legacy_dir")
    require_text("voxygen/src/main.rs", "migrate_legacy_dir", "_amalgam.log", 'join("amalgam")')

    # Website text: old name only in approved lineage/attribution sentences.
    for name in ("index.html", "play.html", "self-host.html", "privacy.html", "news.html", "credits.html"):
        rel = f"website/{name}"
        path = ROOT / rel
        if not path.is_file():
            continue
        for lineno, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            if "Veloren" in line and not legacy_line_allowed(line):
                check(False, f"{rel}:{lineno} website text uses Veloren outside lineage/credits: {line.strip()[:120]!r}")
            if "Voxygen" in line:
                check(False, f"{rel}:{lineno} website text uses old engine name: {line.strip()[:120]!r}")


def check_release_gates() -> None:
    """Gates that intentionally fail until public-launch work is completed."""
    credits_path = ROOT / "assets/credits.ron"
    if credits_path.is_file():
        lines = credits_path.read_text(encoding="utf-8", errors="replace").splitlines()
        restricted: dict[str, str] = {}
        last_name = "<unnamed music entry>"
        for line in lines:
            name_match = re.search(r'name:\s*"([^"]+)"', line)
            if name_match:
                last_name = name_match.group(1)
            if "Should not be used in other games than Veloren" in line:
                restricted[last_name] = line.strip()
        check(
            not restricted,
            "release blocker: restricted soundtrack entries still present ("
            + ", ".join(sorted(restricted))
            + "); replace or separately license them, then update assets/credits.ron",
        )

    discord = (ROOT / "voxygen/src/discord.rs").read_text(encoding="utf-8", errors="replace")
    check(
        "1006661232465563698" not in discord,
        "release blocker: Rich Presence still uses the upstream Veloren Discord application ID; register an Amalgam app and upload its assets",
    )

    settings = (ROOT / "server/src/settings/mod.rs").read_text(encoding="utf-8", errors="replace")
    check(
        "auth.veloren.net" not in settings,
        "release blocker: default authentication still points at auth.veloren.net; use the Amalgam auth service",
    )

    networking = (ROOT / "voxygen/src/settings/networking.rs").read_text(encoding="utf-8", errors="replace")
    check(
        "server.veloren.net" not in networking,
        "release blocker: client default server list still points at server.veloren.net; point it at an Amalgam server or registry",
    )
    check(
        "auth.veloren.net" not in networking,
        "release blocker: client trusted auth servers still point at auth.veloren.net; point them at the Amalgam auth service",
    )

    metainfo = (ROOT / "assets/voxygen/com.amalgam.shatteredrealms.metainfo.xml").read_text(
        encoding="utf-8", errors="replace"
    )
    for url_type in ("homepage", "vcs-browser", "bugtracker", "help", "contact"):
        check(
            f'<url type="{url_type}">' in metainfo,
            f"release blocker: AppStream metadata has no Amalgam-owned {url_type} URL",
        )

    en_main = (ROOT / "assets/voxygen/i18n/en/main.ftl").read_text(encoding="utf-8", errors="replace")
    check(
        "contact the Amalgam maintainers through the support channel or repository where you obtained the build" not in en_main,
        "release blocker: the welcome notice still uses generic placeholders instead of a concrete Amalgam support destination",
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true", help="enable public-release gates that are expected to fail during development")
    args = parser.parse_args()

    check_assets()
    check_code()
    check_copy_and_packaging()
    check_player_visible_names()
    if args.release:
        check_release_gates()

    print(f"\nAmalgam brand check: {PASSES} passed, {len(FAILURES)} failed ({'release' if args.release else 'development'} mode)")
    if FAILURES:
        print("Failed gates:")
        for failure in FAILURES:
            print(f"  - {failure}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
