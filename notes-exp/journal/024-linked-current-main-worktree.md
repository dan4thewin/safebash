# One linked checkout for current native and the C++ experiment

**2026-12-01.** DG asked whether producer work should stay in the separate
parent checkout or use consolidation/worktrees, then approved the linked
integration recommendation with **"proceed"**. The AI prepared and verified
that workspace. This is workspace integration, not implementation of the
JSON producer, independent Rust consumer, or runtime-language migrations.

## Layout and preserved history

The native repository owns the new linked checkout
`~/src/safebash-cpp-work`, branch `cpp-current-main-integration`.
The non-rewriting merge combines:

| Input | Commit |
|---|---|
| Current native main | `85299be94d072227b63c53cdc0bff3f57b4a3b41` |
| Published experiment and accepted roadmap | `6b65b662d1f0138feaefa86ab498070697b11401` |
| Common ancestor | `2fc6a22c328d3f67b431c4f619e3fa8b914d318e` |

The experiment contributes 123 added paths relative to that ancestor; no
path was changed by both histories. Native compiler/runtime/helper sources,
build rules and specs remain identical to current main. The original main
checkout, independent experiment clone, their branches, unrelated `notes/dat`,
and both detached historical reference worktrees are retained. Adoption onto
main and deletion of the old clone are separate, unauthorised operations.

Two experiment-only native task notes accompany `sash-cpp/` and `notes-exp/`:
`q-capture-status-attest-sequence` and `reject-literal-nul-patterns-and-source`.
They retain their authored dispositions and evidence, with bare native
metadata and an explicit historical qualification. Importing them does not
confirm two current bugs, reopen settled policy, or adopt a raw-source NUL ban.
The wider baseline inventory still owns their current-main reconciliation.

Producer code remains under `sash/`; consumer/runtime work remains under
`sash-cpp/`; experiment records remain under `notes-exp/`. Sharing a checkout
does not permit a consumer dependency on compiler internals: the boundary is
still the serialized IR selected by DD16.

## Independent tools and artifacts

The new index was built locally, not copied. A temporary uncompiled Rust
canary was indexed with value 17, automatically refreshed through the normal
`sqlite3` shim after an edit to 18, then removed and verified absent from the
index. It never appeared in the original checkout's index.

Matching root/runtime lockfiles were copied as independent local files and
remain byte-identical to their originals. Their pending tracking/enforcement
task is unchanged. Locked/offline Cargo metadata resolves both target
directories inside this worktree; the runtime remains a separate workspace.
No compiled target directory or installed compiler was substituted.

An independent SQLite backup carries native spec history through row 7814405.
This preserves real comparisons rather than fabricating a baseline. It is
not necessary to make a fresh gate meaningful: current `gate.sh` has an
independent in-memory regression/recovery/new-ID control, including repeated
commit hashes. Historical first-status variation is informational.

The rebuilt reference pair after the ordinary gate:

| Artifact | SHA256 |
|---|---|
| `target/release/sash` | `8a888aaa1cdd6aab5ec19340ae25de7dd216c2c52403ba9364877941f77c3429` |
| `sash-rt/target/release/libsash_rt.a` | `7154f46fba44a2c7575e2e52a0a258bd0ab0aac6b9bb16a0bd50f08bebc93d3d` |

A real CLI compilation under `strace` opened only this worktree's runtime
archive, then produced the independent `Hello, Ada!` golden. This checks the
compiled-in default as well as file placement.

### Hook-setting correction

The initial inspection wrongly inferred inactive native hooks from absent
`.git/hooks/pre-commit` and `.git/hooks/pre-push` files. Native common config
already sets `core.hooksPath=.githooks`; Git resolves those hooks in each
worktree. The old independent experiment clone has no equivalent setting.

The unnecessary worktree-config extension and override added during setup
were removed after proving they were exactly this task's additions. Both
original configuration files returned byte-for-byte to the snapshot before
publication. The new checkout inherits its own executable tracked hooks.
Only the new branch's upstream settings need to be added when publishing.

## Explicit runtime selection and honest pair results

The old `sash-example` target exported `SASH_RT_LIB`, but current native sash
does not use that environment variable. All fifteen compilation sites now
pass the existing mk variable through the compiler's `--runtime-lib` option;
the `SASH` executable is quoted as a single path. README/contributor guidance
uses the current build and distinguishes this mk variable from an environment
selector.

The control ran the actual original target with a nonexistent archive.
It still compiled and ran `greetings` and `job_report` successfully, then
stopped at `stream_report` for an unrelated source refusal. Thus that
nonzero target exit was not evidence that archive selection worked.
The repaired target instead reports the named missing runtime archive before
producing the first executable.

With the actual rebuilt archive, the repaired target again passes the first
two goldens, then stops with:

```text
examples/stream_report.sash: tainted variable person_13 used as an argument to 'echo' without attest (SSA taint backstop)
```

Later source pairs were not reached. This is an observed current-reference
compatibility discrepancy, not yet classified as stale source, intentional
contract change, or native implementation defect. It stays with the open
baseline/inventory owner; no taint bypass, old-compiler fallback or semantic
migration was folded into workspace setup.

## Applicable gates

Cold `mk -p 1 build` took 153 seconds in the new checkout. Its ordinary
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13636 SKIPS=13 mk -p 1 gate` passed:
240/27/20 Rust units, the component/harness/static gates, and both spec modes.
The sweep wrote rows 7814406-7828041: 6947 native and 6689 C, with 13623
passing, 13 existing skips, no failures/new IDs/flips/retirements/ghosts or
plan mismatches. The comparison controls passed; historical variation was
246. The gate took 419 seconds, including the 378-second sweep, and updated
only this worktree's managed status block/history.

`mk -p 1 CXX=g++ BUILD=build/gcc test` took 48 seconds with GCC 9.4.0.
All 73 runtime groups and fifteen handwritten C++ goldens pass; the output
files were also compared independently. Its build ran alongside the cold
native build, not another spec sweep. These are Linux GCC results, not fresh
Clang, sanitizer, fault-campaign, Mac, or generated-code evidence.

The workspace is ready for the remaining baseline inventory. That owner
stays open: operation/fact/owner coverage, its negative control, and complete
source-pair reconciliation are not delivered by combining directories.
All JSON/consumer/runtime-language owners retain their implementation gates.
