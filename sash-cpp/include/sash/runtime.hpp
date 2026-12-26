#ifndef SASH_CPP_RUNTIME_HPP
#define SASH_CPP_RUNTIME_HPP

#include <array>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <functional>
#include <initializer_list>
#include <iterator>
#include <map>
#include <new>
#include <optional>
#include <regex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

namespace sash {

struct CommandResult {
    int status = 0;
    std::string diagnostic;

    [[nodiscard]] bool success() const noexcept { return status == 0; }
};

class CommandError final : public std::runtime_error {
  public:
    CommandError(int status, std::string diagnostic);
    [[nodiscard]] int status() const noexcept { return status_; }

  private:
    int status_;
};

class SetupError final : public std::system_error {
  public:
    SetupError(std::error_code error, std::string_view operation, int status = 2);
    SetupError(const SetupError &error, int status) noexcept;
    [[nodiscard]] int status() const noexcept { return status_; }

  private:
    int status_;
};

enum class ArithmeticFault { Overflow, DivisionByZero, NegativeShiftCount };

class ArithmeticError final : public std::exception {
  public:
    explicit ArithmeticError(ArithmeticFault fault) noexcept;
    [[nodiscard]] ArithmeticFault fault() const noexcept { return fault_; }
    [[nodiscard]] const char *what() const noexcept override;

  private:
    ArithmeticFault fault_;
};

struct ProcessExit {
    int status = 0;
};

struct ProcessSignal {
    int number = 0;
};

struct WaitResult {
    std::int64_t pid;
    std::variant<ProcessExit, ProcessSignal, std::error_code> outcome;
};

struct ProcessResult {
    std::string executable;
    std::variant<ProcessExit, ProcessSignal, SetupError> outcome;

    [[nodiscard]] bool success() const noexcept {
        const auto *exit = std::get_if<ProcessExit>(&outcome);
        return exit != nullptr && exit->status == 0;
    }
};

struct Command {
    std::string executable;
    std::vector<std::string> arguments;
};

struct Stage;
struct Redirect;
namespace detail {
struct StageState;
[[noreturn]] void run_stage(const Stage &stage, StageState &state) noexcept;
} // namespace detail

class StageContext {
  public:
    void redirect(const Redirect &redirect) const;
    [[noreturn]] void exec(std::string_view executable,
                           const std::vector<std::string> &arguments = {}) const;

  private:
    friend void detail::run_stage(const Stage &, detail::StageState &) noexcept;
    explicit StageContext(detail::StageState &state) noexcept : state_(state) {}
    detail::StageState &state_;
};

enum class StageMark { None, Discard, Negate };

struct Stage {
    std::string name;
    std::function<std::int64_t(const StageContext &)> body;
    StageMark mark = StageMark::None;
};

enum class RedirectOp { Read, Write, Append, ReadWrite, Duplicate };

struct Redirect {
    int fd = 1;
    RedirectOp op = RedirectOp::Write;
    std::string path;
    int source = -1;

    [[nodiscard]] static Redirect read(std::string_view path, int fd = 0);
    [[nodiscard]] static Redirect write(std::string_view path, int fd = 1);
    [[nodiscard]] static Redirect append(std::string_view path, int fd = 1);
    [[nodiscard]] static Redirect read_write(std::string_view path, int fd = 0);
    [[nodiscard]] static Redirect duplicate(int destination, int source);
};

struct RedirectStep {
    int fd;
    std::function<Redirect()> evaluate;
};

enum class PipelineErrorOrigin { Parent, Child };

struct PipelineSetupError {
    std::size_t stage;
    SetupError error;
    PipelineErrorOrigin origin = PipelineErrorOrigin::Parent;
};

struct PipelineResult {
    // Empty slots are unstarted stages, not successful exits.
    std::vector<std::optional<ProcessResult>> stages;
    std::vector<PipelineSetupError> setup_errors;
    // An empty mark vector denotes an unmarked pipeline.
    std::vector<StageMark> marks{};

    [[nodiscard]] bool success() const noexcept;
};

struct PipelineCapture {
    // Exact bytes, including NUL and final newlines; failed outcomes do not erase them.
    std::string output;
    PipelineResult pipeline;
};

enum class ShutdownReason { Completed, ExplicitExit, Failure, Signal };

struct Shutdown {
    ShutdownReason reason = ShutdownReason::Completed;
    std::int64_t status = 0;
    int signal = 0;
};

struct ExitRequest {
    std::int64_t status;
    int signal = 0;
};

enum class SignalDisposition { Ignore, Default, Flag, Exit };

[[noreturn]] void exit_program(std::int64_t status = 0);
[[noreturn]] void fail_program(std::int64_t status = 1);
[[noreturn]] void exec_program(std::string_view executable,
                               const std::vector<std::string> &arguments = {});
void signal(int number, SignalDisposition disposition);
[[nodiscard]] int signum() noexcept;
void clear_signum() noexcept;
void checkpoint(bool deferred = false);

void check(const CommandResult &result);
void check(const ProcessResult &result);
void check(const PipelineResult &result);
[[nodiscard]] int outcome_status(const ProcessResult &result);
[[nodiscard]] int outcome_status(const PipelineResult &result);
[[nodiscard]] int outcome_status(const WaitResult &result) noexcept;
// Omission waits for any child; an explicit selector has waitpid semantics.
[[nodiscard]] WaitResult wait_child(std::optional<std::int64_t> selector = std::nullopt) noexcept;
// Returns the child PID without a completion owner or implicit wait.
[[nodiscard]] std::int64_t spawn(const Stage &job);
[[nodiscard]] ProcessResult try_execute(std::string_view executable,
                                        const std::vector<std::string> &arguments = {});
void execute(std::string_view executable, const std::vector<std::string> &arguments = {});
[[nodiscard]] PipelineCapture try_capture_pipeline(const std::vector<Command> &commands);
[[nodiscard]] std::string capture_pipeline(const std::vector<Command> &commands);
[[nodiscard]] PipelineResult try_run_stages(const std::vector<Stage> &stages);
[[nodiscard]] PipelineCapture try_capture_stages(const std::vector<Stage> &stages);
[[nodiscard]] CommandResult try_write(std::string_view bytes, int fd = 1);
void write(std::string_view bytes, int fd = 1);
[[nodiscard]] CommandResult try_close(int fd);
void close(int fd);
[[nodiscard]] std::optional<SetupError>
try_redirect_permanently(std::initializer_list<Redirect> redirects);
// Evaluate each target only after preceding redirects succeed; operand failures escape.
[[nodiscard]] std::optional<SetupError>
try_redirect_permanently(const std::vector<RedirectStep> &steps);
void redirect_permanently(std::initializer_list<Redirect> redirects);
[[nodiscard]] CommandResult try_echo(std::initializer_list<std::string_view> words);
void echo(std::initializer_list<std::string_view> words);
[[nodiscard]] std::regex compile_regex(std::string_view pattern);
[[nodiscard]] bool is_regex(std::string_view pattern);

[[nodiscard]] std::int64_t add(std::int64_t left, std::int64_t right);
[[nodiscard]] std::int64_t sub(std::int64_t left, std::int64_t right);
[[nodiscard]] std::int64_t mul(std::int64_t left, std::int64_t right);
[[nodiscard]] std::int64_t neg(std::int64_t value);
[[nodiscard]] std::int64_t div(std::int64_t left, std::int64_t right);
[[nodiscard]] std::int64_t mod(std::int64_t left, std::int64_t right);
[[nodiscard]] std::int64_t pow(std::int64_t base, std::int64_t exponent);
[[nodiscard]] std::int64_t shl(std::int64_t value, std::int64_t count);
[[nodiscard]] std::int64_t shr(std::int64_t value, std::int64_t count);
[[nodiscard]] std::optional<std::int64_t> parse_int(std::string_view text) noexcept;
[[nodiscard]] bool is_int(std::string_view text) noexcept;
[[nodiscard]] std::int64_t int_or(std::string_view text, std::int64_t fallback) noexcept;
[[nodiscard]] std::optional<std::string> getenv(std::string_view name);
[[nodiscard]] std::optional<std::string> lookup_env(std::string_view name);
[[nodiscard]] std::int64_t strlen(std::string_view text);
[[nodiscard]] std::string substring(std::string_view text, std::int64_t offset,
                                    std::optional<std::int64_t> length = std::nullopt);
[[nodiscard]] std::string toupper(std::string_view text);
[[nodiscard]] std::string tolower(std::string_view text);
[[nodiscard]] bool is_print(std::string_view text) noexcept;
[[nodiscard]] bool is_graph(std::string_view text) noexcept;
[[nodiscard]] bool is_cpath(std::string_view text) noexcept;
[[nodiscard]] std::string basename(std::string_view text);
[[nodiscard]] std::string dirname(std::string_view text);

enum class FileTest {
    Exists,
    Regular,
    Directory,
    Readable,
    Writable,
    Executable,
    Nonempty,
    Symlink,
    Character,
    Fifo,
    Sticky,
    Block,
    Setgid,
    Setuid,
    GroupOwner,
    UserOwner,
    Socket,
    ModifiedSinceRead
};
[[nodiscard]] bool file_test(FileTest test, std::string_view path);
[[nodiscard]] bool file_newer(std::string_view left, std::string_view right);
[[nodiscard]] bool file_same(std::string_view left, std::string_view right);
[[nodiscard]] CommandResult try_chdir(std::string_view path);
[[nodiscard]] std::string getcwd();

struct PathResult {
    std::string path;
    CommandResult result;
};
[[nodiscard]] PathResult try_getcwd();
[[nodiscard]] PathResult try_mkdtemp(std::string_view parent = "/tmp");

template <typename T> using Array = std::map<std::int64_t, T>;
template <typename T> using Map = std::map<std::string, T>;

struct SelectionResult {
    Array<std::string> values;
    CommandResult result;
};
[[nodiscard]] SelectionResult try_glob(const std::vector<std::string> &patterns);
[[nodiscard]] SelectionResult try_rglob(std::string_view directory,
                                        const std::vector<std::string> &patterns);

[[nodiscard]] bool match(std::string_view subject, const std::regex &pattern);
struct RegexText {
    std::string text;
    bool matched;
};
[[nodiscard]] RegexText match_result(std::string_view subject, const std::regex &pattern);
[[nodiscard]] std::string match_text(std::string_view subject, const std::regex &pattern);
[[nodiscard]] bool match(std::string_view subject, const std::regex &pattern,
                         Array<std::string> &target);
[[nodiscard]] bool matchall(std::string_view subject, const std::regex &pattern,
                            Array<std::string> &target);
[[nodiscard]] std::string sub(std::string_view subject, const std::regex &pattern,
                              std::string_view replacement);
[[nodiscard]] std::string gsub(std::string_view subject, const std::regex &pattern,
                               std::string_view replacement);
[[nodiscard]] RegexText sub_result(std::string_view subject, const std::regex &pattern,
                                   std::string_view replacement);
[[nodiscard]] RegexText gsub_result(std::string_view subject, const std::regex &pattern,
                                    std::string_view replacement);

[[nodiscard]] Array<std::string> argv(int count, const char *const *arguments,
                                      std::int64_t start = 0);
[[nodiscard]] std::optional<std::string> lookup_arg(int count, const char *const *arguments,
                                                    std::int64_t index);
[[nodiscard]] std::string arg(int count, const char *const *arguments, std::int64_t index);
[[nodiscard]] std::string arg(int count, const char *const *arguments, std::int64_t index,
                              std::string_view fallback);
[[nodiscard]] Array<std::string> read(std::string_view source);
[[nodiscard]] Array<std::string> read(int fd = 0);
[[nodiscard]] bool readline(std::string &target, int fd = 0);
[[nodiscard]] std::string read_file(std::string_view path);

namespace detail {
void check_key(std::int64_t index);
inline void check_key(const std::string &) noexcept {}
std::int64_t collection_count(std::size_t size);
std::string argument_text(std::string_view value);
std::string argument_text(std::int64_t value);
[[noreturn]] void required_failure(std::string_view message);
inline bool is_zero(const std::string &value) noexcept { return value.empty(); }
inline bool is_zero(std::int64_t value) noexcept { return value == 0; }
} // namespace detail

template <typename Key, typename T>
[[nodiscard]] T cell(const std::map<Key, T> &collection,
                     const typename std::map<Key, T>::key_type &key) {
    detail::check_key(key);
    const auto found = collection.find(key);
    return found == collection.end() ? T{} : found->second;
}

template <typename Key, typename T>
void set_cell(std::map<Key, T> &collection, const typename std::map<Key, T>::key_type &key,
              typename std::map<Key, T>::mapped_type value) {
    detail::check_key(key);
    collection.insert_or_assign(key, std::move(value));
}

template <typename Key, typename T>
void unset(std::map<Key, T> &collection, const typename std::map<Key, T>::key_type &key) {
    detail::check_key(key);
    collection.erase(key);
}

template <typename Key, typename T>
[[nodiscard]] std::int64_t len(const std::map<Key, T> &collection) {
    return detail::collection_count(collection.size());
}

template <typename T> void append_batch(Array<T> &collection, Array<T> batch) {
    if (batch.empty()) {
        return;
    }
    detail::check_key(batch.begin()->first);
    if (!collection.empty()) {
        detail::check_key(collection.begin()->first);
    }
    const auto count = len(batch);
    auto index = collection.empty() ? 0 : add(collection.rbegin()->first, 1);
    (void)add(index, count - 1);
    // Integer-keyed node transfers allocate nothing and cannot throw after this point.
    for (auto remaining = count; remaining > 0; --remaining) {
        auto entry = batch.extract(batch.begin());
        entry.key() = index;
        collection.insert(std::move(entry));
        if (remaining > 1) {
            ++index;
        }
    }
}

template <typename Key, typename T, typename Build>
void construct_fresh(std::map<Key, T> &collection, Build &&build) {
    static_assert(std::is_same_v<std::invoke_result_t<Build>, std::map<Key, T>>,
                  "a scratch constructor must return an owned collection of the same type");
    collection.clear();
    auto batch = std::invoke(std::forward<Build>(build));
    collection.swap(batch);
}

namespace detail {

template <typename Key, typename T, bool Keys> class LiveRange {
    using Collection = std::map<Key, T>;

  public:
    struct Sentinel {};

    class Iterator {
      public:
        explicit Iterator(const Collection &collection) : collection_(&collection) {
            select(collection.begin());
        }

        [[nodiscard]] bool operator!=(Sentinel) const noexcept { return key_.has_value(); }

        [[nodiscard]] auto operator*() const {
            if constexpr (Keys) {
                return *key_;
            } else {
                return collection_->at(*key_);
            }
        }

        Iterator &operator++() {
            select(collection_->upper_bound(*key_));
            return *this;
        }

      private:
        void select(typename Collection::const_iterator next) {
            if (next == collection_->end()) {
                key_.reset();
            } else {
                check_key(next->first);
                key_ = next->first;
            }
        }

        const Collection *collection_;
        // A body may erase its current cell; no iterator or cell reference survives it.
        std::optional<Key> key_;
    };

    explicit LiveRange(const Collection &collection) noexcept : collection_(collection) {}
    [[nodiscard]] Iterator begin() const { return Iterator(collection_); }
    [[nodiscard]] Sentinel end() const noexcept { return {}; }

  private:
    const Collection &collection_;
};

} // namespace detail

template <typename Key, typename T> [[nodiscard]] auto values(const std::map<Key, T> &collection) {
    return detail::LiveRange<Key, T, false>(collection);
}

template <typename Key, typename T> auto values(const std::map<Key, T> &&) = delete;

template <typename T> [[nodiscard]] auto keys(const Map<T> &collection) {
    return detail::LiveRange<std::string, T, true>(collection);
}

template <typename T> auto keys(const Map<T> &&) = delete;

template <typename T> [[nodiscard]] Array<T> array_from_values(const std::vector<T> &values) {
    (void)detail::collection_count(values.size());
    Array<T> result;
    std::int64_t index = 0;
    for (const auto &value : values) {
        result.emplace(index++, value);
    }
    return result;
}

template <typename T>
[[nodiscard]] Array<T> slice(const Array<T> &source, std::int64_t start,
                             std::optional<std::int64_t> count = std::nullopt) {
    if (start < 0 || (count && *count < 0)) {
        throw CommandError(1, "slice bounds must be nonnegative");
    }
    (void)len(source);
    auto current = source.begin();
    while (current != source.end() && start > 0) {
        ++current;
        --start;
    }
    Array<T> result;
    std::int64_t index = 0;
    while (current != source.end() && (!count || *count > 0)) {
        result.emplace(index++, current->second);
        ++current;
        if (count) {
            --*count;
        }
    }
    return result;
}

template <typename T> [[nodiscard]] Array<std::string> snapshot_keys(const Map<T> &collection) {
    (void)len(collection);
    Array<std::string> result;
    std::int64_t index = 0;
    for (auto key : keys(collection)) {
        result.emplace(index++, std::move(key));
    }
    return result;
}

template <typename Key, typename T>
[[nodiscard]] std::string join(const std::map<Key, T> &collection,
                               std::string_view separator = " ") {
    std::string result;
    bool first = true;
    for (const auto value : values(collection)) {
        if (!first && !separator.empty()) {
            result.append(separator.data(), separator.size());
        }
        first = false;
        result += detail::argument_text(value);
    }
    return result;
}

template <typename T, typename Fallback>
[[nodiscard]] T default_value(T value, Fallback &&fallback) {
    static_assert(std::is_same_v<T, std::string> || std::is_same_v<T, std::int64_t>,
                  "dispositions take a string or a 64-bit integer");
    return detail::is_zero(value) ? T(std::invoke(std::forward<Fallback>(fallback)))
                                  : std::move(value);
}

template <typename T, typename Message> [[nodiscard]] T required_value(T value, Message &&message) {
    static_assert(std::is_same_v<T, std::string> || std::is_same_v<T, std::int64_t>,
                  "dispositions take a string or a 64-bit integer");
    if (detail::is_zero(value)) {
        detail::required_failure(std::invoke(std::forward<Message>(message)));
    }
    return value;
}

template <typename Message>
[[nodiscard]] std::int64_t int_required(std::string_view text, Message &&message) {
    const auto value = parse_int(text);
    if (!value) {
        detail::required_failure(std::invoke(std::forward<Message>(message)));
    }
    return *value;
}

inline void append_argument(std::vector<std::string> &arguments, std::string_view value) {
    arguments.push_back(detail::argument_text(value));
}

inline void append_argument(std::vector<std::string> &arguments, std::int64_t value) {
    arguments.push_back(detail::argument_text(value));
}

inline void append_elided(std::vector<std::string> &arguments, std::string_view value) {
    if (!value.empty()) {
        append_argument(arguments, value);
    }
}

inline void append_elided(std::vector<std::string> &arguments, std::int64_t value) {
    if (value != 0) {
        append_argument(arguments, value);
    }
}

template <typename Key, typename T>
void append_splat(std::vector<std::string> &arguments, const std::map<Key, T> &collection) {
    std::vector<std::string> words;
    words.reserve(collection.size());
    for (const auto value : values(collection)) {
        append_argument(words, value);
    }
    arguments.insert(arguments.end(), std::make_move_iterator(words.begin()),
                     std::make_move_iterator(words.end()));
}

template <typename Key, typename T, typename Fallback>
void append_splat_or(std::vector<std::string> &arguments, const std::map<Key, T> &collection,
                     Fallback &&fallback) {
    if (collection.empty()) {
        append_argument(arguments, std::invoke(std::forward<Fallback>(fallback)));
    } else {
        append_splat(arguments, collection);
    }
}

template <typename Key, typename T, typename Message>
void append_splat_required(std::vector<std::string> &arguments, const std::map<Key, T> &collection,
                           Message &&message) {
    if (collection.empty()) {
        detail::required_failure(std::invoke(std::forward<Message>(message)));
    }
    append_splat(arguments, collection);
}

namespace detail {

template <typename T, typename Odd> Map<T> pair_map(const Array<T> &collection, Odd &&odd) {
    Map<T> result;
    std::optional<T> pending;
    for (const auto value : values(collection)) {
        if (!pending) {
            pending = value;
        } else {
            result.insert_or_assign(argument_text(*pending), value);
            pending.reset();
        }
    }
    if (pending) {
        if (auto key = std::invoke(std::forward<Odd>(odd))) {
            result.insert_or_assign(std::move(*key), std::move(*pending));
        }
    }
    return result;
}

} // namespace detail

template <typename T> [[nodiscard]] Map<T> map_pairs_elided(const Array<T> &collection) {
    return detail::pair_map(collection, [] { return std::optional<std::string>{}; });
}

template <typename T, typename Fallback>
[[nodiscard]] Map<T> map_pairs_or(const Array<T> &collection, Fallback &&key) {
    return detail::pair_map(collection, [&] {
        return std::optional<std::string>(std::invoke(std::forward<Fallback>(key)));
    });
}

template <typename T, typename Message>
[[nodiscard]] Map<T> map_pairs_required(const Array<T> &collection, Message &&message) {
    return detail::pair_map(collection, [&]() -> std::optional<std::string> {
        detail::required_failure(std::invoke(std::forward<Message>(message)));
    });
}

class LineReader;

namespace detail {
void consume_lines(int fd, const std::function<void(LineReader &)> &body);
ProcessResult read_from(std::string_view executable, const std::vector<std::string> &arguments,
                        const std::function<void(LineReader &)> &body);
PipelineResult read_pipeline(const std::vector<Command> &commands,
                             const std::function<void(LineReader &)> &body);
PipelineResult read_stages(const std::vector<Stage> &stages,
                           const std::function<void(LineReader &)> &body);
std::string capture_buffer(const std::function<void()> &body);
std::string capture_stdout(const std::function<void()> &body);
std::variant<std::string, SetupError> try_capture_stdout(const std::function<void()> &body);
void redirected(std::initializer_list<Redirect> redirects, const std::function<void()> &body);
std::optional<SetupError> try_redirected(std::initializer_list<Redirect> redirects,
                                         const std::function<void()> &body);
int report_error(std::string_view program, std::string_view diagnostic, int status) noexcept;
int run_program(std::string_view program, std::initializer_list<int> source_fds,
                const std::function<std::int64_t()> &body,
                const std::function<void(const Shutdown &)> &on_exit,
                const std::function<void(const Shutdown &)> &on_error);

template <typename Handler> std::function<void(const Shutdown &)> borrow_handler(Handler &handler) {
    if constexpr (std::is_same_v<std::decay_t<Handler>, std::nullptr_t>) {
        return {};
    } else {
        static_assert(std::is_same_v<std::invoke_result_t<Handler &, const Shutdown &>, void>,
                      "a terminal handler must return void");
        return std::ref(handler);
    }
}
} // namespace detail

class LineReader {
  public:
    LineReader(const LineReader &) = delete;
    LineReader &operator=(const LineReader &) = delete;
    [[nodiscard]] bool readline(std::string &target);
    [[nodiscard]] Array<std::string> read();

  private:
    friend void detail::consume_lines(int, const std::function<void(LineReader &)> &);
    friend Array<std::string> read(int);
    explicit LineReader(int fd) noexcept;
    void require_owner() const;
    void refill(std::string_view operation);

    int fd_;
    std::int64_t owner_;
    std::array<char, 8192> buffer_{};
    std::size_t begin_ = 0;
    std::size_t end_ = 0;
    bool eof_ = false;
};

template <typename Body>
[[nodiscard]] ProcessResult try_read_from(std::string_view executable,
                                          const std::vector<std::string> &arguments, Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &, LineReader &>, void>,
                  "the reader body must return void");
    return detail::read_from(executable, arguments, std::forward<Body>(body));
}

template <typename Body>
void read_from(std::string_view executable, const std::vector<std::string> &arguments,
               Body &&body) {
    check(try_read_from(executable, arguments, std::forward<Body>(body)));
}

template <typename Body>
[[nodiscard]] PipelineResult try_read_pipeline(const std::vector<Command> &commands, Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &, LineReader &>, void>,
                  "the reader body must return void");
    return detail::read_pipeline(commands, std::forward<Body>(body));
}

template <typename Body> void read_pipeline(const std::vector<Command> &commands, Body &&body) {
    check(try_read_pipeline(commands, std::forward<Body>(body)));
}

template <typename Body>
[[nodiscard]] PipelineResult try_read_stages(const std::vector<Stage> &stages, Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &, LineReader &>, void>,
                  "the reader body must return void");
    return detail::read_stages(stages, std::ref(body));
}

template <typename Body> [[nodiscard]] std::string capture_buffer(Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &>, void>,
                  "buffer capture takes a void body, not an integer result");
    return detail::capture_buffer(std::ref(body));
}

template <typename Body> [[nodiscard]] std::string capture_stdout(Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &>, void>,
                  "stdout capture takes a void body, not an integer result");
    return detail::capture_stdout(std::forward<Body>(body));
}

template <typename Body>
[[nodiscard]] std::variant<std::string, SetupError> try_capture_stdout(Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &>, void>,
                  "stdout capture takes a void body, not an integer result");
    return detail::try_capture_stdout(std::forward<Body>(body));
}

template <typename Body> void redirected(std::initializer_list<Redirect> redirects, Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &>, void>,
                  "the redirected body must return void");
    detail::redirected(redirects, std::ref(body));
}

template <typename Body>
[[nodiscard]] std::optional<SetupError> try_redirected(std::initializer_list<Redirect> redirects,
                                                       Body &&body) {
    static_assert(std::is_same_v<std::invoke_result_t<Body &>, void>,
                  "the redirected body must return void");
    return detail::try_redirected(redirects, std::ref(body));
}

template <typename Body, typename OnExit, typename OnError>
int run(std::string_view program, std::initializer_list<int> source_fds, Body &&body,
        OnExit &&on_exit, OnError &&on_error) {
    using Result = std::invoke_result_t<Body &>;
    static_assert(std::is_same_v<Result, void> || std::is_same_v<Result, std::int64_t>,
                  "the program body must return void or std::int64_t");
    const auto main_body = [&body]() -> std::int64_t {
        if constexpr (std::is_same_v<Result, void>) {
            body();
            return 0;
        } else {
            return body();
        }
    };
    return detail::run_program(program, source_fds, std::ref(main_body),
                               detail::borrow_handler(on_exit), detail::borrow_handler(on_error));
}

template <typename Body, typename OnExit>
int run(std::string_view program, std::initializer_list<int> source_fds, Body &&body,
        OnExit &&on_exit) {
    return run(program, source_fds, std::forward<Body>(body), std::forward<OnExit>(on_exit),
               nullptr);
}

template <typename Body>
int run(std::string_view program, std::initializer_list<int> source_fds, Body &&body) {
    return run(program, source_fds, std::forward<Body>(body), nullptr, nullptr);
}

template <typename Body, typename OnExit, typename OnError>
int run(std::string_view program, Body &&body, OnExit &&on_exit, OnError &&on_error) {
    return run(program, {}, std::forward<Body>(body), std::forward<OnExit>(on_exit),
               std::forward<OnError>(on_error));
}

template <typename Body, typename OnExit>
int run(std::string_view program, Body &&body, OnExit &&on_exit) {
    return run(program, {}, std::forward<Body>(body), std::forward<OnExit>(on_exit), nullptr);
}

template <typename Body> int run(std::string_view program, Body &&body) {
    return run(program, {}, std::forward<Body>(body), nullptr, nullptr);
}

} // namespace sash

#endif
