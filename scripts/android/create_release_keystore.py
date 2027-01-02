#!/usr/bin/env python3
"""Create the permanent Android release keystore and keystore.properties.

Run this once on your build PC. Keep the keystore and its passwords safe: every
future update of the app must be signed with the same key, or Android and the
Play Store will reject it.

Example:
    python scripts/android/create_release_keystore.py

Options let you choose the paths, alias and passwords. Without --storepass the
script creates a random password and prints it once.
"""

import argparse
import os
import secrets
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ANDROID_DIR = ROOT / "voxygen" / "android"
DEFAULT_STORE = ANDROID_DIR / "keystore" / "amalgam-release.jks"
DEFAULT_PROPS = ANDROID_DIR / "keystore.properties"
DEFAULT_DNAME = "CN=Amalgam, OU=Games, O=Amalgam, L=Unknown, ST=Unknown, C=US"


def find_keytool() -> str:
    candidates = []
    if os.environ.get("JAVA_HOME"):
        candidates.append(
            Path(os.environ["JAVA_HOME"]) / "bin" / ("keytool.exe" if os.name == "nt" else "keytool")
        )
    which = shutil.which("keytool")
    if which:
        candidates.append(Path(which))
    if os.name == "nt":
        candidates.append(Path("C:/Program Files/Android/Android Studio/jbr/bin/keytool.exe"))
    android_home = os.environ.get("ANDROID_HOME")
    if android_home:
        candidates.append(Path(android_home) / "jbr" / "bin" / "keytool.exe")
    for candidate in candidates:
        if candidate.is_file():
            return str(candidate)
    sys.exit(
        "keytool not found. Set JAVA_HOME to a JDK (Android Studio's jbr works) "
        "or install a JDK and put keytool on PATH."
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--store", type=Path, default=DEFAULT_STORE, help="Keystore file to create (.jks)")
    parser.add_argument("--props", type=Path, default=DEFAULT_PROPS, help="keystore.properties to write")
    parser.add_argument("--alias", default="amalgam-release", help="Key alias")
    parser.add_argument("--storepass", default=None, help="Keystore password (random if omitted)")
    parser.add_argument("--keypass", default=None, help="Key password (defaults to store password)")
    parser.add_argument("--dname", default=DEFAULT_DNAME, help="Certificate owner (keytool -dname)")
    parser.add_argument("--validity", default="10000", help="Validity in days")
    parser.add_argument("--force", action="store_true", help="Overwrite existing keystore and properties")
    args = parser.parse_args()

    store: Path = args.store.resolve()
    props: Path = args.props.resolve()
    if store.name.lower() == "debug.keystore" or args.alias.lower() == "androiddebugkey":
        sys.exit("Refusing to create a release key named like the Android debug key.")
    if (store.exists() or props.exists()) and not args.force:
        sys.exit(f"{store} or {props} already exists. Use --force to replace it (this breaks updates).")
    store.parent.mkdir(parents=True, exist_ok=True)
    props.parent.mkdir(parents=True, exist_ok=True)

    generated = args.storepass is None
    storepass = args.storepass or secrets.token_urlsafe(24)
    keypass = args.keypass or storepass
    keytool = find_keytool()

    cmd = [
        keytool,
        "-genkeypair",
        "-v",
        "-keystore",
        str(store),
        "-storetype",
        "PKCS12",
        "-alias",
        args.alias,
        "-keyalg",
        "RSA",
        "-keysize",
        "4096",
        "-validity",
        str(args.validity),
        "-storepass",
        storepass,
        "-keypass",
        keypass,
        "-dname",
        args.dname,
    ]
    if store.exists():
        store.unlink()
    result = subprocess.run(cmd)
    if result.returncode != 0:
        sys.exit(f"keytool failed with exit code {result.returncode}")

    # Relative storeFile keeps the properties file portable inside this checkout.
    try:
        store_rel = store.relative_to(ANDROID_DIR)
        store_value = store_rel.as_posix()
    except ValueError:
        store_value = store.as_posix()

    props.write_text(
        "\n".join(
            [
                "# Android release signing. Keep this file and the keystore private.",
                "# Never commit them: both are ignored by .gitignore.",
                f"storeFile={store_value}",
                f"storePassword={storepass}",
                f"keyAlias={args.alias}",
                f"keyPassword={keypass}",
                "",
            ]
        ),
        encoding="utf-8",
    )
    try:
        props.chmod(0o600)
    except OSError:
        pass

    print(f"Created release keystore: {store}")
    print(f"Wrote signing properties: {props}")
    if generated:
        print(f"Generated store password (save it now): {storepass}")
    print(
        "Back up both files. A lost key means you cannot publish updates to the same app."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
