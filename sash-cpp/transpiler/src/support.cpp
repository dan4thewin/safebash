// Generated from checked sash JSON IR version 6.
#include "sash/runtime.hpp"
#include <limits>

namespace {
std::int64_t last_status = 0;
int program_argc = 0;
const char* const* program_argv = nullptr;

[[maybe_unused]] std::string source_capture(std::string value) {
    while (!value.empty() && value.back() == '\n') {
        value.pop_back();
    }
    return value;
}

[[maybe_unused]] std::string argument(const std::vector<std::string>& values,
                                     std::int64_t index) {
    if (index < 1 || static_cast<std::uint64_t>(index) > values.size()) {
        throw sash::CommandError(1, "function argument is absent");
    }
    return values[static_cast<std::size_t>(index - 1)];
}

[[maybe_unused]] void emit_words(const std::vector<std::string>& words, bool newline, bool checked) {
    std::string output;
    for (std::size_t i = 0; i < words.size(); ++i) {
        if (i != 0) output += ' ';
        output += words[i];
    }
    if (newline) output += '\n';
    const auto result = sash::try_write(output);
    last_status = result.status;
    if (checked) sash::check(result);
}
} // namespace
