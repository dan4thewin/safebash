#ifndef SASH_CPP_SOURCE_HPP
#define SASH_CPP_SOURCE_HPP

// Source-language adapters for generated programs, not the public host-library API.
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

[[maybe_unused]] bool source_test(bool value) noexcept {
    last_status = value ? 0 : 1;
    return value;
}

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

#endif
