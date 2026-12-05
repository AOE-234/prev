#!/usr/bin/env python3
"""Check the Cargo dependency boundaries and versions shared by release files."""

import json
import re
import shlex
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def dependency_errors(manifest: dict) -> list[str]:
    errors = []
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--offline",
                "--no-deps",
                "--format-version",
                "1",
            ],
            cwd=ROOT,
        )
    )
    for package in metadata["packages"]:
        for dep in package["dependencies"]:
            if dep["name"] == "rig-core":
                if package["name"] != "prev-assist":
                    errors.append(
                        f"{package['name']}: only prev-assist may depend on rig-core"
                    )
                if not re.fullmatch(r"=\d+\.\d+\.\d+(?:[-+][\w.+-]+)?", dep["req"]):
                    errors.append(
                        f"{package['name']}: pin rig-core to one exact version"
                    )

    ui = manifest["workspace"]["dependencies"]["scramble-ui"]
    for name in ("iced_graphics", "iced_widget"):
        patch = manifest["patch"]["crates-io"][name]
        if not ui.get("rev") or any(
            patch.get(key) != ui.get(key) for key in ("git", "rev")
        ):
            errors.append(
                f"{name}: use the same git repository and revision as scramble-ui"
            )
    return errors


def release_errors(version: str) -> list[str]:
    errors = []
    pkgbuild = (ROOT / "packaging/arch/prev/PKGBUILD").read_text()
    if f"pkgver={version}" not in pkgbuild.splitlines():
        errors.append(f"PKGBUILD: expected pkgver={version}")

    release = ET.parse(ROOT / "data/run.prev.metainfo.xml").find("releases/release")
    if release is None or release.get("version") != version:
        errors.append(f"AppStream: expected first release {version}")
        return errors

    date = release.get("date")
    man = shlex.split((ROOT / "docs/prev.1").read_text().splitlines()[0])
    if not date or man[3:5] != [date, f"prev {version}"]:
        errors.append(f"docs/prev.1: expected release {version} dated {date}")
    changelog = (ROOT / "CHANGELOG.md").read_text().splitlines()
    if f"## [{version}] - {date}" not in changelog:
        errors.append(f"CHANGELOG.md: expected release {version} dated {date}")
    return errors


if __name__ == "__main__":
    with (ROOT / "Cargo.toml").open("rb") as stream:
        manifest = tomllib.load(stream)
    failures = dependency_errors(manifest) + release_errors(
        manifest["workspace"]["package"]["version"]
    )
    if failures:
        sys.exit("\n".join(failures))
