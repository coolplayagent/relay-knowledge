"""Fail before matrix scheduling if the requested and locked release disagree."""

from __future__ import annotations

import os
import sys
import tomllib
from collections.abc import Mapping
from pathlib import Path

from update_skill_metadata_version import validate_version


def release_inputs(
    env: Mapping[str, str], package: dict, packages: list[dict]
) -> dict[str, str]:
    manual = env["GITHUB_EVENT_NAME"] == "workflow_dispatch"
    if manual:
        tag = env["DRY_RUN_TAG"]
    elif env["GITHUB_EVENT_NAME"] == "push" and env["GITHUB_REF_TYPE"] == "tag":
        tag = env["GITHUB_REF_NAME"]
    else:
        raise ValueError("Expected a pushed tag or manual validation")

    version = tag.removeprefix("v")
    validate_version(version)
    if version != package["version"]:
        raise ValueError(
            f"Requested {version} differs from Cargo.toml {package['version']}"
        )
    local = [
        item["version"]
        for item in packages
        if item["name"] == package["name"] and "source" not in item
    ]
    if local != [version]:
        raise ValueError(
            f"Expected one local Cargo.lock entry for {package['name']} {version}"
        )
    prerelease = "-" in version
    return {
        "tag": tag,
        "version": version,
        "prerelease": str(prerelease).lower(),
        "publish_crate": str(not (manual or prerelease)).lower(),
    }


def main() -> None:
    root = Path(__file__).resolve().parents[2]
    with (root / "Cargo.toml").open("rb") as manifest:
        package = tomllib.load(manifest)["package"]
    with (root / "Cargo.lock").open("rb") as lock:
        packages = tomllib.load(lock)["package"]

    for key, value in release_inputs(os.environ, package, packages).items():
        print(f"{key}={value}")


if __name__ == "__main__":
    try:
        main()
    except (KeyError, OSError, ValueError) as error:
        sys.exit(f"Release input validation failed: {error}")
