# 127 — bench movement measurement (T1, S3)

Measured 2026-12-06 on the reference host. No code was changed, no baseline was blessed, no `--bless` was run.

## Host

```
$ bash src-tauri/crates/cam-geom/benches/check_regression.sh --check-host
Host: Intel(R) Core(TM) i7-10875H CPU @ 2.30GHz, 16 CPUs (the reference host for these baselines).
OK: the reference host, so the committed baselines are comparable here.
EXIT:0
```

`$ git worktree list` before any measurement showed only the main worktree and two pre-existing `candidate-views` detached worktrees (no leftover `wt-*`). After cleanup it shows the same (confirmed at the end of this run).

Working tree was clean at start (`git status --short` empty). HEAD = `30a17ee` (master).

## Stale command in the task document (reported, not edited)

The task document's "How to start" section gives:

```
TMPDIR=/var/tmp cargo bench -p cam-geom --bench toolpaths -- --noplot
```

The cam-geom bench target is `kernel` (`[[bench]] name = "kernel"` in `src-tauri/crates/cam-geom/Cargo.toml`; the source is `benches/kernel.rs`). `--bench toolpaths` is a cam-ops name. Every measurement below uses `--bench kernel`. The parent reconciles the document.

## Committed baselines (pin commit)

```
$ git log --oneline -5 -- src-tauri/crates/cam-geom/benches/baselines/criterion/geom_combine_union_rect_overlap
3e01cb8 fix(benches): restore the widened baselines and fix the gate message quoting
9b895d4 fix(benches): make the regression gate work and cover the regressed path
4236c87 chore(migration): move base domain crates to src-tauri/crates

$ git log --oneline -5 -- src-tauri/crates/cam-geom/benches/baselines/criterion/geom_offset_circle
3e01cb8 fix(benches): restore the widened baselines and fix the gate message quoting
9b895d4 fix(benches): make the regression gate work and cover the regressed path
4236c87 chore(migration): move base domain crates to src-tauri/crates
```

Committed baseline means (from `benches/baselines/criterion/*/committed/estimates.json`):
- `geom/combine_union_rect_overlap`: 12.497 µs (12496.63 ns)
- `geom/offset_circle`: 571.43 µs (571429.78 ns)

`3e01cb8`'s own commit message notes the combine baseline was a "pre-regression" record that was not representative of this host at that commit ("combine_union needs a machine 5.5x faster … so the geom gate is red at +448% until someone decides whether 12.4966 µs is a record to hold or a measurement to re-establish"). The measurements below confirm this: at `3e01cb8` on this reference host combine measures ~126.8 µs (+915% vs the committed baseline), while offset measures ~553.0 µs (-2.9%, at baseline).

## Candidate commits

```
$ git log --reverse --oneline 3e01cb8..HEAD -- src-tauri/crates/cam-geom/src
5c2c72f fix(cam-geom): keep the pieces the arrangement used to drop
74fbd59 fix(cam-geom): drop the cam-units dependency nothing uses
4463324 feat(cam-geom): separate the kernel's resolution from its comparison tolerance
d0d6c2e fix(cam-geom): let the retry repair close a gap its own census already found
ce16098 feat(cam-geom): ship the tolerance floor of one hundredth of a millimetre
ed4eb84 fix(cam-geom): decide a doubled edge by identity, and stop reading one circle as two
af3de1e fix(cam-geom): a piece no probe fits beside is a decision, not a refusal
8582f7b fix(cam-geom): an unclassifiable piece is folded, carried, or refused -- never silently wrong
054feaf perf(cam-geom): query the near-miss retry through the index, and stop comparing a length to a fraction
0b47e1c fix: bring every geometric decision to the tolerance floor, and one that is not geometric to the file's own precision
7997b71 fix(cam-geom): the sliver guard probes at the numeric floor, not at the comparison floor
d4be18f perf(cam-geom): stop rebuilding the snap closure and sweeping the boundary per probe
9b0dc17 fix(cam-geom): keep the edge band at 2, and record what 3 was measured to cost
e84fb5e test(cam-geom): make the witness read the band it guards
b8579a6 fix(cam-geom): a side probe that crossed a boundary is not an answer about the piece
4d7693c perf(cam-geom): index the vertex census both callers were doing by hand
9cb3b02 perf(cam-geom): allocate the union's query scratch once per operand index
3497cc4 test(cam-geom): pin the mark equivalence and name what the counter counts
a14ee8d test(cam-gerber): pin the value the recovered layer actually produces
f0e6a4c docs(cam-geom): record the floor's authorising decision and fix a unit error
4fa9114 chore(rust): format the workspace
```

Workspace-level commits in the same range that could affect cam-geom were also checked (`git log --oneline 3e01cb8..HEAD -- src-tauri/crates/cam-geom/Cargo.toml Cargo.toml Cargo.lock rust-toolchain rust-toolchain.toml .cargo/config.toml .cargo/config`): only `74fbd59` (drops unused cam-units dep, also in the src list) and unrelated workspace/tooling commits (`61ca78c` test-profile only, UI/gerber commits) — none change the bench profile or cam-geom defaults.

No bench source change after the baseline pin (`git log --oneline 3e01cb8..HEAD -- src-tauri/crates/cam-geom/benches/` shows only harness/script changes, not `kernel.rs`).

### Why these commits were selected for measurement

- `3e01cb8` — required (baseline pin).
- `5c2c72f` — first src-touching commit after 3e01cb8; touches `boolean.rs`/`intersect.rs` (combine path). Its src-history predecessor is `3e01cb8` (measured).
- `4463324` — large structural change ("separate the kernel's resolution from its comparison tolerance"), touches `boolean.rs`, `intersect.rs`, `lib.rs`, `tolerance.rs`. Prime suspect for a shared change because it touches the tolerance model both benches depend on. Src predecessor among measured candidates: `5c2c72f` (measured); `74fbd59` between them drops only an unused dep (not measured).
- `d0d6c2e` — parent of `ce16098`; touches `boolean.rs`, `intersect.rs`, `offset.rs`, `tolerance.rs` (both bench paths). Measured as the immediate parent of the `ce16098` candidate.
- `ce16098` — prime suspect for offset: "ship the tolerance floor of one hundredth of a millimetre" changes `DEFAULT_EPSILON`/`DEFAULT_CHORD` from `1e-6`/`0.001` to `0.01`/`0.01`, and `OffsetOptions::standard()` uses `TolerancePolicy::standard()` which reads those defaults. Commit message states "corpus moved in four places … Points only" but does not mention bench times.
- `30a17ee` (HEAD) — required.

Commits not measured individually: `74fbd59` (dep-only, no algorithm change), `ed4eb84`/`af3de1e`/`8582f7b`/`054feaf`/`0b47e1c`/`7997b71`/`d4be18f`/`9b0dc17`/`e84fb5e`/`b8579a6`/`4d7693c`/`9cb3b02`/`3497cc4`/`a14ee8d`/`f0e6a4c`/`4fa9114` (boolean/intersect/tolerance changes after ce16098; none touch offset.rs except `0b47e1c`, and HEAD measurement already bounds the post-ce16098 range). The combine path was sampled across the range (see table) and showed no single attributable step.

## Exact commands used

Host check (once):

```
bash src-tauri/crates/cam-geom/benches/check_regression.sh --check-host
```

For each measured commit `<sha>` (historical):

```
git worktree add /var/tmp/wt-<sha> <sha>
cd /var/tmp/wt-<sha> && TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot
git worktree remove /var/tmp/wt-<sha> --force   # from main worktree, after capture
```

For 3e01cb8 and HEAD, one run was also compared against the committed baseline by restoring the committed baseline into `target/criterion/<bench>/committed/` and running:

```
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --baseline committed --noplot
```

(For 3e01cb8 this was done manually by copying `src-tauri/crates/cam-geom/benches/baselines/criterion/*/committed/*` into `target/criterion/*/committed/` because the worktree's own `check_regression.sh` invocation path failed on argument handling in that build; the comparison is the same criterion baseline comparison. For HEAD the same manual baseline-restore+`--baseline committed` form was used after a script invocation with a passthrough arg produced an argument conflict — see "Notes on measurement mechanics" below.)

Three consecutive dispersion runs (same binary, no rebuild between runs):

```
# HEAD (main worktree, binary already built):
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot   # run 3
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot   # run 4

# ce16098 (fresh worktree, one build then 3 runs):
git worktree add /var/tmp/wt-ce16098b ce16098
cd /var/tmp/wt-ce16098b
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot   # run 1 (builds)
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot   # run 2
TMPDIR=/var/tmp cargo bench -p cam-geom --bench kernel -- --noplot   # run 3
```

Every build/run used `TMPDIR=/var/tmp`. No two bench measurements ran concurrently.

## Notes on measurement mechanics

- `cargo bench -p cam-geom --bench kernel -- --noplot` at 3e01cb8 compiled and ran (exit 0) but placed the binary under `target/release/build/cam-geom/.../out/` (no `target/release/deps/`); the criterion output and `target/criterion/*/new/estimates.json` were produced normally. Later commits (4463324 onward / HEAD) produced the binary under the same `target/release/build/.../out/` path in the captured output as well. All runs reported `Finished \`bench\` profile [optimized] target(s)`.
- A direct `check_regression.sh --noplot` invocation failed in the 3e01cb8 worktree and in the main worktree with `error: an argument cannot be used with one or more of the other specified arguments` (criterion exit status 2); the script passed its own args in a conflicting way for this criterion version/invocation. I fell back to manual committed-baseline restore + `cargo bench ... -- --baseline committed --noplot`, which produced valid criterion `change:` lines (see raw outputs summarized below). This is a measurement-mechanics note, not a script fix.
- The first 3e01cb8 run's console output was truncated by a `tail`; its measured means were recovered from `target/criterion/*/base/estimates.json` after the second run promoted `new`->`base` (123.65 µs combine, 617.94 µs offset). Subsequent runs were captured to files.

## Measurements (criterion mean, 95% CI reported by criterion)

Means below are criterion's `mean.point_estimate` (ns, reported as µs). The `change` column is criterion's `change: [low mid high]` vs the committed baseline when that comparison was run.

| Commit | Subject | combine_union_rect_overlap mean | combine change vs committed baseline | offset_circle mean | offset change vs committed baseline |
|---|---|---:|---:|---:|---:|
| `3e01cb8` | fix(benches): restore the widened baselines and fix the gate message quoting | 126.81 µs (CI [125.29, 128.44] µs) | [+900.33% +915.84% +931.25%] (regressed) | 552.98 µs (CI [545.73, 560.81] µs) | [-4.8764% -2.8778% -0.8853%] (improved, within noise) |
| `5c2c72f` | fix(cam-geom): keep the pieces the arrangement used to drop | 165.87 µs (CI [161.71, 169.90] µs) | (not compared) | 557.91 µs (CI [550.69, 565.56] µs) | (not compared) |
| `4463324` | feat(cam-geom): separate the kernel's resolution from its comparison tolerance | 140.97 µs (CI [138.23, 143.83] µs) | (not compared) | 593.54 µs (CI [580.23, 607.63] µs) | (not compared) |
| `d0d6c2e` | fix(cam-geom): let the retry repair close a gap its own census already found | 156.20 µs (CI [150.17, 163.33] µs) | (not compared) | 579.55 µs (CI [567.15, 595.45] µs) | (not compared) |
| `ce16098` | feat(cam-geom): ship the tolerance floor of one hundredth of a millimetre | 136.32 µs (CI [134.23, 138.48] µs) | (not compared) | 59.65 µs (CI [58.54, 60.84] µs) | (not compared) |
| `30a17ee` (HEAD) | chore(tasks): record the blind characterization of the kicad-synth top-plate (commit subject; HEAD) | 147.75 µs (CI [146.00, 149.43] µs) | [+1046.7% +1064.2% +1081.3%] (regressed) | 59.25 µs (CI [58.05, 60.61] µs) | [-89.985% -89.749% -89.509%] (improved) |

Additional raw points (same session, same host, same commands):
- 3e01cb8 earlier runs (same binary): combine 123.65 µs, 127.57 µs; offset 617.94 µs, 617.65 µs.
- HEAD earlier run (same binary): combine 142.41 µs; offset 60.19 µs.

## Three consecutive runs of the same binary (dispersion)

### ce16098 (commit where `geom/offset_circle` visibly moved)

Same binary, 3 consecutive `cargo bench -p cam-geom --bench kernel -- --noplot` runs in `/var/tmp/wt-ce16098b` (fresh worktree, built once):

| Run | combine mean | offset mean |
|---:|---:|---:|
| 1 | 140.21 µs (CI [137.44, 142.95] µs) | 60.43 µs (CI [59.68, 61.19] µs) |
| 2 | 140.86 µs (CI [138.67, 143.29] µs) | 60.84 µs (CI [59.85, 61.85] µs) |
| 3 | 137.41 µs (CI [135.53, 139.39] µs) | 60.50 µs (CI [59.69, 61.34] µs) |

- combine min-to-max dispersion: (140.86 - 137.41) / 137.41 = **2.51%**.
- offset min-to-max dispersion: (60.84 - 60.43) / 60.43 = **0.68%**.

### 3e01cb8 (baseline-pin commit, same binary, 3 runs)

Runs in `/var/tmp/wt-3e01cb8` (same binary): run 1 mean recovered from criterion `base/estimates.json` after run 2 promoted it; run 2 from console capture; run 3 from `--baseline committed` run.

| Run | combine mean | offset mean |
|---:|---:|---:|
| 1 | 123.65 µs | 617.94 µs |
| 2 | 127.57 µs (CI [124.64, 130.66] µs) | 617.65 µs (CI [594.62, 638.99] µs) |
| 3 | 126.81 µs (CI [125.29, 128.44] µs) | 552.98 µs (CI [545.73, 560.81] µs) |

- combine min-to-max dispersion: (127.57 - 123.65) / 123.65 = **3.17%**.
- offset min-to-max dispersion: (617.94 - 552.98) / 552.98 = **11.75%** (noisier; note run 3 was lower for offset while combine stayed tight).

### HEAD (30a17ee, same binary, 4 runs)

Runs in main worktree (same binary, already built): run 1 plain, run 2 with `--baseline committed`, runs 3-4 plain.

| Run | combine mean | offset mean |
|---:|---:|---:|
| 1 | 142.41 µs (CI [140.63, 144.21] µs) | 60.19 µs (CI [58.94, 61.61] µs) |
| 2 | 147.75 µs (CI [146.00, 149.43] µs) | 59.25 µs (CI [58.05, 60.61] µs) |
| 3 | 148.13 µs (CI [145.92, 150.50] µs) | 62.56 µs (CI [61.50, 63.64] µs) |
| 4 | 147.10 µs (CI [145.26, 149.08] µs) | 61.15 µs (CI [60.18, 62.14] µs) |

- combine min-to-max dispersion: (148.13 - 142.41) / 142.41 = **4.02%**.
- offset min-to-max dispersion: (62.56 - 59.25) / 59.25 = **5.59%**.

## Conclusion (per bench)

### `geom/offset_circle` — moved by `ce16098`

- At 3e01cb8 (baseline pin): **552.98 µs** (change vs committed baseline [-4.88%, -2.88%, -0.89%]) — at the committed baseline on this host.
- At d0d6c2e (parent of ce16098): **579.55 µs** — no movement vs 3e01cb8/baseline.
- At ce16098: **59.65 µs** (3-run means 60.43 / 60.84 / 60.50 µs, dispersion 0.68%) — **~9.7x faster** than d0d6c2e (579.55 µs -> 59.65 µs).
- At HEAD: **59.25 µs** (4-run means 60.19 / 59.25 / 62.56 / 61.15 µs, dispersion 5.59%).

**Attribution:** `ce16098 feat(cam-geom): ship the tolerance floor of one hundredth of a millimetre` is the moving commit. The mechanism is consistent with its diff: `DEFAULT_CHORD` changed 0.001 -> 0.01 and `DEFAULT_EPSILON` 1e-6 -> 0.01, and `OffsetOptions::standard()` / `TolerancePolicy::standard()` use those defaults. The offset_circle bench uses `OffsetOptions::standard()` on a circle; a 10x coarser chord produces far fewer tessellation segments, so offset is much faster. The 3-run dispersion at ce16098 (0.68%) makes the 9.7x step unambiguous.

### `geom/combine_union_rect_overlap` — no single post-pin code commit identified; baseline was already host-mismatched at 3e01cb8

- Committed baseline: **12.497 µs** (pinned by 3e01cb8 as "pre-regression bytes").
- At 3e01cb8 on this reference host (same commit that pinned that baseline): **126.81 µs** (3-run means 123.65 / 127.57 / 126.81 µs, dispersion 3.17%), criterion change **[+900.33% +915.84% +931.25%]** vs the committed baseline. This confirms 3e01cb8's own message: the baseline was not representative of this host at the pin commit.
- Across the sampled src commits on this host: 5c2c72f 165.87 µs, 4463324 140.97 µs, d0d6c2e 156.20 µs, ce16098 136.32 µs, HEAD 147.75 µs (range 126.81–165.87 µs, 30.8% spread across different binaries; per-binary dispersion 2.5–4.0%).
- At HEAD: **147.75 µs** (4-run means 142.41 / 147.75 / 148.13 / 147.10 µs, dispersion 4.02%), criterion change **[+1046.7% +1064.2% +1081.3%]** vs committed baseline.

**Attribution:** I cannot attribute a clean single commit for the combine number. The large "6.6x/11.6x vs baseline" symptom is a **baseline-vs-host mismatch present at the pin commit** (3e01cb8 already +915% on this host), not a code regression introduced between 3e01cb8 and HEAD. The 3e01cb8->HEAD drift on this host is +16.5% (126.81 -> 147.75 µs), which sits near the edge of per-binary noise but is not a clean monotonic step: it rises at 5c2c72f (165.87 µs), falls at 4463324 (140.97 µs), rises at d0d6c2e (156.20 µs), falls at ce16098 (136.32 µs), rises at HEAD (147.75 µs). I did not measure every intermediate commit (I sampled 5c2c72f, 4463324, d0d6c2e, ce16098 and skipped dep-only 74fbd59 and the post-ce16098 boolean fixes listed above). No sampled commit shows a single large regression comparable to the 6.6x headline; the headline is explained by the host-mismatched baseline.

**Caveat (session variance):** 3e01cb8's commit message reported the gate red at +448% for combine on this host (~68.5 µs implied). This session measured 3e01cb8 at ~126.8 µs on the same named host. That 1.85x session-to-session difference means absolute combine numbers are sensitive to environment/session conditions on this host; within this session the per-binary dispersion was small (2.5–4.0%). The offset conclusion is unaffected (0.68% dispersion at the moving commit, 9.7x step).

## Shared-change hypothesis (S3)

The data **does not support** "one shared change moved both benches in opposite directions". `geom/offset_circle` moved by ~9.7x faster at `ce16098` (clear, stable). `geom/combine_union_rect_overlap` did not move at `ce16098` (156.20 µs at parent d0d6c2e -> 136.32 µs at ce16098, i.e. slightly faster in this sample) and was already +915% vs its committed baseline at 3e01cb8 on this host. The combine symptom is explained by a host-mismatched committed baseline pinned at 3e01cb8; the offset symptom is explained by the ce16098 tolerance-floor default change.

## Not done (by task boundary)

- No source changes.
- No `--bless`, no baseline changes.
- No task/index edits.
- No commits, no pushes.
