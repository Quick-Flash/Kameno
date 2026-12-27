#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fetch pinned NES 6502 single-step vectors and run them against kameno-nes."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/emulators"
SOURCE = OUT / "nes6502-source"
UPSTREAM = "https://github.com/SingleStepTests/65x02.git"
REVISION = "2f6980a2d95757486c7bee24355c360e40e2a224"
SUBDIR = "nes6502/v1"
TREE = "a8c25b6cbaccbe61cd280554ab047f070e8e7fe4"
# SHA-256 of the sorted "<file> <sha256>\n" lines of every vector file.
MANIFEST = "4227dd280a1541eb111954c04d6bc459f089c5441b76da5b2c48ce29318050f1"
EXPECTED_FILES = 256
EXPECTED_CASES = 2_560_000


def run(args, **kwargs):
    return subprocess.run([str(arg) for arg in args], check=True, **kwargs)


def git(source, *args):
    return subprocess.check_output(["git", "-C", str(source), *args], text=True).strip()


def verify_source(source):
    revision = git(source, "rev-parse", "HEAD")
    tree = git(source, "rev-parse", f"HEAD:{SUBDIR}")
    files = sorted((source / SUBDIR).glob("*.json"))
    if revision != REVISION:
        raise RuntimeError(f"65x02 revision mismatch: expected {REVISION}, got {revision}")
    if tree != TREE:
        raise RuntimeError(f"{SUBDIR} tree mismatch: expected {TREE}, got {tree}")
    if len(files) != EXPECTED_FILES:
        raise RuntimeError(f"file count mismatch: expected {EXPECTED_FILES}, got {len(files)}")
    lines = "".join(f"{path.name} {hashlib.sha256(path.read_bytes()).hexdigest()}\n" for path in files)
    manifest = hashlib.sha256(lines.encode()).hexdigest()
    if manifest != MANIFEST:
        raise RuntimeError(f"vector file hashes changed: expected manifest {MANIFEST}, got {manifest}")


def fetch():
    OUT.mkdir(parents=True, exist_ok=True)
    if SOURCE.exists():
        verify_source(SOURCE)
        print(f"Pinned nes6502 vectors already present: {SOURCE}")
        return
    temporary = Path(tempfile.mkdtemp(prefix="nes6502-", dir=OUT)) / "source"
    try:
        run(["git", "init", "-q", temporary])
        run(["git", "-C", temporary, "remote", "add", "origin", UPSTREAM])
        run(["git", "-C", temporary, "fetch", "-q", "--depth=1", "--filter=blob:none", "origin", REVISION])
        run(["git", "-C", temporary, "sparse-checkout", "set", "--no-cone", f"/{SUBDIR}/"])
        run(["git", "-C", temporary, "checkout", "-q", "FETCH_HEAD"])
        verify_source(temporary)
        temporary.replace(SOURCE)
    finally:
        if temporary.parent.exists():
            shutil.rmtree(temporary.parent)
    print(f"Fetched {EXPECTED_FILES} pinned opcode files to {SOURCE}")


def test():
    verify_source(SOURCE)
    environment = os.environ.copy()
    environment["KAMENO_NES6502_VECTOR_DIR"] = str(SOURCE / SUBDIR)
    test_filter = "cpu_vectors::all_single_step_vectors"
    test_args = ["--", "--ignored", "--exact", "--nocapture"]
    debug = dict(environment, CARGO_PROFILE_TEST_OPT_LEVEL="3", CARGO_PROFILE_TEST_DEBUG_ASSERTIONS="true")
    release = dict(environment, CARGO_PROFILE_RELEASE_PANIC="abort")
    failed = []
    for name, profile, env in (("optimized debug", [], debug), ("release", ["--release"], release)):
        print(f"== {name}", flush=True)
        command = ["cargo", "test", "--manifest-path", "firmware/Cargo.toml", "-p", "kameno-nes", *profile, "--lib", test_filter, *test_args]
        if subprocess.run(command, cwd=ROOT, env=env).returncode != 0:
            failed.append(name)
    if failed:
        print(f"FAIL: nes6502 vectors in {', '.join(failed)}")
        sys.exit(1)
    print(f"PASS: {EXPECTED_CASES} nes6502 vectors (probes scored) in debug and release")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["fetch", "test"])
    args = parser.parse_args()
    {"fetch": fetch, "test": test}[args.command]()


if __name__ == "__main__":
    main()
