title: Integrated readable-output acceptance
date: 2026-12-13

# Integrated readable-output acceptance

DG requested the next rehabilitation and the sample's generated C++ in the
next journal. This completes the
[acceptance owner](../tasks/cpp-readable-output-acceptance.md) and
[rehabilitation coordinator](../tasks/cpp-readable-oracle-output.md) on
`cpp-current-main-integration`. The AI implemented the remaining reader
rendering correction and acceptance assertions. DG's requirement remains
the governing standard: ordinary generated C++ is both a portable program
and a human-comprehensible oracle.

## Integrated review

The review uses actual default translations and independent execution
expectations, not hand-edited C++ or a line-count pass criterion.
The hand-written [examples](../../sash-cpp/examples/) remain the style model;
their older source contracts are not silently substituted for current rules.

| Representative cases | Required shape and retained obligations |
| --- | --- |
| `readable-report`, `readable-expressions` | Direct path/composition, fixed argument lists, recognizable named calls and checked arithmetic; earlier values survive later effects. |
| `source-names`, `source-name-scopes` | Source spellings within checked lexical ownership, with necessary keyword/header/helper collision protection. |
| `readable-control`, `control-header-effects` | Natural signatures, branches and loop headers; effectful/lazy setup remains at the reached evaluation point. |
| `control-counted` | Direct ordinary transfers, but explicit routing where a counted destination or callback boundary requires it. |
| `readers`, `reader-stdin`, `reader-header-scratch` | Direct simple conditions/streaming headers, executed discarded reads, per-attempt scratch renewal and owned reader cleanup. |
| Collection, operand, capture, pipeline and redirect fixtures | Typed storage, counted bytes, completed publication, child-local evaluation and ordered resource lifetimes remain visible rather than being removed for appearance. |

The report already met its target after the preceding four increments.
Its complete output remains 49 lines and 1,649 bytes, with no numbered
`tempN` locals, against 265 lines, 9,002 bytes and 25 such locals before
rehabilitation. This increment makes it a permanent generated fixture and
pins its natural function/call, path expression, C-for, selection, checked
accumulation and fixed output arguments. It does not claim another reduction.

The review did find unnecessary reader-result materialization. Simple
`if (sash::readline(local_line))` and lexical streaming-loop headers now use
the same reader-value path as other consumers. An ordered `Value` can render
directly when no setup statements are needed. Scratch construction and bulk
batch publication still emit setup at each attempt, retaining a wrapper when
necessary rather than hoisting that work out of a loop.

The shared discard helper now handles ordered values generally, not only
arithmetic. A discarded reader verdict must still execute its read.
Forwarding retains the separate full numeric status and Boolean truth.
Redirect restoration, reader close/wait and pending-transfer processing
remain on their existing paths. There is no new runtime API or wire format.

## Coupled native repair

The scratch-reader fixture exposed native/C scalar-value `read` conditions
using a stale Boolean result. `SplitValue` did not publish the current
input's truth and was missing from the shared condition-status classifier.
That omission also let a condition consume an earlier external command's
failure check.

Both backends now derive truth from the counted input length, and the shared
classifier recognizes `SplitValue`. This implements DD99's existing rule:
this attempt's input determines truth, not the accumulated destination.
NUL-only input is nonempty; empty input is false even when an ordinary array
retains prior contents. Scratch renewal remains independent.
[Native journal 697](../../notes/journal/697-scalar-reader-condition-verdicts.md)
records the repair and its three dual-mode specs.

## The accepted sample

This is the same inert program as
[journal 100](100-readable-cpp-before-and-after.md), now tracked as
[`readable-report.sb`](../../sash-cpp/tests/generated/readable-report.sb).
It only constructs and prints a filename; it opens no file and runs no
external command. DG's operational script is neither reproduced nor executed.

```sh
str report_dir=reports

fn emit_report {
    str report_file="$report_dir/daily.txt"
    int item=0
    int total=0
    for (( item=1; item<=4; item+=1 )) {
        if (( item == 2 )) { continue }
        (( total += item ))
    }
    echo "$report_file:" $total
}

emit_report
```

The following is the complete accepted default C++, without manual
reformatting or omitted support scaffolding. Its bytes match journal 100's
post-rehabilitation translation and the fresh accepted corpus.

```cpp
// Generated from checked sash JSON IR version 9.
#include "sash/source.hpp"

// Header macros must not rewrite source identifiers.
#undef emit_report
#undef item
#undef report_dir
#undef report_file
#undef total

namespace sash_generated {
    [[maybe_unused]] static std::string report_dir{};

    [[maybe_unused]] static void emit_report();

    [[maybe_unused]] static void emit_report() {
        [[maybe_unused]] std::int64_t item{};
        [[maybe_unused]] std::string report_file{};
        [[maybe_unused]] std::int64_t total{};
        report_file = (report_dir + std::string("/daily.txt", 10));
        item = INT64_C(0);
        total = INT64_C(0);
        for (item = INT64_C(1); source_test((std::int64_t(item <= INT64_C(4))) != 0); item = sash::add(item, INT64_C(1))) {
            if (source_test((std::int64_t(item == INT64_C(2))) != 0)) {
                continue;
            }
            last_status = 0;
            total = sash::add(total, item);
        }
        last_status = 0;
        emit_words(std::vector<std::string>{(report_file + std::string(":", 1)), std::to_string(total)}, true, true);
    }

    int script_main(int argc, char** argv) {
        program_argc = argc;
        program_argv = argv;
        return sash::run(argc > 0 ? argv[0] : "sash-generated", {},
            []() -> std::int64_t {
                report_dir = std::string("reports", 7);
                ::sash_generated::emit_report();
                return last_status;
            },
            nullptr, nullptr);
    }
} // namespace sash_generated

int main(int argc, char** argv) {
    return sash_generated::script_main(argc, argv);
}
```

Both generated C++ and native execution print exactly
`reports/daily.txt: 8` followed by a newline, with status 0 and empty stderr.
The namespace, header-macro protection, initialized locals, counted strings,
checked addition and source-status bookkeeping remain deliberate machinery.
Readability does not require removing those contracts.

## Controls and acceptance

The frozen pre-rehabilitation consumer fails both new shape groups: the
report loses its natural signature, and the reader condition is unnecessarily
materialized. The immediately preceding consumer passes the report group
but fails the reader-header group. The final consumer passes both.
Assertions do not pin incidental temporary numbers.

Five independently compiled controls detect the following failures:

| Regressed mechanism | Observed failing cases |
| --- | --- |
| Omit scratch renewal in a direct header | `reader-header-scratch` |
| Drop execution of a discarded read | `reader-stdin` |
| Omit `SplitValue` from the condition classifier | `readval.3`, native and C |
| Remove native current-input truth | `readval.1` and `.2`, native only |
| Remove C current-input truth | `readval.1` and `.2`, C only |

The initial discarded-read prediction also named `readers`; its observed
failure set contained only `reader-stdin`. That mismatch remains archived;
the corrected control predicts and confirms the actual set. Private source
and product restorations are verified. Original native/C binaries fail all
three new `readval` specs, while each repaired wordsplit file passes 155 checks.

The fresh Linux GCC 9.4.0/C++17 campaign uses new corpus/build directories:
160 source fixtures, 246 generated executions, 245 native comparisons,
307 consumer-boundary groups, 106 runtime groups and four helper I/O controls.
The initial boundary prediction was 305; the two new fixtures also register
positive groups automatically, making 303 + 2 explicit + 2 automatic = 307.
The discrepancy is accounted for rather than hidden by changing a test count.
All 480 current payload hashes, 474 predecessor payload hashes and nine
runtime-source identities are verified.

The ordinary native gate passes
`NEW=6 FLIPS=0 RETIRED=0 TOTAL=13859 SKIPS=22` at rows
8749718-8763576: 7,066 native and 6,793 C checks, 13,837 passing and the same
22 skips. All 13,853 preceding identities remain present with unchanged
status. Rust unit counts are 309/27/20. The new mode IDs are exactly
`readval.1` through `.3` in native and C.

Evidence is retained in the session's
`files/cpp-readable-acceptance-20261213/`: frozen products, shape controls,
compiled controls and restoration records, accepted corpus identities and
the native/C++ campaign logs. The existing shared-gate lock is preserved.
The independently active main checkout is not modified.

## Remaining boundaries

This closes readability rehabilitation for the documented subset, not the
[language-completion owner](../tasks/cpp-language-completion.md).
The JSON9 seam, upstream validity checks and source/runtime ownership remain.
Generated signals, immediate failure-unit timing, ERR attempts and
`notes-exp/` consolidation are separate unfinished work. No renewed Clang,
Apple, sanitizer or coverage campaign is claimed by this Linux acceptance.
