title: "Trace runtime and NB notes (trial DD#138)"
date: 2026-12-09

# Trace runtime and NB notes

DG's decisions, recorded in trial
[DD#138](../../notes/decisions/DD138-trace-runtime-and-nb.md): drop the
DD#32 branch trace and `SASH_TRACE`; make `--trace` link a debug runtime
that records what would otherwise need strace; add `NB`, a `:`-like note that
leaves status untouched and writes only to the trace sink; refuse `NB`
without `--trace`; keep it from separating a capture and its attest; record
to fd 99 if open at launch, otherwise to a unique `/tmp` file; best effort;
native only; a time value in each record; and, for now, no NB on the wire.
The AI implemented it on `trace-augmentor-experiment` and chose the
reversible details listed in the DD.

## What changed

- Compiler: `BuiltinCmd::Nb` with an answer at every total site; a
  `trace_notes` module for admission (SB5110-SB5112) and stripping; native
  lowering through `sash_trace_begin/part/end`; `$?` and latch transparency
  in the status checker, including ahead of a handling branch's first
  statement; `--trace` as a native-only option selecting the trace archive;
  the embedded IR prepared from the note-free program. The old branch-trace
  codegen, interning and `sash_trace_flag` import are removed.
- Runtime: a `trace` Cargo feature and `src/trace.rs`; hooks in fork, exec,
  both waits, chdir and shutdown; sink selection in `sash_startup` before
  descriptor binding; two fd-flag wrappers in the syscall shim.
- Build/tests: `mk build` builds the trace archive; `spec/trace.sh` now holds
  `nb.1`-`nb.20`; the runtime ABI control links the trace archive and checks
  a startup record; two ICE tests pin NB's absence from the C and IR emitters.
- Docs: DD#138; DD#32 revised in place (embedding clause kept); struck
  branch-trace claims in DD#66, DD#95 and DD#107; manual page and GUIDE.

## Evidence

- A sash-native probe shows fork, child exec with argv, reap with exit and
  signal, cd, exit and notes, to an inherited fd 99 and to the private file.
- Reversion controls, one mechanism at a time, each turned its spec red:
  status/latch transparency (nb.11), branch-first transparency (nb.10),
  dead-variable exception (nb.8), standalone check (nb.4), fd 99 check
  (nb.5), close-on-exec (nb.19) and the truncation mark (nb.17). In the two
  runtime controls nb.5 was also red because the compiler from the preceding
  control was still built; both trees were restored and rebuilt.
- The first gate failed in `runtime-abi-test`: its startup control read the
  removed `sash_trace_flag`. The control now writes a note through the trace
  runtime and requires the record on fd 99; disabling the trace startup step
  turned it red, and restoring it turned it green.
- `NEW=20 RETIRED=5 mk -p 1 gate`: GATE PASS. 13,801 checks (native 7,037,
  C 6,764), none failing, the same 22 skips, 20 first-ever ids (`nb.*`),
  5 retired (`tr.1`-`tr.5`), no flips, rowids 8501136-8514936 of this
  worktree's own history. The gate's mk-status rewrite of the combined
  `notes/status.md` was reverted; that file remains with the parent.
- The first commit attempt failed the complexity hook on five touched
  functions. Notes now pass through the existing leaf/latch helpers rather
  than a separate branch in `check_dq_stmt`, and the other four each lost one
  helper's worth of logic. The gate was rerun after that refactor:
  `NEW=0 RETIRED=0`, GATE PASS, 13,801 checks, no flips, rowids
  8514937-8528737.

## Not done

- The augmentor still writes `write … >&2`; switching it to `NB` follows.
- NB on the wire ([task](../../notes/tasks/trace-nb-wire-representation.md))
  and ARM QEMU staging ([task](../../notes/tasks/trace-runtime-qemu-staging.md))
  are backlogged. No coverage, ARM or QEMU run was made.
