#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""NES system ROM suites (plan card B2) against the corrected C reference.

The ROM list is nes-suites.json: URL, SHA-256, iNES mapper, frame limit,
pass protocol and required/probe membership per ROM. Expected status per
ROM is expected/nes-suites.json. `fetch` is the only network step; ROMs are
cached under target/emulators/nes-suites/.

Pass protocols, both read from the runner's last trace line:
* status: blargg $6000 protocol. Field 11 is $6000-$6003; `00deb061` is
  pass, `80deb061` is still running, `NNdeb061` is result code NN.
* screen: field 9 is the frame hash. Pass means it equals `pass_screen`,
  a screen verified to show the ROM's pass message (see nes-suites.md).

`run` builds the corrected C reference the way nes-corrected.py does, runs
every ROM twice on it and on each --candidate, and requires: identical
output on both runs; candidate trace and serial equal to corrected C per
ROM; every required ROM passing; every probe at its expected status.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "target/emulators/nes-suites"
CACHE = OUT / "cache"
MANIFEST = HERE / "nes-suites.json"
EXPECTED = HERE / "expected/nes-suites.json"

MSVC_DEFAULT_WRAPPERS = r"""/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Windows-only host defaults for vendor nes_default.c, whose implementations
 * are excluded when _MSC_VER is defined. The signatures and behavior mirror
 * those weak wrappers and use the standard C runtime.
 */
#include <nes_default.h>
#include <stdlib.h>
#include <string.h>

void *nes_malloc(int num) { return malloc((size_t)num); }
void nes_free(void *address) { free(address); }
void *nes_memcpy(void *str1, const void *str2, size_t n) { return memcpy(str1, str2, n); }
void *nes_memset(void *str, int c, size_t n) { return memset(str, c, n); }
int nes_memcmp(const void *str1, const void *str2, size_t n) { return memcmp(str1, str2, n); }

#if (NES_USE_FS == 1)
FILE *nes_fopen(const char *filename, const char *mode) { return fopen(filename, mode); }
size_t nes_fread(void *ptr, size_t size, size_t nmemb, FILE *stream) { return fread(ptr, size, nmemb, stream); }
size_t nes_fwrite(const void *ptr, size_t size, size_t nmemb, FILE *stream) { return fwrite(ptr, size, nmemb, stream); }
int nes_fseek(FILE *stream, long offset, int whence) { return fseek(stream, offset, whence); }
int nes_fclose(FILE *stream) { return fclose(stream); }
long nes_ftell(FILE *stream) { return ftell(stream); }
int nes_remove(const char *filename) { return remove(filename); }
#endif
"""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def rom_path(rom):
    return CACHE / (rom["id"] + ".nes")


def download(url):
    with urllib.request.urlopen(urllib.parse.quote(url, safe=":/%"), timeout=120) as response:
        return response.read()


def fetch(manifest):
    archives = {}
    for rom in manifest["roms"]:
        path = rom_path(rom)
        if path.is_file() and digest(path.read_bytes()) == rom["sha256"]:
            continue
        print("fetch", rom["id"], flush=True)
        if "member" in rom:
            source = manifest["sources"]["holy_mapperel"]
            if source["url"] not in archives:
                data = download(source["url"])
                if digest(data) != source["sha256"]:
                    sys.exit("archive checksum mismatch: " + source["url"])
                archives[source["url"]] = data
            with tempfile.TemporaryDirectory(prefix="nes-suites-") as scratch:
                archive = Path(scratch) / "archive.7z"
                archive.write_bytes(archives[source["url"]])
                tool = shutil.which("bsdtar")
                args = [tool, "-xf", archive, "-C", scratch, rom["member"]] if tool else \
                    ["7z", "x", "-o" + scratch, archive, rom["member"]]
                subprocess.run([str(a) for a in args], check=True, capture_output=True)
                data = (Path(scratch) / rom["member"]).read_bytes()
        else:
            data = download(rom["url"])
        if digest(data) != rom["sha256"]:
            sys.exit("ROM checksum mismatch: " + rom["id"])
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    print(f"{len(manifest['roms'])} pinned ROMs verified in {CACHE}")


def validate(manifest, expected):
    ids = [rom["id"] for rom in manifest["roms"]]
    if len(set(ids)) != len(ids):
        sys.exit("duplicate ROM id")
    if set(ids) != set(expected["status"]):
        sys.exit("expected/nes-suites.json does not list exactly the manifest ROMs")
    for rom in manifest["roms"]:
        if rom["protocol"] not in ("status", "screen") or rom["membership"] not in ("required", "probe"):
            sys.exit("bad protocol or membership: " + rom["id"])
        if rom["membership"] == "required" and expected["status"][rom["id"]] != "pass":
            sys.exit("required ROM must expect pass: " + rom["id"])
        if rom["membership"] == "probe" and (not rom.get("reason") or expected["status"][rom["id"]] == "pass"):
            sys.exit("probe needs a reason and a non-pass expectation: " + rom["id"])
        path = rom_path(rom)
        if not path.is_file() or digest(path.read_bytes()) != rom["sha256"]:
            sys.exit("missing or mismatched ROM, run fetch: " + rom["id"])
        header = path.read_bytes()[:16]
        if header[:4] != b"NES\x1a" or (header[6] >> 4) | (header[7] & 0xF0) != rom["mapper"]:
            sys.exit("iNES mapper differs from manifest: " + rom["id"])


def corrected_reference():
    """Corrected C runner, built with nes-corrected.py's own tree and compile commands."""
    spec = importlib.util.spec_from_file_location("nes_corrected", HERE / "nes-regressions/nes-corrected.py")
    corrected = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(corrected)
    corrected.check.verify_sources()
    tree = corrected.corrected_tree(json.loads(corrected.LEDGER.read_text()))
    directory = OUT / "reference"
    directory.mkdir(parents=True, exist_ok=True)
    # Keep corrected.build's compile inputs and flags, but allow the large
    # Windows Clang invocation enough time to compile the full mapper set.
    # The frozen helper retains its 180-second timeout for other callers.
    entries = corrected.commands(tree, directory, sanitize=False, unit=False)
    if os.name == "nt":
        # The vendor defaults use #ifndef _MSC_VER, so Clang targeting MSVC
        # omits them. Supply equivalent standard-C wrappers as an extra TU;
        # do not undefine _MSC_VER for Windows SDK headers or edit vendor files.
        wrapper = directory / "nes-msvc-wrappers.c"
        wrapper.write_text(MSVC_DEFAULT_WRAPPERS, encoding="utf-8")
        wrapper_args = (
            entries[0]["arguments"][:-4]
            + ["-c", str(wrapper), "-o", str(directory / "nes-msvc-wrappers.o")]
        )
        entries.append(dict(directory=str(ROOT), file=str(wrapper), arguments=wrapper_args))
        (directory / "compile_commands.json").write_text(json.dumps(entries, indent=2) + "\n")
    args = (
        entries[0]["arguments"][:-4]
        + [entry["file"] for entry in entries]
        + ["-o", str(directory / "reference")]
    )
    with (directory / "build.log").open("w") as log:
        try:
            subprocess.run(
                [str(arg) for arg in args],
                check=True,
                timeout=600 if os.name == "nt" else 180,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
        except subprocess.CalledProcessError:
            raise RuntimeError(f"C build failed: {directory / 'build.log'}") from None
    return directory / "reference"


def status(rom, trace):
    fields = trace.splitlines()[-1].split()
    if rom["protocol"] == "screen":
        screen = fields[9].decode()
        return "pass" if screen == rom.get("pass_screen") else "fail screen " + screen
    signature = fields[11].decode() if len(fields) > 11 else ""
    if signature[2:] != "deb061":
        return "no signature"
    code = int(signature[:2], 16)
    return "pass" if code == 0 else "running" if code == 0x80 else f"fail {code}"


def run_rom(binary, rom):
    """(status, trace, serial); output must be identical on a second run."""
    args = [str(binary), str(rom_path(rom)), str(rom["frames"])]
    outputs = []
    for _ in range(2):
        try:
            result = subprocess.run(args, capture_output=True, timeout=300)
        except subprocess.TimeoutExpired:
            return "error: timeout", b"", b""
        if result.returncode:
            return f"error: exit {result.returncode}", result.stdout, result.stderr
        outputs.append((result.stdout, result.stderr))
    trace, serial = outputs[0]
    if outputs[0] != outputs[1]:
        return "error: nondeterministic output", trace, serial
    if len(trace.splitlines()) != rom["frames"]:
        return "error: wrong frame count", trace, serial
    return status(rom, trace), trace, serial


def first_difference(expected, actual):
    for i, (left, right) in enumerate(zip(expected.splitlines(), actual.splitlines()), 1):
        if left != right:
            return f"checkpoint {i}"
    return "trace length" if expected != actual else None


def run(manifest, expected, candidates):
    roms = manifest["roms"]
    binaries = [("corrected-c", corrected_reference())] + \
        [(f"candidate-{i}:{p.parent.name}", p) for i, p in enumerate(candidates, 1)]
    failures = []
    report = dict(schema=1, manifest_sha256=digest(MANIFEST.read_bytes()), binaries=[])
    reference = {}
    for label, binary in binaries:
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count() or 4) as pool:
            outputs = list(pool.map(lambda rom: run_rom(binary, rom), roms))
        results = []
        for rom, (outcome, trace, serial) in zip(roms, outputs):
            result = dict(id=rom["id"], group=rom["group"], membership=rom["membership"], status=outcome,
                          trace_sha256=digest(trace), serial_sha256=digest(serial))
            if label == "corrected-c":
                reference[rom["id"]] = (trace, serial)
            else:
                where = first_difference(reference[rom["id"]][0], trace)
                if where or serial != reference[rom["id"]][1]:
                    result["matches_corrected_c"] = False
                    failures.append(f"{label} {rom['id']}: differs from corrected C at {where or 'serial'}")
                else:
                    result["matches_corrected_c"] = True
            want = expected["status"][rom["id"]]
            if outcome.startswith("error"):
                failures.append(f"{label} {rom['id']}: {outcome}")
            elif rom["membership"] == "required" and outcome != "pass":
                failures.append(f"{label} {rom['id']}: required ROM {outcome}")
            elif rom["membership"] == "probe" and outcome != want:
                failures.append(f"{label} {rom['id']}: probe {outcome}, expected {want}")
            results.append(result)
        report["binaries"].append(dict(label=label, binary=str(binary), binary_sha256=digest(binary.read_bytes()),
                                       results=results))
        table = collections.defaultdict(lambda: collections.Counter())
        for r in results:
            table[r["group"]][r["membership"]] += 1
            table[r["group"]][r["membership"] + "-pass"] += r["status"] == "pass"
        print(f"{label}: {binary}", flush=True)
        for group in sorted(table):
            c = table[group]
            print(f"  {group:11} required {c['required-pass']}/{c['required']}  probe {c['probe-pass']}/{c['probe']}")
        required = [r for r in results if r["membership"] == "required"]
        probes = [r for r in results if r["membership"] == "probe"]
        print(f"  total       required {sum(r['status'] == 'pass' for r in required)}/{len(required)}  "
              f"probe {sum(r['status'] == 'pass' for r in probes)}/{len(probes)}", flush=True)
        for r in results:
            if r["status"] != "pass" and r["membership"] == "required":
                print(f"  FAIL {r['id']}: {r['status']}", flush=True)
    report["failures"] = failures
    report["status"] = "failed" if failures else "passed"
    path = OUT / "results.json"
    path.write_text(json.dumps(report, indent=2) + "\n")
    print("Report:", path)
    for failure in failures:
        print("GATE", failure)
    print("Gate:", "FAIL" if failures else "PASS")
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", nargs="?", choices=["fetch", "run"], default="run")
    parser.add_argument("--candidate", type=Path, action="append", default=[],
                        help="Rust nes_reference binary (repeatable)")
    args = parser.parse_args()
    manifest = json.loads(MANIFEST.read_text())
    if manifest.get("schema") != 1:
        parser.error("unknown manifest schema")
    if args.command == "fetch":
        return fetch(manifest)
    candidates = [p.resolve() for p in args.candidate]
    for candidate in candidates:
        if not candidate.is_file():
            parser.error("candidate missing: " + str(candidate))
    expected = json.loads(EXPECTED.read_text())
    validate(manifest, expected)
    return run(manifest, expected, candidates)


if __name__ == "__main__":
    sys.exit(main())
