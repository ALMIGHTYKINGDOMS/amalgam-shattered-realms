#!/usr/bin/env python3
"""Back up the Amalgam world database while the server runs.

Uses the SQLite online backup API, checks the copy, and keeps the newest
backups. Only the Python standard library is required.

Example:
    python ops/backup_world.py --source userdata/server/saves --dest backups/world --keep 14
"""

from __future__ import annotations

import argparse
import datetime
import sqlite3
import sys
from pathlib import Path

PREFIX = "world-"
SUFFIX = ".sqlite"


def resolve_source(path: Path) -> Path:
    if path.is_dir():
        return path / "db.sqlite"
    return path


def prune(dest_dir: Path, keep: int) -> list[Path]:
    backups = sorted(dest_dir.glob(f"{PREFIX}*{SUFFIX}"), key=lambda item: item.name)
    if keep <= 0 or len(backups) <= keep:
        return []
    removed = backups[: len(backups) - keep]
    for item in removed:
        item.unlink()
    return removed


def backup_once(source: Path, dest_dir: Path, keep: int) -> tuple[Path, list[Path]]:
    if not source.is_file():
        raise FileNotFoundError(f"world database not found: {source}")
    dest_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d-%H%M%S")
    target = dest_dir / f"{PREFIX}{stamp}{SUFFIX}"
    counter = 1
    while target.exists():
        counter += 1
        target = dest_dir / f"{PREFIX}{stamp}-{counter}{SUFFIX}"

    source_conn = sqlite3.connect(f"{source.resolve().as_uri()}?mode=ro", uri=True)
    dest_conn = sqlite3.connect(target)
    try:
        source_conn.backup(dest_conn)
    finally:
        dest_conn.close()
        source_conn.close()

    check_conn = sqlite3.connect(target)
    try:
        result = check_conn.execute("PRAGMA integrity_check").fetchone()
    finally:
        check_conn.close()
    if not result or result[0] != "ok":
        target.unlink(missing_ok=True)
        raise RuntimeError(f"backup failed integrity check: {result[0] if result else 'no result'}")

    removed = prune(dest_dir, keep)
    return target, removed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument(
        "--source",
        default="userdata/server/saves",
        help="Saves directory or db.sqlite path (default: userdata/server/saves)",
    )
    parser.add_argument(
        "--dest",
        default="backups/world",
        help="Directory for dated backup copies (default: backups/world)",
    )
    parser.add_argument(
        "--keep",
        type=int,
        default=14,
        help="Number of newest backups to keep; 0 keeps all (default: 14)",
    )
    args = parser.parse_args()

    source = resolve_source(Path(args.source))
    try:
        target, removed = backup_once(source, Path(args.dest), args.keep)
    except (OSError, sqlite3.Error, RuntimeError) as error:
        print(f"backup failed: {error}", file=sys.stderr)
        return 1
    print(f"backup written: {target} ({target.stat().st_size} bytes)")
    for item in removed:
        print(f"old backup removed: {item}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
