title: Generated C++ before and after the readability rehabs
date: 2026-12-13

# Generated C++ before and after the readability rehabs

DG requested a sample safebash program alongside its generated C++ before
the readability rehabilitations and now. The AI authored the small, inert
example below: it constructs a report name and sums 1, 3 and 4, skipping 2.
The filename is only printed; no file is opened and no external command runs.
DG's operational script is not reproduced or executed.

Both translations use **the same checked JSON9 input**, exported once by
the native producer whose executable is unchanged across these increments.
The before consumer is the frozen executable from `8e68f26c`, immediately
before the first rehabilitation, not merely before the last control-flow
change. The current consumer is `c9db3406`, after all four implementation
increments. Neither generated output has been edited or reformatted.

| Default generated output | Before: `8e68f26c` | Now: `c9db3406` |
| --- | ---: | ---: |
| Complete translation unit, lines | 265 | 49 |
| Bytes | 9,002 | 1,649 |
| Numbered `tempN` locals | 25 | 0 |

The source is 14 lines, including blank lines. Both C++ programs and the
native program print exactly:

```text
reports/daily.txt: 8
```

Each terminates with status 0 and empty stderr. The generated programs were
compiled with GCC 9.4.0, C++17 and
`-Wall -Wextra -Wpedantic -Werror`, using the unchanged runtime archive.

## Safebash source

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

## Before the rehabs

This is the complete output, including the generic support definitions
that were copied into every generated file. It is folded for navigation,
not shortened.

<details>
<summary>Before: all 265 generated C++ lines</summary>

```cpp
// Generated from checked sash JSON IR version 9.
#include "sash/runtime.hpp"
#include <limits>

namespace {
std::int64_t last_status = 0;
[[maybe_unused]] std::int64_t last_child_pid = 0;
std::int64_t last_wait_status = -1;
int program_argc = 0;
const char *const *program_argv = nullptr;

[[maybe_unused, noreturn]] void source_failure(std::string_view message, int status) {
    const auto *program = program_argc > 0 ? program_argv[0] : "sash-generated";
    sash::fail_program(sash::detail::report_error(program, message, status));
}

template <typename Body> void source_error_handler(Body &&body) {
    try {
        body();
    } catch (const sash::CommandError &error) {
        source_failure(error.what(), error.status());
    } catch (const sash::SetupError &error) {
        source_failure(error.what(), error.status());
    } catch (const std::regex_error &error) {
        source_failure(error.what(), 2);
    } catch (const std::length_error &) {
        source_failure("value exceeds string capacity", 2);
    }
}

[[maybe_unused]] std::int64_t source_wait(std::int64_t selector = 0) noexcept {
    // Current native source semantics collapse nonpositive selectors to wait-any.
    const auto result = sash::wait_child(selector > 0 ? std::optional{selector} : std::nullopt);
    last_wait_status = sash::outcome_status(result);
    return result.pid;
}

enum class TransferKind { None, Return, Break, Continue };

struct SourceStatus {
    std::int64_t status;
    bool truth;

    SourceStatus(std::int64_t value = 0) : status(value), truth(value == 0) {}
    SourceStatus(std::int64_t value, bool result) : status(value), truth(result) {}
};

struct SourceTransfer {
    TransferKind kind = TransferKind::None;
    std::uint64_t target = 0;
    SourceStatus value;
};

// Source value loops advance an ordinal through the current population, not a saved key.
template <typename Collection> struct SourceValues {
    const Collection &collection;
    std::size_t position = 0;

    SourceValues begin() const { return *this; }
    std::nullptr_t end() const { return nullptr; }
    bool operator!=(std::nullptr_t) const { return position < collection.size(); }
    SourceValues &operator++() {
        ++position;
        return *this;
    }
    auto operator*() const {
        auto entry = collection.begin();
        for (std::size_t index = 0; index < position; ++index) {
            ++entry;
        }
        return entry->second;
    }
};

template <typename Collection> auto source_values(const Collection &collection) {
    return SourceValues<Collection>{collection};
}

template <typename Read> auto source_read(Read &&read) {
    try {
        return read();
    } catch (const sash::SetupError &error) {
        throw sash::SetupError(error, 1);
    }
}

template <typename Require> auto source_require(Require &&require) {
    try {
        return require();
    } catch (const sash::CommandError &error) {
        throw sash::CommandError(1, error.what());
    }
}

template <typename Body>
bool source_redirect(std::initializer_list<sash::Redirect> redirects, Body &&body, bool handled) {
    if (const auto error = sash::try_redirected(redirects, std::forward<Body>(body))) {
        if (handled) {
            last_status = 1;
            return false;
        }
        throw sash::SetupError(*error, 1);
    }
    return true;
}

template <typename Body>
sash::CommandResult source_exec_redirect(const sash::Redirect &redirect, Body &&body) {
    sash::CommandResult result;
    if (const auto error = sash::try_redirected({redirect}, [&] { result = body(); })) {
        return {1, error->what()};
    }
    return result;
}

[[maybe_unused]] sash::CommandResult
source_persistent_redirect(const std::vector<sash::RedirectStep> &steps) {
    if (const auto error = sash::try_redirect_permanently(steps)) {
        return {1, error->what()};
    }
    return {};
}

[[maybe_unused]] std::string source_capture(std::string value) {
    while (!value.empty() && value.back() == '\n') {
        value.pop_back();
    }
    return value;
}

template <typename Body> std::string source_stdout_capture(Body &&body) {
    auto result = sash::try_capture_stdout(std::forward<Body>(body));
    if (const auto *error = std::get_if<sash::SetupError>(&result)) {
        throw sash::SetupError(*error, 1);
    }
    return std::get<std::string>(std::move(result));
}

[[maybe_unused]] std::string source_replacement(std::string_view value) {
    std::string result;
    for (std::size_t i = 0; i < value.size(); ++i) {
        if (value[i] == '\\' && i + 1 < value.size()) {
            const auto next = value[i + 1];
            if (next >= '0' && next <= '9') {
                if (next == '0') {
                    result += "$&";
                } else {
                    // Two digits keep a following literal digit out of the group number.
                    result += "$0";
                    result += next;
                }
                ++i;
                continue;
            }
            if (next == '\\') {
                result += '\\';
                ++i;
                continue;
            }
        }
        if (value[i] == '$')
            result += '$';
        result += value[i];
    }
    return result;
}

[[maybe_unused]] std::string argument(const std::vector<std::string> &values, std::int64_t index) {
    if (index < 1 || static_cast<std::uint64_t>(index) > values.size()) {
        throw sash::CommandError(1, "function argument is absent");
    }
    return values[static_cast<std::size_t>(index - 1)];
}

[[maybe_unused]] void emit_words(const std::vector<std::string> &words, bool newline,
                                 bool checked) {
    std::string output;
    for (std::size_t i = 0; i < words.size(); ++i) {
        if (i != 0)
            output += ' ';
        output += words[i];
    }
    if (newline)
        output += '\n';
    const auto result = sash::try_write(output);
    last_status = result.status;
    if (checked)
        sash::check(result);
}
} // namespace

[[maybe_unused]] static std::string v3_reportx5fdir{};

[[maybe_unused]] static void f5_emitx5freport([[maybe_unused]] const std::vector<std::string>& arguments);

[[maybe_unused]] static void f5_emitx5freport([[maybe_unused]] const std::vector<std::string>& arguments) {
    [[maybe_unused]] SourceTransfer pending;
    [[maybe_unused]] std::int64_t v0_item{};
    [[maybe_unused]] std::string v1_reportx5ffile{};
    [[maybe_unused]] std::int64_t v2_total{};
    [[maybe_unused]] auto temp0 = std::string{};
    [[maybe_unused]] auto temp1 = v3_reportx5fdir;
    temp0 += temp1;
    [[maybe_unused]] auto temp2 = std::string("/daily.txt", 10);
    temp0 += temp2;
    v1_reportx5ffile = temp0;
    v0_item = INT64_C(0);
    v2_total = INT64_C(0);
    [[maybe_unused]] auto temp3 = INT64_C(1);
    v0_item = temp3;
    for (;;) {
         {
            [[maybe_unused]] auto temp4 = v0_item;
            [[maybe_unused]] auto temp5 = INT64_C(4);
            [[maybe_unused]] auto temp6 = std::int64_t(temp4 <= temp5);
            [[maybe_unused]] auto temp7 = temp6 != 0;
            last_status = temp7 ? 0 : 1;
            if (!(temp7)) break;
            [[maybe_unused]] auto temp8 = v0_item;
            [[maybe_unused]] auto temp9 = INT64_C(2);
            [[maybe_unused]] auto temp10 = std::int64_t(temp8 == temp9);
            [[maybe_unused]] auto temp11 = temp10 != 0;
            last_status = temp11 ? 0 : 1;
            if (temp11) {
                goto loop_Continue_18;
            }
            last_status = 0;
            [[maybe_unused]] auto temp12 = v2_total;
            [[maybe_unused]] auto temp13 = v0_item;
            [[maybe_unused]] auto temp14 = sash::add(temp12, temp13);
            v2_total = temp14;
        }
        loop_Continue_18:;
        [[maybe_unused]] auto temp15 = v0_item;
        [[maybe_unused]] auto temp16 = INT64_C(1);
        [[maybe_unused]] auto temp17 = sash::add(temp15, temp16);
        v0_item = temp17;
    }
    last_status = 0;
    [[maybe_unused]] auto temp18 = std::vector<std::string>{};
    [[maybe_unused]] auto temp19 = std::string{};
    [[maybe_unused]] auto temp20 = v1_reportx5ffile;
    temp19 += temp20;
    [[maybe_unused]] auto temp21 = std::string(":", 1);
    temp19 += temp21;
    temp18.push_back(temp19);
    [[maybe_unused]] auto temp22 = v2_total;
    temp18.push_back(std::to_string(temp22));
    emit_words(temp18, true, true);
}

int main(int argc, char** argv) {
    program_argc = argc;
    program_argv = argv;
    return sash::run(argc > 0 ? argv[0] : "sash-generated", {},
        []() -> std::int64_t {
            [[maybe_unused]] SourceTransfer pending;
            [[maybe_unused]] auto temp23 = std::string("reports", 7);
            v3_reportx5fdir = temp23;
            [[maybe_unused]] auto temp24 = std::vector<std::string>{};
            f5_emitx5freport(temp24);
            return last_status;
        },
        nullptr, nullptr);
}
```

</details>

## Now

This is likewise the complete default output, not the hand-written target.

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

## What changed, and what has not

The four increments are visible independently:

- [Shared support](096-readable-oracle-rehabilitation.md) removes the generic
  adapter definitions from the translation unit. They still exist in the
  matching library header; this is moved code, not eliminated semantics.
- [Source names](097-readable-source-names.md) restores `emit_report`,
  `report_dir` and `report_file` instead of identity-prefixed, escaped names.
- [Expression-first emission](098-expression-first-emission.md) turns the
  six-line path construction into one assignment and builds the two output
  arguments directly rather than assembling a temporary vector incrementally.
- [Structured control](099-structured-control-emission.md) preserves the
  C-for header and ordinary `continue`, replacing the infinite loop and
  label routing. The unused function argument vector and pending-transfer
  declarations are gone too.

The resulting algorithm is recognizable, but the output is not yet as spare
as a hand-written example. Macro guards, `[[maybe_unused]]`, entry
initialization, casts, status bookkeeping and the driver remain visible.
Checked integer addition still uses `sash::add`; `source_test` retains the
source status effect rather than replacing it with a bare C++ comparison.

This comparison illustrates the completed increments; it does not close the
[integrated readability review](../tasks/cpp-readable-output-acceptance.md).
That review still needs representative effects, captures, process composition
and cleanup, not just this simple program. No compiler, runtime, consumer or
test-suite implementation changes accompany this journal.

## Provenance

Before: `8e68f26cefe9d855641d22e8300b973f97b7ee5c`.
Now: `c9db340649b2e482a387ffb956ffb6feea5abe98`.
The frozen before executable's hash matches the baseline recorded for the
first rehabilitation. The current executable's hash matches the accepted
structured-control corpus. Both consume the identical exported document;
the native producer, public runtime header and runtime implementation did
not change between those revisions.

The export used `--emit-ir --skip-regex-validation`; both consumers used
the same `--regex-validator` helper. This sample contains no regex, and no
taint bypass was used.

The session's `files/cpp-readable-journal-20261213/` retains `report.sb`,
the single `report.json`, `before.cpp`, `now.cpp`, command output and
`results.json` with exact commands, toolchain and SHA-256 identities.
The journal's three source blocks are byte-for-byte copies of those artifacts.
