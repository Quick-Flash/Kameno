#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Corrected NES C reference: frozen vendor tree plus the pinned correction patch.

Run as `tools/emulators/check.py emulator-check|emulator-sanitize|emulator-translate|emulator-accept
--console nes --corrected`.
check.py, vendor bytes, fixtures and frozen goldens stay unchanged; the patch
is applied to a copy under target/. No corrected goldens are stored. ROMs are
scored by their independent pass protocol and repeatability; ROMs the patch
does not reach must still match their frozen C trace, and ROMs listed in
trace_changes must differ from it. The upstream suite must keep its frozen
membership/status, and every reduced regression case must fail (or trip the
sanitizer) on the frozen tree and pass on the corrected one.

Translate runs check.py's C2Rust step on the corrected tree. Accept replays a
Rust runner against the corrected C runner's live traces, checkpoint for
checkpoint, for every NES ROM, plus repeatability and the corruption control.
"""
import argparse
import csv
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check  # noqa: E402

LEDGER = check.HERE / "corrections/nes-source.json"
FROZEN = check.VENDOR / "nes"


def corrected_tree(ledger):
    tree = check.OUT / "nes-corrected-tree"
    if tree.exists():
        shutil.rmtree(tree)
    shutil.copytree(FROZEN, tree)
    for name, pin in ledger["files"].items():
        if check.digest((tree / name).read_bytes()) != pin["input_sha256"]:
            raise RuntimeError(f"correction input identity mismatch: {name}")
    # Git applies and verifies every context line; no fuzzy or custom patcher.
    check.run(["git", "apply", "--directory=" + tree.relative_to(check.ROOT).as_posix(),
               check.ROOT / ledger["patch"]], cwd=check.ROOT, capture_output=True)
    for name, pin in ledger["files"].items():
        if check.digest((tree / name).read_bytes()) != pin["corrected_sha256"]:
            raise RuntimeError(f"corrected source identity mismatch: {name}")
    (tree / "test/out").mkdir(parents=True, exist_ok=True)
    return tree


def commands(base, directory, sanitize, unit):
    """check.py's exact compile commands, with the frozen tree swapped for `base`."""
    entries = check.commands("nes", directory, sanitize, unit)
    if base != FROZEN:
        for entry in entries:
            entry["file"] = entry["file"].replace(str(FROZEN), str(base))
            entry["arguments"] = [a.replace(str(FROZEN), str(base)) for a in entry["arguments"]]
        if str(FROZEN) in json.dumps(entries):
            raise RuntimeError("frozen tree path left in corrected build")
        (directory / "compile_commands.json").write_text(json.dumps(entries, indent=2) + "\n")
    return entries


def build(base, directory, sanitize, unit):
    entries = commands(base, directory, sanitize, unit)
    args = entries[0]["arguments"][:-4] + [e["file"] for e in entries] + ["-o", str(directory / "reference")]
    with (directory / "build.log").open("w") as log:
        try:
            check.run(args, stdout=log, stderr=subprocess.STDOUT)
        except subprocess.CalledProcessError:
            raise RuntimeError(f"C build failed: {directory / 'build.log'}") from None
    return directory / "reference"


def changed_case(binary, case, directory):
    """A ROM the correction reaches: independent protocol and repeatability only."""
    fixture = check.OUT / "fixtures" / case["file"]
    if check.digest(fixture.read_bytes()) != case["sha256"]:
        raise RuntimeError(f"fixture checksum mismatch: {fixture}")
    args = [binary, fixture, str(case["frames"])]
    first = check.run(args, capture_output=True)
    (directory / (case["id"] + ".trace")).write_bytes(first.stdout)
    (directory / (case["id"] + ".serial")).write_bytes(first.stderr)
    repeat = check.run(args, capture_output=True)
    if (first.stdout, first.stderr) != (repeat.stdout, repeat.stderr):
        raise RuntimeError("nondeterministic output")
    trace = first.stdout
    if len(trace.splitlines()) != case["frames"]:
        raise RuntimeError("wrong frame count")
    if not check.difference((check.HERE / "expected" / (case["id"] + ".trace")).read_bytes(), trace):
        raise RuntimeError("correction did not change the frozen trace")
    if case["protocol"] != "nes-status":
        raise RuntimeError("unsupported protocol for a changed trace")
    return dict(id=case["id"], passed=trace.splitlines()[-1].endswith(b"00deb061"), required=case["required"],
                trace_sha256=check.digest(trace), serial_sha256=check.digest(first.stderr),
                frames=case["frames"], frozen_trace="differs")


def regression(base, source, directory, sanitize):
    """Build one reduced case against the upstream unit-test fixture; return (exit, output)."""
    entries = commands(base, directory, sanitize, unit=True)
    compiler = entries[0]["arguments"][:-4]
    main = next(e["file"] for e in entries if Path(e["file"]).name == "test_main.c")
    others = [e["file"] for e in entries if e["file"] != main]
    binary = directory / "regression"
    with (directory / "build.log").open("w") as log:
        # Upstream main is renamed so the regression's main runs instead.
        check.run([*compiler, "-Dmain=upstream_test_main", "-c", main, "-o", directory / "test_main.o"],
                  stdout=log, stderr=subprocess.STDOUT)
        check.run([*compiler, *others, directory / "test_main.o", source, "-o", binary],
                  stdout=log, stderr=subprocess.STDOUT)
    result = subprocess.run([str(binary)], timeout=180, capture_output=True, text=True)
    output = result.stdout + result.stderr
    (directory / "regression.log").write_text(output)
    return result.returncode, output


def translate(tree):
    """check.py's translate, run on the corrected tree's compile database."""
    tool = os.environ.get("C2RUST", "c2rust")
    version = check.run([tool, "transpile", "--version"], capture_output=True, text=True).stdout.strip()
    if version != "transpile 0.22.1":
        raise RuntimeError(f"expected C2Rust 0.22.1, got {version}")
    source = check.OUT / "nes-corrected"
    commands(tree, source, sanitize=False, unit=False)
    output = check.OUT / "nes-corrected-translated"
    output.mkdir(parents=True, exist_ok=True)
    with (output / "translate.log").open("w") as log:
        check.run([tool, "transpile", source / "compile_commands.json", "--fail-on-error",
                   "--binary", "nes_reference", "--output-dir", output,
                   "--overwrite-existing"], stdout=log, stderr=subprocess.STDOUT)
    manifest = output / "Cargo.toml"
    text = manifest.read_text()
    if "[workspace]" not in text:
        manifest.write_text(text + "\n[workspace]\n")
    # Same pinned lock; C2Rust names the package after the output directory.
    lock = (check.HERE / "nes.Cargo.lock").read_text()
    if lock.count('name = "nes_translated"') != 1 or 'name = "nes_corrected_translated"' not in text:
        raise RuntimeError("unexpected generated package name")
    (output / "Cargo.lock").write_text(lock.replace('name = "nes_translated"', 'name = "nes_corrected_translated"'))
    # Same wiring fix as check.py: C2Rust drops nes_mapper.c when its basename
    # matches nes_mapper/; restore it beside the generated mapper submodules.
    lib = output / "lib.rs"
    text = lib.read_text()
    marker = "pub mod nes_mapper {"
    if text.count(marker) != 1:
        raise RuntimeError("unexpected generated mapper module layout")
    # C2Rust turns the tree's hyphens into underscores in generated paths.
    dispatchers = [p for p in (output / "src").rglob("nes_mapper.rs") if (p.parent / "nes_mapper").is_dir()]
    if len(dispatchers) != 1:
        raise RuntimeError("generated mapper dispatcher not found")
    dispatcher = dispatchers[0].relative_to(output).as_posix()
    text = text.replace(marker, marker + f'\ninclude!("{dispatcher}");', 1)
    lib.write_text(text)
    for profile in [[], ["--release"]]:
        with (output / ("release-build.log" if profile else "debug-build.log")).open("w") as log:
            check.run(["cargo", "build", "--offline", "--locked", "--manifest-path", manifest,
                       "--bin", "nes_reference", *profile], stdout=log, stderr=subprocess.STDOUT)
    print("Translation emitted:", output, flush=True)


def capture(binary, case, directory):
    """Run once, write trace/serial, rerun and require identical output."""
    fixture = check.OUT / "fixtures" / case["file"]
    if check.digest(fixture.read_bytes()) != case["sha256"]:
        raise RuntimeError(f"fixture checksum mismatch: {fixture}")
    args = [binary, fixture, str(case["frames"])]
    first = check.run(args, capture_output=True)
    (directory / (case["id"] + ".trace")).write_bytes(first.stdout)
    (directory / (case["id"] + ".serial")).write_bytes(first.stderr)
    repeat = check.run(args, capture_output=True)
    mismatch = check.difference(first.stdout, repeat.stdout)
    if mismatch or first.stderr != repeat.stderr:
        raise RuntimeError("nondeterministic output: " + str(mismatch))
    if len(first.stdout.splitlines()) != case["frames"]:
        raise RuntimeError("wrong frame count")
    return first.stdout, first.stderr


def assert_protocol(case, trace):
    if case["protocol"] != "nes-status" or not trace.splitlines()[-1].endswith(b"00deb061"):
        raise RuntimeError("independent pass protocol failed")


def accept_case(binary, case, directory, reference):
    trace, serial = capture(binary, case, directory)
    mismatch = check.difference(reference[0], trace)
    if mismatch:
        raise RuntimeError(mismatch)
    if serial != reference[1]:
        raise RuntimeError("serial output differs from corrected C")
    assert_protocol(case, trace)
    # Negative control as check.py: flip a CPU flag (P) in a copied first
    # checkpoint; the same comparator must reject it.
    lines = trace.splitlines(keepends=True)
    fields = lines[0].split()
    fields[5] = f"{int(fields[5], 16) ^ 0x10:0{len(fields[5])}x}".encode()
    altered = b" ".join(fields) + b"\n" + b"".join(lines[1:])
    if not check.difference(reference[0], altered):
        raise RuntimeError("comparator accepted deliberate corruption")
    return dict(id=case["id"], passed=True, required=case["required"], frames=case["frames"],
                corruption_control="rejected", trace_sha256=check.digest(trace), serial_sha256=check.digest(serial))


def accept(tree, fixtures, candidates):
    """Replay Rust runners against the corrected C runner's live traces."""
    if not candidates:
        # As check.py's accept: build the standalone crate in both profiles.
        manifest = check.ROOT / "firmware/emulators/nes/Cargo.toml"
        if not manifest.is_file():
            raise RuntimeError(f"Rust library not created yet: {manifest}")
        target = check.OUT / "nes-corrected-rust"
        for profile in [[], ["--release"]]:
            check.run(["cargo", "build", "--locked", "--offline", "--manifest-path", manifest,
                       "--target-dir", target, "--bin", "nes_reference", *profile])
        candidates = [target / profile / "nes_reference" for profile in ["debug", "release"]]
    candidates = [Path(c).resolve() for c in candidates]
    if any(not c.is_file() for c in candidates):
        raise RuntimeError("missing candidate binary")
    root = check.OUT / "nes-corrected-accept"
    reference_directory = root / "reference"
    reference_directory.mkdir(parents=True, exist_ok=True)
    binary = build(tree, reference_directory, sanitize=False, unit=False)
    reference = {case["id"]: capture(binary, case, reference_directory) for case in fixtures}
    for case in fixtures:
        assert_protocol(case, reference[case["id"]][0])
    print(f"Corrected C reference: {len(reference)}/{len(fixtures)} pass, repeatable", flush=True)
    failures, report = [], dict(reference={k: check.digest(v[0]) for k, v in reference.items()}, candidates={})
    for candidate in candidates:
        label = candidate.parent.name
        directory = root / ("candidate-" + label)
        directory.mkdir(parents=True, exist_ok=True)
        results = []
        report["candidates"][str(candidate)] = dict(binary_sha256=check.digest(candidate.read_bytes()), cases=results)
        for case in fixtures:
            try:
                result = accept_case(candidate, case, directory, reference[case["id"]])
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                result = dict(id=case["id"], passed=False, required=case["required"], error=str(error))
            results.append(result)
            print("PASS" if result["passed"] else "FAIL", label, case["id"], result.get("error", ""), flush=True)
            if not result["passed"]:
                failures.append(f"{label}/{case['id']}")
        print(f"{label}: {sum(r['passed'] for r in results)}/{len(fixtures)} match corrected C", flush=True)
    check.verify_sources()
    path = root / "results.json"
    path.write_text(json.dumps(report, indent=2) + "\n")
    print("Report:", path, flush=True)
    if failures:
        raise RuntimeError("accept failures: " + ", ".join(failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["emulator-check", "emulator-sanitize", "emulator-translate",
                                            "emulator-accept"])
    parser.add_argument("--console", choices=["nes"], required=True)
    parser.add_argument("--corrected", action="store_true", required=True)
    parser.add_argument("--candidate", action="append", help="Rust runner for emulator-accept (repeatable)")
    args = parser.parse_args()
    if args.candidate and args.command != "emulator-accept":
        parser.error("--candidate requires emulator-accept")
    sanitize = args.command == "emulator-sanitize"
    if sanitize:
        # Same as check.py: LeakSanitizer needs ptrace; ASan/UBSan stay fatal.
        os.environ.setdefault("ASAN_OPTIONS", "detect_leaks=0")
    check.OUT.mkdir(parents=True, exist_ok=True)
    check.verify_sources()
    ledger = json.loads(LEDGER.read_text())
    fixtures = [c for c in json.loads((check.HERE / "fixtures.json").read_text()) if c["core"] == "nes"]
    tree = corrected_tree(ledger)
    if args.command == "emulator-translate":
        return translate(tree)
    if args.command == "emulator-accept":
        if len(fixtures) != ledger["independent_pass"]:
            raise RuntimeError("NES fixture membership changed")
        return accept(tree, fixtures, args.candidate)
    suffix = "-san" if sanitize else ""
    directory = check.OUT / ("nes-corrected" + suffix)
    directory.mkdir(parents=True, exist_ok=True)
    binary = build(tree, directory, sanitize, unit=False)
    (directory / "sizes.txt").write_bytes(check.run([binary, "--sizes"], capture_output=True).stdout)
    failures, results = [], []
    for case in fixtures:
        try:
            if case["id"] in ledger["trace_changes"]:
                result = changed_case(binary, case, directory)
            else:
                result = check.check_case(binary, case, directory)
                result["frozen_trace"] = "matches"
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            result = dict(id=case["id"], passed=False, required=case["required"], error=str(error))
        results.append(result)
        print("PASS" if result["passed"] else "FAIL", case["id"], result.get("error", ""), flush=True)
    passed = sum(r["passed"] for r in results)
    print(f"Independent ROMs: {passed}/{len(results)}", flush=True)
    if passed != ledger["independent_pass"] or len(results) != ledger["independent_pass"]:
        failures.append(f"independent {passed}/{len(results)}, expected {ledger['independent_pass']}")

    unit_directory = check.OUT / ("nes-corrected-unit" + suffix)
    unit_directory.mkdir(parents=True, exist_ok=True)
    unit = build(tree, unit_directory, sanitize, unit=True)
    report = directory / "unit.csv"
    report.unlink(missing_ok=True)
    with (directory / "unit.log").open("w") as log:
        try:
            check.run([unit, "--filter", "all", "--root", tree, "--report", report],
                      stdout=log, stderr=subprocess.STDOUT)
        except subprocess.SubprocessError:
            failures.append("nes-unit")
    print("NES upstream tests:", directory / "unit.log", flush=True)
    expected = json.loads((check.HERE / "expected/nes-unit.json").read_text())
    if not report.exists() or [r[:3] for r in csv.reader(report.read_text().splitlines())] != expected:
        failures.append("nes-unit-membership-or-status")

    for correction in ledger["corrections"]:
        source = check.ROOT / correction["regression"]
        runs = {}
        for label, base in [("frozen", FROZEN), ("corrected", tree)]:
            out = directory / f"regression-{source.stem}-{label}"
            out.mkdir(parents=True, exist_ok=True)
            runs[label] = regression(base, source, out, sanitize)
        (frozen, frozen_output), (fixed, fixed_output) = runs["frozen"], runs["corrected"]
        rejected = frozen == 1 and ("FAIL " in frozen_output or "runtime error" in frozen_output)
        accepted = fixed == 0 and "\n0 failure(s)" in fixed_output
        print("PASS" if rejected and accepted else "FAIL", "regression", source.stem,
              f"(frozen exit {frozen}, corrected exit {fixed})", flush=True)
        results.append(dict(id="regression-" + source.stem, frozen_exit=frozen, corrected_exit=fixed,
                            passed=rejected and accepted))
        if not (rejected and accepted):
            failures.append("regression-" + source.stem)

    check.verify_sources()
    path = check.OUT / ("nes-corrected" + ("-sanitizer-results.json" if sanitize else "-results.json"))
    path.write_text(json.dumps(results, indent=2) + "\n")
    print("Report:", path)
    if failures:
        raise RuntimeError("required failures: " + ", ".join(failures))


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
