<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Luna starter tasks: idiomatic mapper registration

Five small tasks replace the previous four-module goal. Tasks L1-L4 each edit
one mapper file; L5 validates the combined batch and records progress. These
are bounded I1 work from [NES migration plan](nes-rust-refactor-plan.md).
Full I0/I8 behavior/performance acceptance remains pending.

Send one goal per session. Each goal loads shared rules from this document.
Run sequentially; L5 follows all four edits. Do not delegate or switch models.

## Shared rules for L1-L4

Read AGENTS.md and inspect current source/diff before editing. Worktree already
contains user changes. Preserve them, including changes in the assigned file.
Do not reset, stash, commit, or modify files outside the single assigned source
file. Save its starting contents and diff under
`target/emulators/nes-idiomatic-i1-luna/<task-id>/` for incremental review.

Only simplify callback registration casts, remove unused parameter `mut`, and
prefix genuinely unused parameter names with `_`. Callback assignments become
`Some(nes_mapper_init)` and `Some(nes_mapper_write)`, relying on destination type.
Leave already-clean code alone. Do not remove unsafe signatures or change
shared callback types, visibility, names, constants, attributes, guards,
arithmetic, return codes, call order, or runtime operations. Introduce no
abstractions or tests for these mechanical edits.

Before and after each edit, run that task's selected-feature `cargo check`.
Save actual results and exit statuses beside starting copy. Record baseline
failures; fix only new failures caused by this edit. If coercion fails, leave
that assignment unchanged and report why instead of changing shared interfaces.
Format only assigned file using repository toolchain rustfmt. Preserve LF and
MPL header. Run `git diff --check -- <assigned-file>` and compare against saved
starting copy; review only your incremental changes. Do not format workspace.

Finish with changed file, checks/results, baseline failures, and artifact path.
Stop after assigned task. No progress-ledger edit until L5. No hardware actions.
No measured speed claim: edits preserve runtime operations by construction;
M33/device performance gates remain separate.

## L1: Mapper 0

```text
/goal Complete task L1 under shared rules in docs/emulators/nes-luna-starter-goal.md. Edit only supren/crates/supren-nes/src/nes_mapper/nes_mapper0.rs. Simplify two callback registrations to direct Some(function) assignments. In empty nes_mapper_write, rename all three unused parameters with underscore prefixes and remove unused mut. Preserve empty callback and unsafe signatures. Before/after check: cargo check -p supren-nes --no-default-features --features mapper0 --lib. Stop after L1.
```

## L2: Mapper 2

```text
/goal Complete task L2 under shared rules in docs/emulators/nes-luna-starter-goal.md. Edit only supren/crates/supren-nes/src/nes_mapper/nes_mapper2.rs. Simplify two callback registrations to direct Some(function) assignments. In nes_mapper_write, rename unused address to _address and remove unused mut from address/data parameters. Preserve bank mask and loader call exactly. Before/after check: cargo check -p supren-nes --no-default-features --features mapper2 --lib. Stop after L2.
```

## L3: Mapper 3

```text
/goal Complete task L3 under shared rules in docs/emulators/nes-luna-starter-goal.md. Edit only supren/crates/supren-nes/src/nes_mapper/nes_mapper3.rs. Simplify two callback registrations to direct Some(function) assignments. In nes_mapper_write, rename unused address to _address and remove unused mut from address/data parameters. Preserve zero-CHR guard, modulo, and loader call exactly. Before/after check: cargo check -p supren-nes --no-default-features --features mapper3 --lib. Stop after L3.
```

## L4: Mapper 7

```text
/goal Complete task L4 under shared rules in docs/emulators/nes-luna-starter-goal.md. Edit only supren/crates/supren-nes/src/nes_mapper/nes_mapper7.rs. Simplify two callback registrations to direct Some(function) assignments. In nes_mapper_write, rename unused address to _address and remove unused mut from address/data parameters. Preserve PRG mask, loader call, mirroring choice, and call order exactly. Before/after check: cargo check -p supren-nes --no-default-features --features mapper7 --lib. Stop after L4.
```

## L5: Combined checks and progress record

```text
/goal Complete task L5 in docs/emulators/nes-luna-starter-goal.md after L1-L4. Read AGENTS.md and review four mapper files against saved starting copies under target/emulators/nes-idiomatic-i1-luna/. Confirm incremental edits only simplify callback casts and unused bindings. Preserve unrelated worktree changes. Run cargo test -p supren-nes --lib, cargo check -p supren-nes --all-features --all-targets, and cargo check -p supren-nes --no-default-features --features mapper0,mapper2,mapper3,mapper7 --lib. Save commands/output/exit statuses under target/emulators/nes-idiomatic-i1-luna/L5/. Run scoped git diff --check for four mapper files and progress ledger. Edit only docs/emulators/nes-rust-refactor-progress.md: append I1-Luna-01 entry with L1-L4 status, files, actual checks/results, artifact paths, failures and remaining gates. Compare failures with available L1-L4 evidence; do not label unverified failures pre-existing or fix unrelated code. Mark batch accepted only if all required L1-L4 and combined checks pass; otherwise record exact outstanding gate. Leave I0-I8 acceptance pending. Preserve LF/MPL header. No new tests, workspace formatting, hardware actions, delegation, or measured performance claims. Report concise results and stop.
```
