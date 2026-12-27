#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fetch pinned SM83 vectors and run isolated translated-CPU acceptance."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/emulators"
SOURCE = OUT / "sm83-source"
UPSTREAM = "https://github.com/SingleStepTests/sm83.git"
REVISION = "f9c30210245dd691661db39f5ace022c465ecc2f"
TREE = "96b36b943aa941a637b066a0ebe1fc031a39a12d"
EXPECTED_FILES = 500
EXPECTED_CASES = 500_000


def run(args, **kwargs):
    return subprocess.run([str(arg) for arg in args], check=True, **kwargs)


def verify_source(source):
    revision = subprocess.check_output(
        ["git", "-C", str(source), "rev-parse", "HEAD"], text=True
    ).strip()
    tree = subprocess.check_output(
        ["git", "-C", str(source), "rev-parse", "HEAD:v1"], text=True
    ).strip()
    files = list((source / "v1").glob("*.json"))
    if revision != REVISION:
        raise RuntimeError(f"SM83 revision mismatch: expected {REVISION}, got {revision}")
    if tree != TREE:
        raise RuntimeError(f"SM83 v1 tree mismatch: expected {TREE}, got {tree}")
    if len(files) != EXPECTED_FILES:
        raise RuntimeError(f"SM83 file count mismatch: expected {EXPECTED_FILES}, got {len(files)}")
    return files


def fetch():
    OUT.mkdir(parents=True, exist_ok=True)
    if SOURCE.exists():
        verify_source(SOURCE)
        print(f"Pinned SM83 vectors already present: {SOURCE}")
        return
    temporary = Path(tempfile.mkdtemp(prefix="sm83-", dir=OUT)) / "source"
    try:
        run(["git", "clone", "--depth=1", "--branch", "main", UPSTREAM, temporary])
        verify_source(temporary)
        temporary.replace(SOURCE)
    finally:
        if temporary.parent.exists():
            shutil.rmtree(temporary.parent)
    print(f"Fetched {EXPECTED_FILES} pinned opcode files to {SOURCE}")


def test():
    verify_source(SOURCE)
    environment = os.environ.copy()
    environment["KAMENO_SM83_VECTOR_DIR"] = str(SOURCE / "v1")
    test_filter = "sm83_vectors::all_single_step_vectors"
    run(
        ["cargo", "test", "--manifest-path", "firmware/Cargo.toml", "-p", "kameno-gb", "--lib", test_filter, "--", "--ignored", "--exact", "--nocapture"],
        cwd=ROOT,
        env=environment,
    )
    environment["CARGO_PROFILE_RELEASE_PANIC"] = "abort"
    run(
        ["cargo", "test", "--manifest-path", "firmware/Cargo.toml", "-p", "kameno-gb", "--release", "--lib", test_filter, "--", "--ignored", "--exact", "--nocapture"],
        cwd=ROOT,
        env=environment,
    )
    print(f"PASS: {EXPECTED_CASES} SM83 vectors in debug and release")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["fetch", "test"])
    args = parser.parse_args()
    {"fetch": fetch, "test": test}[args.command]()


if __name__ == "__main__":
    main()
