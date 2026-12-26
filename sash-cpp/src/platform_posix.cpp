#include "platform.hpp"

#include "sash/runtime.hpp"

#include <algorithm>
#include <array>
#include <atomic>
#include <cerrno>
#include <charconv>
#include <cstdlib>
#include <dirent.h>
#include <fcntl.h>
#include <limits>
#include <new>
#include <optional>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <utility>

namespace sash::detail {

struct StageState {
    enum class Operation : int {
        CloseReader,
        CloseOutputReader,
        InstallOutput,
        CloseOutputWriter,
        InstallInput,
        CloseInput,
        CloseInherited,
        Arguments,
        Exec,
        Redirect
    };

    Operation operation = Operation::Exec;
    int argument_status = 2;
    std::atomic<int> error{0};
    bool joined = true;
};

} // namespace sash::detail

namespace sash::platform {

[[noreturn]] void cleanup_failed(std::string_view operation, std::error_code error) noexcept {
    std::array<char, 32> number{};
    const auto end = std::to_chars(number.data(), number.data() + number.size(), error.value()).ptr;
    const int fd = ProgramChannels::diagnostic_fd();
    (void)write_all(fd, "sash-cpp: cleanup failed: ");
    (void)write_all(fd, operation);
    (void)write_all(fd, " (errno ");
    (void)write_all(fd, std::string_view(number.data(), end - number.data()));
    (void)write_all(fd, ")\n");
    std::_Exit(2);
}

namespace {

std::error_code last_error() noexcept { return {errno, std::generic_category()}; }

int descriptor_flags(int fd) noexcept {
    int flags;
    do {
        flags = ::fcntl(fd, F_GETFD);
    } while (flags < 0 && errno == EINTR);
    return flags;
}

int checked_descriptor_flags(int fd, std::string_view operation) {
    const int flags = descriptor_flags(fd);
    if (flags < 0 && errno != EBADF) {
        throw SetupError(last_error(), operation);
    }
    return flags;
}

FileDescriptor duplicate(int fd) {
    int minimum = 3;
    while (true) {
        int copy;
        do {
            copy = ::fcntl(fd, F_DUPFD_CLOEXEC, minimum);
        } while (copy < 0 && errno == EINTR);
        if (copy < 0) {
            throw SetupError(last_error(), "save descriptor");
        }
        FileDescriptor saved(copy);
        if (!SourceFds::reserved(copy)) {
            return saved;
        }
        saved.close();
        if (copy == std::numeric_limits<int>::max()) {
            throw SetupError(std::make_error_code(std::errc::too_many_files_open),
                             "save descriptor");
        }
        minimum = copy + 1;
    }
}

FileDescriptor private_descriptor(FileDescriptor raw) {
    if (raw.get() > 2 && !SourceFds::reserved(raw.get())) {
        return raw;
    }
    auto raised = duplicate(raw.get());
    raw.close();
    return raised;
}

FileDescriptor capture_storage() { return private_descriptor(os::capture_storage()); }

Pipe create_pipe(std::string_view operation) {
    auto pipe = os::create_pipe(operation);
    auto reader = private_descriptor(std::move(pipe.reader));
    auto writer = private_descriptor(std::move(pipe.writer));
    return {std::move(reader), std::move(writer)};
}

struct ReapedChild {
    pid_t pid;
    int status;
    std::error_code error;
};

ReapedChild reap_child(pid_t selector, bool retry_interrupted) noexcept;

class Child {
  public:
    explicit Child(pid_t pid) noexcept : pid_(pid), owner_(::getpid()) {
        localize();
        next_ = head_;
        head_ = this;
    }
    Child(const Child &) = delete;
    Child &operator=(const Child &) = delete;

    ~Child() noexcept {
        if (owner_ != ::getpid()) {
            return;
        }
        if (pending()) {
            (void)finish();
        }
        auto **entry = &head_;
        while (*entry != this) {
            entry = &(*entry)->next_;
        }
        *entry = next_;
    }

    int wait() {
        int status;
        if (const auto error = reap(status)) {
            throw SetupError(error, "wait for child");
        }
        return status;
    }

    bool pending() const noexcept { return owner_ == ::getpid() && pid_ > 0; }

    int finish() noexcept {
        int status;
        if (const auto error = reap(status)) {
            cleanup_failed("wait for child", error);
        }
        return status;
    }

    static void remember(pid_t pid, int status) noexcept {
        localize();
        for (auto *entry = head_; entry != nullptr; entry = entry->next_) {
            if (entry->pid_ == pid) {
                entry->status_ = status;
                entry->pid_ = -1;
                return;
            }
        }
    }

  private:
    static void localize() noexcept {
        const auto process = ::getpid();
        if (process != registry_process_) {
            head_ = nullptr;
            registry_process_ = process;
        }
    }

    std::error_code reap(int &status) noexcept {
        if (owner_ != ::getpid()) {
            return std::make_error_code(std::errc::no_child_process);
        }
        if (status_) {
            status = *status_;
            return {};
        }
        if (pid_ <= 0) {
            return std::make_error_code(std::errc::no_child_process);
        }
        const auto result = reap_child(pid_, true);
        if (result.error) {
            if (result.error.value() == ECHILD) {
                pid_ = -1;
            }
            return result.error;
        }
        status = result.status;
        return {};
    }

    static Child *head_;
    static pid_t registry_process_;
    pid_t pid_;
    pid_t owner_;
    Child *next_;
    std::optional<int> status_;
};

Child *Child::head_ = nullptr;
pid_t Child::registry_process_ = 0;

ReapedChild reap_child(pid_t selector, bool retry_interrupted) noexcept {
    while (true) {
        int status = 0;
        const auto pid = ::waitpid(selector, &status, 0);
        if (pid < 0) {
            if (errno == EINTR && retry_interrupted) {
                continue;
            }
            return {-1, 0, last_error()};
        }
        if (pid == 0) {
            return {-1, 0, std::make_error_code(std::errc::protocol_error)};
        }
        if (WIFEXITED(status) || WIFSIGNALED(status)) {
            Child::remember(pid, status);
            return {pid, status, {}};
        }
    }
}

std::variant<ProcessExit, ProcessSignal> terminal_outcome(int status) noexcept {
    if (WIFEXITED(status)) {
        return ProcessExit{WEXITSTATUS(status)};
    }
    return ProcessSignal{WTERMSIG(status)};
}

using ChildFailure = detail::StageState;
using ChildOperation = ChildFailure::Operation;

static_assert(std::atomic<int>::is_always_lock_free,
              "child setup reporting must not acquire an inherited lock");

// Read after exec confirmation or child completion, without a fallible child write.
class SharedChildFailure {
  public:
    SharedChildFailure() {
        void *storage = ::mmap(nullptr, sizeof(ChildFailure), PROT_READ | PROT_WRITE,
                               MAP_SHARED | MAP_ANONYMOUS, -1, 0);
        if (storage == MAP_FAILED) {
            throw SetupError(last_error(), "allocate child setup status");
        }
        failure_ = ::new (storage) ChildFailure;
    }

    SharedChildFailure(const SharedChildFailure &) = delete;
    SharedChildFailure &operator=(const SharedChildFailure &) = delete;

    ~SharedChildFailure() noexcept {
        failure_->~ChildFailure();
        if (::munmap(failure_, sizeof(ChildFailure)) < 0) {
            cleanup_failed("unmap child setup status", last_error());
        }
    }

    ChildFailure *get() noexcept { return failure_; }

  private:
    ChildFailure *failure_;
};

void publish_failure(ChildFailure *failure, ChildOperation operation, int error,
                     int argument_status = 2) noexcept {
    failure->operation = operation;
    failure->argument_status = argument_status;
    failure->error.store(error, std::memory_order_release);
}

[[noreturn]] void child_failed(ChildFailure *failure, ChildOperation operation,
                               int error) noexcept {
    publish_failure(failure, operation, error);
    ::_exit(127);
}

void wait_for_exec(int channel) {
    char unexpected;
    while (true) {
        const auto count = ::read(channel, &unexpected, 1);
        if (count < 0) {
            if (errno == EINTR) {
                continue;
            }
            throw SetupError(last_error(), "read exec completion pipe");
        }
        if (count > 0) {
            throw SetupError(std::make_error_code(std::errc::protocol_error),
                             "unexpected exec completion data");
        }
        return;
    }
}

std::error_code replace_descriptor(int source, int destination) noexcept {
    int result;
    do {
        result = ::dup2(source, destination);
    } while (result < 0 && errno == EINTR);
    return result < 0 ? last_error() : std::error_code{};
}

std::error_code restore_descriptor(int fd, int flags, int saved) noexcept {
    if (flags < 0) {
        return ::close(fd) < 0 && errno != EBADF ? last_error() : std::error_code{};
    }
    if (const auto error = replace_descriptor(saved, fd)) {
        return error;
    }
    int result;
    do {
        result = ::fcntl(fd, F_SETFD, flags);
    } while (result < 0 && errno == EINTR);
    return result < 0 ? last_error() : std::error_code{};
}

void validate_redirect(const Redirect &redirect) {
    const auto require_source_fd = [](int fd) {
        if (fd < 0 || !SourceFds::reserved(fd)) {
            throw SetupError(std::make_error_code(std::errc::invalid_argument),
                             "redirect descriptor is not in the source-fd set");
        }
    };
    require_source_fd(redirect.fd);
    switch (redirect.op) {
    case RedirectOp::Duplicate:
        require_source_fd(redirect.source);
        break;
    case RedirectOp::Read:
    case RedirectOp::Write:
    case RedirectOp::Append:
    case RedirectOp::ReadWrite:
        if (redirect.path.find('\0') != std::string::npos) {
            throw SetupError(std::make_error_code(std::errc::invalid_argument),
                             "redirect path contains NUL");
        }
        break;
    default:
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "invalid redirection operation");
    }
}

void validate_redirect(const RedirectStep &step) {
    validate_redirect(Redirect::duplicate(step.fd, step.fd));
    if (!step.evaluate) {
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "redirect step has no target evaluator");
    }
}

void apply_redirect(const Redirect &redirect) {
    if (redirect.op == RedirectOp::Duplicate) {
        if (const auto error = replace_descriptor(redirect.source, redirect.fd)) {
            throw SetupError(error, "duplicate redirect descriptor");
        }
        return;
    }
    int flags = O_CLOEXEC;
    switch (redirect.op) {
    case RedirectOp::Read:
        flags |= O_RDONLY;
        break;
    case RedirectOp::Write:
        flags |= O_WRONLY | O_CREAT | O_TRUNC;
        break;
    case RedirectOp::Append:
        flags |= O_WRONLY | O_CREAT | O_APPEND;
        break;
    case RedirectOp::ReadWrite:
        flags |= O_RDWR | O_CREAT;
        break;
    case RedirectOp::Duplicate:
        throw std::logic_error("duplicate redirection bypassed its dispatch");
    }
    int fd;
    do {
        fd = ::open(redirect.path.c_str(), flags, 0666);
    } while (fd < 0 && errno == EINTR);
    if (fd < 0) {
        throw SetupError(last_error(), "open redirect " + redirect.path);
    }
    auto source = private_descriptor(FileDescriptor(fd));
    if (const auto error = replace_descriptor(source.get(), redirect.fd)) {
        throw SetupError(error, "install redirect descriptor");
    }
    source.close();
}

class RedirectFrame {
  public:
    template <typename Redirects> explicit RedirectFrame(const Redirects &redirects) {
        if (!ProgramChannels::active()) {
            throw SetupError(std::make_error_code(std::errc::operation_not_permitted),
                             "redirection requires program channel setup");
        }
        for (const auto &redirect : redirects) {
            validate_redirect(redirect);
        }
        saved_.reserve(redirects.size());
        for (const auto &redirect : redirects) {
            if (std::none_of(saved_.begin(), saved_.end(), [&](const SavedDescriptor &saved) {
                    return saved.fd == redirect.fd;
                })) {
                saved_.emplace_back(redirect.fd);
            }
        }
    }

    ~RedirectFrame() noexcept {
        if (const auto error = restore()) {
            cleanup_failed("restore redirected descriptors", error);
        }
    }

    RedirectFrame(const RedirectFrame &) = delete;
    RedirectFrame &operator=(const RedirectFrame &) = delete;

    void apply(std::initializer_list<Redirect> redirects) {
        active_ = true;
        for (const auto &redirect : redirects) {
            apply_redirect(redirect);
        }
    }

    void finish() {
        if (const auto error = restore()) {
            throw SetupError(error, "restore redirected descriptors");
        }
        for (auto &saved : saved_) {
            saved.saved.close();
        }
    }

    void keep() noexcept { active_ = false; }

  private:
    std::error_code restore() noexcept {
        if (!active_) {
            return {};
        }
        std::error_code first;
        for (auto saved = saved_.rbegin(); saved != saved_.rend(); ++saved) {
            const auto error = saved->restore();
            if (!first) {
                first = error;
            }
        }
        active_ = static_cast<bool>(first);
        return first;
    }

    std::vector<SavedDescriptor> saved_;
    bool active_ = false;
};

std::vector<char *> argument_pointers(std::vector<std::string> &command) {
    std::vector<char *> arguments;
    arguments.reserve(command.size() + 1);
    for (auto &word : command) {
        arguments.push_back(word.data());
    }
    arguments.push_back(nullptr);
    return arguments;
}

std::optional<SetupError> setup_result(const ChildFailure &failure, const std::string &name) {
    const int error = failure.error.load(std::memory_order_acquire);
    if (error == 0) {
        return std::nullopt;
    }
    if (error < 0) {
        return SetupError(std::make_error_code(std::errc::protocol_error),
                          "invalid child setup failure");
    }
    const std::error_code code(error, std::generic_category());
    switch (failure.operation) {
    case ChildOperation::CloseReader:
        return SetupError(code, "close child exec error reader");
    case ChildOperation::CloseOutputReader:
        return SetupError(code, "close child output reader");
    case ChildOperation::InstallOutput:
        return SetupError(code, "connect child stdout");
    case ChildOperation::CloseOutputWriter:
        return SetupError(code, "close child output writer");
    case ChildOperation::InstallInput:
        return SetupError(code, "connect child stdin");
    case ChildOperation::CloseInput:
        return SetupError(code, "close child input reader");
    case ChildOperation::CloseInherited:
        return SetupError(code, "close inherited private descriptors");
    case ChildOperation::Arguments:
        return SetupError(code, "prepare exec arguments for " + name, failure.argument_status);
    case ChildOperation::Exec:
        return SetupError(code, "exec " + name, 127);
    case ChildOperation::Redirect:
        return SetupError(code, "redirect stage " + name);
    }
    return SetupError(std::make_error_code(std::errc::protocol_error),
                      "unknown child setup operation");
}

[[nodiscard]] std::optional<SetupError> launch(std::vector<std::string> &command,
                                               std::optional<Child> &child, Pipe *output = nullptr,
                                               int input = -1) {
    auto arguments = argument_pointers(command);
    const auto *executable = command[0].c_str();
    auto *const *argv = arguments.data();
    char *empty_environment[] = {nullptr};
    auto *const *inherited_environment = os::environment();
    auto *const *environment =
        inherited_environment != nullptr ? inherited_environment : empty_environment;
    auto channel = create_pipe("create exec error pipe");
    SharedChildFailure shared_failure;
    auto *const failure = shared_failure.get();
    const int reader = channel.reader.get();
    const int output_reader = output != nullptr ? output->reader.get() : -1;
    const int output_writer = output != nullptr ? output->writer.get() : -1;
    const auto pid = ::fork();
    if (pid < 0) {
        const auto error = last_error();
        throw ForkError(error, "fork " + command[0]);
    }
    if (pid == 0) {
        if (::close(reader) < 0) {
            child_failed(failure, ChildOperation::CloseReader, errno);
        }
        if (output_writer >= 0) {
            if (::close(output_reader) < 0) {
                child_failed(failure, ChildOperation::CloseOutputReader, errno);
            }
            if (const auto error = replace_descriptor(output_writer, 1)) {
                child_failed(failure, ChildOperation::InstallOutput, error.value());
            }
            if (::close(output_writer) < 0) {
                child_failed(failure, ChildOperation::CloseOutputWriter, errno);
            }
        }
        if (input >= 0) {
            if (const auto error = replace_descriptor(input, 0)) {
                child_failed(failure, ChildOperation::InstallInput, error.value());
            }
            if (::close(input) < 0) {
                child_failed(failure, ChildOperation::CloseInput, errno);
            }
        }
        ::execve(executable, argv, environment);
        child_failed(failure, ChildOperation::Exec, errno);
    }
    child.emplace(pid);
    if (output != nullptr) {
        output->writer.close();
    }
    channel.writer.close();
    wait_for_exec(channel.reader.get());
    channel.reader.close();
    return setup_result(*failure, command[0]);
}

void launch_stage(const Stage &stage, ChildFailure &failure, std::optional<Child> &child,
                  Pipe *output, int input) {
    const auto pid = ::fork();
    if (pid < 0) {
        throw ForkError(last_error(), "fork " + stage.name);
    }
    if (pid == 0) {
        if (output != nullptr) {
            if (const auto error = replace_descriptor(output->writer.get(), 1)) {
                child_failed(&failure, ChildOperation::InstallOutput, error.value());
            }
        }
        if (input >= 0) {
            if (const auto error = replace_descriptor(input, 0)) {
                child_failed(&failure, ChildOperation::InstallInput, error.value());
            }
        }
        if (const auto error = FileDescriptor::close_inherited(ProgramChannels::diagnostic_fd())) {
            child_failed(&failure, ChildOperation::CloseInherited, error.value());
        }
        detail::run_stage(stage, failure);
    }
    child.emplace(pid);
    if (output != nullptr) {
        output->writer.close();
    }
}

ProcessResult completed(std::string name, int status) {
    return std::visit(
        [&](const auto &outcome) -> ProcessResult { return {std::move(name), outcome}; },
        terminal_outcome(status));
}

ProcessResult completed(std::vector<std::string> &command, Child &child) {
    const int status = child.wait();
    return completed(std::move(command[0]), status);
}

template <typename Name, typename Mark, typename Launch, typename Finish>
PipelineResult run_pipeline(std::size_t count, Name &&name, Mark &&mark, Launch &&start,
                            Finish &&finish, const std::function<void(int)> &body) {
    PipelineResult result;
    result.stages.resize(count);
    result.marks.reserve(count);
    for (std::size_t i = 0; i < count; ++i) {
        result.marks.push_back(mark(i));
    }
    // All parent endpoints must close before any child owner waits.
    std::vector<std::optional<Child>> children(count);
    std::vector<Pipe> pipes;
    const auto pipe_count = count - (body ? 0 : 1);
    pipes.reserve(pipe_count);
    const auto failure = [&](std::size_t stage, const SetupError &error,
                             PipelineErrorOrigin origin = PipelineErrorOrigin::Parent) {
        result.setup_errors.push_back({stage, error, origin});
    };
    const auto retain = [&](std::size_t stage, ProcessResult outcome) {
        if (!result.stages[stage]) {
            result.stages[stage] = std::move(outcome);
        }
    };
    std::size_t stage = 0;
    bool ready = false;
    try {
        for (; stage < pipe_count; ++stage) {
            pipes.push_back(create_pipe("create pipeline pipe"));
        }
        for (stage = 0; stage < count; ++stage) {
            const int input = stage > 0 ? pipes[stage - 1].reader.get() : -1;
            auto *output = stage < pipes.size() ? &pipes[stage] : nullptr;
            if (const auto error = start(stage, children[stage], output, input)) {
                retain(stage, {name(stage), *error});
                failure(stage, *error, PipelineErrorOrigin::Child);
            }
            if (stage > 0) {
                pipes[stage - 1].reader.close();
            }
        }
        ready = true;
    } catch (const SetupError &error) {
        failure(stage, error);
    }
    if (ready && body) {
        body(pipes.back().reader.get());
    }
    const auto close = [&](FileDescriptor &fd, std::size_t index) {
        try {
            fd.close();
        } catch (const SetupError &error) {
            failure(index, error);
        }
    };
    for (std::size_t i = 0; i < pipes.size(); ++i) {
        close(pipes[i].reader, i);
        close(pipes[i].writer, i);
    }
    for (std::size_t i = 0; i < children.size(); ++i) {
        if (children[i]) {
            std::optional<int> status;
            try {
                status = children[i]->wait();
            } catch (const SetupError &error) {
                failure(i, error);
                if (children[i]->pending()) {
                    status = children[i]->finish();
                } else {
                    retain(i, {name(i), error});
                }
            }
            if (const auto error = finish(i)) {
                failure(i, *error, PipelineErrorOrigin::Child);
                retain(i, {name(i), *error});
            } else if (status) {
                retain(i, completed(name(i), *status));
            }
        }
    }
    return result;
}

} // namespace

std::int64_t process_id() noexcept { return ::getpid(); }

WaitResult wait_child(std::optional<std::int64_t> selector) noexcept {
    const auto selected = selector.value_or(-1);
    if (selected < std::numeric_limits<pid_t>::min() ||
        selected > std::numeric_limits<pid_t>::max()) {
        return {-1, std::make_error_code(std::errc::invalid_argument)};
    }
    const auto result = reap_child(static_cast<pid_t>(selected), false);
    if (result.error) {
        return {-1, result.error};
    }
    return std::visit([&](const auto &outcome) -> WaitResult { return {result.pid, outcome}; },
                      terminal_outcome(result.status));
}

std::error_code write_all(int fd, std::string_view bytes) noexcept {
    do {
        const auto count =
            std::min(bytes.size(), static_cast<std::size_t>(std::numeric_limits<ssize_t>::max()));
        ssize_t written;
        do {
            written = ::write(fd, bytes.data(), count);
        } while (written < 0 && errno == EINTR);
        if (written < 0) {
            return last_error();
        }
        if (written == 0 && !bytes.empty()) {
            return std::make_error_code(std::errc::io_error);
        }
        bytes.remove_prefix(static_cast<std::size_t>(written));
    } while (!bytes.empty());
    return {};
}

int report_error(std::string_view program, std::string_view diagnostic, int status) noexcept {
    const int fd = ProgramChannels::diagnostic_fd();
    if (write_all(fd, program) || write_all(fd, ": ") || write_all(fd, diagnostic) ||
        write_all(fd, "\n")) {
        return 2;
    }
    return status;
}

ProcessResult execute(std::vector<std::string> &command) {
    std::optional<Child> child;
    if (const auto error = launch(command, child)) {
        throw *error;
    }
    return completed(command, *child);
}

ProcessResult read_from(std::vector<std::string> &command, const std::function<void(int)> &body) {
    // Close the pipe before the child owner waits, including during unwinding.
    std::optional<Child> child;
    std::optional<Pipe> output;
    try {
        output.emplace(create_pipe("create command output pipe"));
        if (const auto error = launch(command, child, &*output)) {
            throw *error;
        }
    } catch (const SetupError &error) {
        return {std::move(command[0]), error};
    }
    body(output->reader.get());
    try {
        output->reader.close();
        return completed(command, *child);
    } catch (const SetupError &error) {
        return {std::move(command[0]), error};
    }
}

PipelineResult read_pipeline(std::vector<std::vector<std::string>> &commands,
                             const std::function<void(int)> &body) {
    return run_pipeline(
        commands.size(), [&](std::size_t i) -> const std::string & { return commands[i][0]; },
        [](std::size_t) { return StageMark::None; },
        [&](std::size_t i, std::optional<Child> &child, Pipe *output, int input) {
            return launch(commands[i], child, output, input);
        },
        [](std::size_t) -> std::optional<SetupError> { return std::nullopt; }, body);
}

std::int64_t spawn(const Stage &job) {
    if (!job.body || job.mark != StageMark::None) {
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "background job requires an unmarked body");
    }
    const auto pid = ::fork();
    if (pid < 0) {
        throw ForkError(last_error(), "fork " + job.name);
    }
    if (pid == 0) {
        if (const auto error = FileDescriptor::close_inherited(ProgramChannels::diagnostic_fd())) {
            cleanup_failed("close inherited job descriptors", error);
        }
        detail::StageState state;
        state.joined = false;
        detail::run_stage(job, state);
    }
    return pid;
}

PipelineResult run_stages(const std::vector<Stage> &stages, const std::function<void(int)> &body) {
    if (stages.empty()) {
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "pipeline requires at least one stage");
    }
    for (const auto &stage : stages) {
        if (!stage.body) {
            throw SetupError(std::make_error_code(std::errc::invalid_argument),
                             "pipeline stage requires a body");
        }
        if (stage.mark != StageMark::None && stage.mark != StageMark::Discard &&
            stage.mark != StageMark::Negate) {
            throw SetupError(std::make_error_code(std::errc::invalid_argument),
                             "invalid pipeline stage mark");
        }
    }
    std::vector<std::optional<SharedChildFailure>> failures(stages.size());
    return run_pipeline(
        stages.size(), [&](std::size_t i) -> const std::string & { return stages[i].name; },
        [&](std::size_t i) { return stages[i].mark; },
        [&](std::size_t i, std::optional<Child> &child, Pipe *output,
            int input) -> std::optional<SetupError> {
            failures[i].emplace();
            launch_stage(stages[i], *failures[i]->get(), child, output, input);
            return std::nullopt;
        },
        [&](std::size_t i) { return setup_result(*failures[i]->get(), stages[i].name); }, body);
}

void redirect_stage(detail::StageState &state, const Redirect &redirect) {
    try {
        validate_redirect(redirect);
        apply_redirect(redirect);
    } catch (const SetupError &error) {
        if (!state.joined) {
            throw;
        }
        child_failed(&state, ChildOperation::Redirect, error.code().value());
    }
}

[[noreturn]] void exec_process(detail::StageState *state, std::string_view executable,
                               const std::vector<std::string> &arguments, int argument_status) {
    std::vector<std::string> command;
    try {
        command = detail::command_words(executable, arguments);
    } catch (const SetupError &error) {
        if (state != nullptr) {
            publish_failure(state, ChildOperation::Arguments, error.code().value(),
                            argument_status);
        }
        throw SetupError(error, argument_status);
    }
    auto pointers = argument_pointers(command);
    char *empty[] = {nullptr};
    auto *const *environment = os::environment();
    ::execve(command[0].c_str(), pointers.data(), environment != nullptr ? environment : empty);
    const auto error = last_error();
    if (state != nullptr) {
        publish_failure(state, ChildOperation::Exec, error.value());
    }
    throw SetupError(error, "exec " + command[0], 127);
}

std::size_t read_some(int fd, char *buffer, std::size_t capacity, std::string_view operation) {
    ssize_t count;
    do {
        count = ::read(fd, buffer, capacity);
    } while (count < 0 && errno == EINTR);
    if (count < 0) {
        throw SetupError(last_error(), operation);
    }
    return static_cast<std::size_t>(count);
}

void read_all(int fd, std::string &output, std::string_view operation) {
    std::array<char, 8192> buffer{};
    while (true) {
        const auto count = read_some(fd, buffer.data(), buffer.size(), operation);
        if (count == 0) {
            return;
        }
        output.append(buffer.data(), count);
    }
}

std::string read_file(std::string_view path) {
    if (path.find('\0') != std::string_view::npos) {
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "file path contains NUL");
    }
    const std::string name(path);
    const auto operation = name + ": cannot read file";
    int raw;
    do {
        raw = ::open(name.c_str(), O_RDONLY | O_CLOEXEC);
    } while (raw < 0 && errno == EINTR);
    if (raw < 0) {
        throw SetupError(last_error(), operation);
    }
    auto file = private_descriptor(FileDescriptor(raw));
    std::string output;
    read_all(file.get(), output, operation);
    file.close();
    return output;
}

FileDescriptor *FileDescriptor::head_ = nullptr;

FileDescriptor::FileDescriptor(int fd) noexcept : fd_(fd), next_(head_) { head_ = this; }

FileDescriptor::~FileDescriptor() noexcept {
    if (fd_ >= 0 && ::close(fd_) < 0) {
        cleanup_failed("close descriptor", last_error());
    }
    auto **entry = &head_;
    while (*entry != this) {
        entry = &(*entry)->next_;
    }
    *entry = next_;
}

FileDescriptor::FileDescriptor(FileDescriptor &&other) noexcept
    : FileDescriptor(std::exchange(other.fd_, -1)) {}

int FileDescriptor::release() noexcept { return std::exchange(fd_, -1); }

void FileDescriptor::swap(FileDescriptor &other) noexcept { std::swap(fd_, other.fd_); }

bool FileDescriptor::owns(int fd) noexcept {
    for (auto *entry = head_; entry != nullptr; entry = entry->next_) {
        if (entry->fd_ == fd) {
            return true;
        }
    }
    return false;
}

std::error_code FileDescriptor::close_inherited(int preserved) noexcept {
    std::error_code first;
    for (auto *entry = head_; entry != nullptr; entry = entry->next_) {
        if (entry->fd_ == preserved) {
            continue;
        }
        const int fd = std::exchange(entry->fd_, -1);
        if (fd >= 0 && ::close(fd) < 0 && !first) {
            first = last_error();
        }
    }
    return first;
}

void FileDescriptor::close() {
    // Linux and Darwin release ordinary fds before reporting file-close errors; do not retry.
    const int fd = std::exchange(fd_, -1);
    if (fd >= 0 && ::close(fd) < 0) {
        throw SetupError(last_error(), "close descriptor");
    }
}

SourceFds *SourceFds::active_ = nullptr;

SourceFds::SourceFds(std::initializer_list<int> fds) : fds_(fds), previous_(active_) {
    for (const int fd : fds_) {
        if (fd < 0) {
            throw SetupError(std::make_error_code(std::errc::invalid_argument),
                             "source descriptor must be nonnegative");
        }
        if (FileDescriptor::owns(fd)) {
            throw SetupError(std::make_error_code(std::errc::device_or_resource_busy),
                             "source descriptor is already owned by the runtime");
        }
    }
    active_ = this;
}

SourceFds::~SourceFds() noexcept { active_ = previous_; }

bool SourceFds::reserved(int fd) noexcept {
    if (fd >= 0 && fd <= 2) {
        return true;
    }
    for (auto *scope = active_; scope != nullptr; scope = scope->previous_) {
        if (std::find(scope->fds_.begin(), scope->fds_.end(), fd) != scope->fds_.end()) {
            return true;
        }
    }
    return false;
}

CommandResult close_source(int fd) {
    if (!SourceFds::reserved(fd)) {
        throw SetupError(std::make_error_code(std::errc::invalid_argument),
                         "close requires a reserved source descriptor");
    }
    if (::close(fd) < 0) {
        const auto error = last_error();
        return {1, "close: " + std::to_string(fd) + ": " + error.message()};
    }
    return {};
}

SavedDescriptor::SavedDescriptor(int target)
    : fd(target), flags(checked_descriptor_flags(target, "inspect redirect descriptor")),
      saved(flags < 0 ? FileDescriptor{} : duplicate(target)) {}

std::error_code SavedDescriptor::restore() noexcept {
    return restore_descriptor(fd, flags, saved.get());
}

void SavedDescriptor::swap(SavedDescriptor &other) noexcept {
    std::swap(fd, other.fd);
    std::swap(flags, other.flags);
    saved.swap(other.saved);
}

ProgramChannels *ProgramChannels::active_ = nullptr;

ProgramChannels::ProgramChannels() : input_(0), output_(1), error_(2), previous_(active_) {
    active_ = this;
}

ProgramChannels::~ProgramChannels() noexcept {
    if (!restored_) {
        if (const auto error = restore_all()) {
            cleanup_failed("restore invoker channels", error);
        }
    }
    active_ = previous_;
}

bool ProgramChannels::active() noexcept { return active_ != nullptr; }

void ProgramChannels::bind() {
    if (!active()) {
        throw SetupError(std::make_error_code(std::errc::operation_not_permitted),
                         "persistent redirection requires program channel setup");
    }
    SavedDescriptor input(0);
    SavedDescriptor output(1);
    SavedDescriptor error(2);
    active_->input_.swap(input);
    active_->output_.swap(output);
    active_->error_.swap(error);
    active_->restored_ = false;
}

int ProgramChannels::diagnostic_fd() noexcept {
    return active_ != nullptr ? active_->error_.saved.get() : 2;
}

std::error_code ProgramChannels::restore_all() noexcept {
    std::error_code first;
    for (auto *saved : {&input_, &output_, &error_}) {
        const auto error = saved->restore();
        if (!first) {
            first = error;
        }
    }
    restored_ = !first;
    return first;
}

void ProgramChannels::restore() {
    if (const auto error = restore_all()) {
        throw SetupError(error, "restore invoker channels");
    }
}

void redirected(std::initializer_list<Redirect> redirects, const std::function<void()> &body) {
    RedirectFrame frame(redirects);
    frame.apply(redirects);
    body();
    frame.finish();
}

std::optional<SetupError> try_redirected(std::initializer_list<Redirect> redirects,
                                         const std::function<void()> &body) {
    std::optional<RedirectFrame> frame;
    try {
        frame.emplace(redirects);
        frame->apply(redirects);
    } catch (const SetupError &error) {
        return error;
    }
    body();
    try {
        frame->finish();
    } catch (const SetupError &error) {
        return error;
    }
    return std::nullopt;
}

std::optional<SetupError> redirect_permanently(std::initializer_list<Redirect> redirects) {
    if (redirects.size() == 0) {
        return std::nullopt;
    }
    try {
        RedirectFrame frame(redirects);
        frame.apply(redirects);
        ProgramChannels::bind();
        frame.keep();
    } catch (const SetupError &error) {
        return error;
    }
    return std::nullopt;
}

std::optional<SetupError> redirect_permanently(const std::vector<RedirectStep> &steps) {
    if (steps.empty()) {
        return std::nullopt;
    }
    std::optional<RedirectFrame> frame;
    try {
        frame.emplace(steps);
    } catch (const SetupError &error) {
        return error;
    }
    for (const auto &step : steps) {
        const auto redirect = step.evaluate();
        try {
            if (redirect.fd != step.fd) {
                throw SetupError(std::make_error_code(std::errc::invalid_argument),
                                 "evaluated redirect destination changed");
            }
            validate_redirect(redirect);
            frame->apply({redirect});
        } catch (const SetupError &error) {
            return error;
        }
    }
    try {
        ProgramChannels::bind();
        frame->keep();
    } catch (const SetupError &error) {
        return error;
    }
    return std::nullopt;
}

StdoutCapture::StdoutCapture()
    : original_flags_(checked_descriptor_flags(1, "inspect stdout")), storage_(capture_storage()),
      saved_stdout_(original_flags_ < 0 ? FileDescriptor{} : duplicate(1)) {
    if (const auto error = replace_descriptor(storage_.get(), 1)) {
        throw SetupError(error, "capture stdout");
    }
    active_ = true;
}

StdoutCapture::~StdoutCapture() noexcept {
    if (const auto error = restore()) {
        cleanup_failed("restore stdout", error);
    }
}

std::error_code StdoutCapture::restore() noexcept {
    if (!active_) {
        return {};
    }
    if (const auto error = restore_descriptor(1, original_flags_, saved_stdout_.get())) {
        return error;
    }
    active_ = false;
    return {};
}

std::string StdoutCapture::finish() {
    if (const auto error = restore()) {
        throw SetupError(error, "restore stdout");
    }
    saved_stdout_.close();
    off_t position;
    do {
        position = ::lseek(storage_.get(), 0, SEEK_SET);
    } while (position < 0 && errno == EINTR);
    if (position < 0) {
        throw SetupError(last_error(), "rewind capture");
    }
    std::string output;
    read_all(storage_.get(), output, "read capture");
    storage_.close();
    return output;
}

} // namespace sash::platform

namespace sash {
namespace {

bool filename(std::string_view path) noexcept {
    return !path.empty() && path.find('\0') == std::string_view::npos;
}

timespec modified_time(const struct stat &info) noexcept {
#ifdef __APPLE__
    return info.st_mtimespec;
#else
    return info.st_mtim;
#endif
}

CommandResult path_failure(std::string_view operation, int error) {
    const SetupError failure({error, std::generic_category()}, operation, 1);
    if (error == ENOMEM || error == EMFILE || error == ENFILE) {
        throw failure;
    }
    return {1, failure.what()};
}

class Directory {
  public:
    explicit Directory(DIR *stream) noexcept : stream_(stream) {}
    Directory(const Directory &) = delete;
    Directory &operator=(const Directory &) = delete;
    ~Directory() noexcept {
        if (const int error = close()) {
            platform::cleanup_failed("close directory", {error, std::generic_category()});
        }
    }

    DIR *get() const noexcept { return stream_; }
    int close() noexcept {
        auto *stream = std::exchange(stream_, nullptr);
        return stream != nullptr && ::closedir(stream) < 0 ? errno : 0;
    }

  private:
    DIR *stream_;
};

std::string absolute_directory(std::string_view directory) {
    std::string path;
    if (directory.front() != '/') {
        path = getcwd();
        path += '/';
    }
    path.append(directory);
    std::string result = "/";
    for (std::size_t start = 0; start < path.size();) {
        const auto separator = path.find('/', start);
        const auto end = separator == std::string::npos ? path.size() : separator;
        const auto component = std::string_view(path).substr(start, end - start);
        if (component == "..") {
            const auto previous = result.rfind('/');
            result.erase(previous == 0 ? 1 : previous);
        } else if (!component.empty() && component != ".") {
            if (result.size() > 1) {
                result += '/';
            }
            result.append(component);
        }
        start = end == path.size() ? end : end + 1;
    }
    if (result.back() != '/') {
        result += '/';
    }
    return result;
}

template <typename Predicate>
SelectionResult select_directory(std::string_view directory, std::string_view operation,
                                 Predicate matches) {
    if (!filename(directory)) {
        return {{}, path_failure(std::string(operation) + ": invalid directory", EINVAL)};
    }
    const std::string name(directory);
    int raw;
    do {
        raw = ::open(name.c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    } while (raw < 0 && errno == EINTR);
    if (raw < 0) {
        const int error = errno;
        return {{}, path_failure(std::string(operation) + ": open " + name, error)};
    }
    auto descriptor = platform::private_descriptor(platform::FileDescriptor(raw));
    auto *stream = ::fdopendir(descriptor.get());
    if (stream == nullptr) {
        const int error = errno;
        return {{}, path_failure(std::string(operation) + ": enumerate " + name, error)};
    }
    Directory entries(stream);
    // fdopendir owns the private fd; no source code runs while enumeration is active.
    (void)descriptor.release();
    std::string prefix;
    try {
        prefix = absolute_directory(directory);
    } catch (const SetupError &error) {
        return {{}, path_failure(std::string(operation) + ": getcwd", error.code().value())};
    }
    std::vector<std::string> selected;
    int error = 0;
    while (true) {
        errno = 0;
        const auto *entry = ::readdir(entries.get());
        if (entry == nullptr) {
            if (errno == EINTR) {
                continue;
            }
            error = errno;
            break;
        }
        const std::string_view basename(entry->d_name);
        if (basename != "." && basename != ".." && matches(basename)) {
            selected.push_back(prefix + std::string(basename));
        }
    }
    if (const int close_error = entries.close()) {
        throw SetupError({close_error, std::generic_category()}, "close directory");
    }
    if (error != 0) {
        return {{}, path_failure(std::string(operation) + ": read " + name, error)};
    }
    std::sort(selected.begin(), selected.end());
    return {array_from_values(selected), {}};
}

} // namespace

bool file_test(FileTest test, std::string_view path) {
    if (!filename(path)) {
        return false;
    }
    const std::string name(path);
    switch (test) {
    case FileTest::Readable:
        return ::access(name.c_str(), R_OK) == 0;
    case FileTest::Writable:
        return ::access(name.c_str(), W_OK) == 0;
    case FileTest::Executable:
        return ::access(name.c_str(), X_OK) == 0;
    default:
        break;
    }
    struct stat info{};
    const int result =
        test == FileTest::Symlink ? ::lstat(name.c_str(), &info) : ::stat(name.c_str(), &info);
    if (result != 0) {
        return false;
    }
    switch (test) {
    case FileTest::Exists:
        return true;
    case FileTest::Regular:
        return S_ISREG(info.st_mode);
    case FileTest::Directory:
        return S_ISDIR(info.st_mode);
    case FileTest::Nonempty:
        return info.st_size > 0;
    case FileTest::Symlink:
        return S_ISLNK(info.st_mode);
    case FileTest::Character:
        return S_ISCHR(info.st_mode);
    case FileTest::Fifo:
        return S_ISFIFO(info.st_mode);
    case FileTest::Sticky:
        return (info.st_mode & S_ISVTX) != 0;
    case FileTest::Block:
        return S_ISBLK(info.st_mode);
    case FileTest::Setgid:
        return (info.st_mode & S_ISGID) != 0;
    case FileTest::Setuid:
        return (info.st_mode & S_ISUID) != 0;
    case FileTest::GroupOwner:
        return info.st_gid == ::getegid();
    case FileTest::UserOwner:
        return info.st_uid == ::geteuid();
    case FileTest::Socket:
        return S_ISSOCK(info.st_mode);
    case FileTest::ModifiedSinceRead:
        return info.st_mtime >= info.st_atime;
    case FileTest::Readable:
    case FileTest::Writable:
    case FileTest::Executable:
        break;
    }
    throw SetupError(std::make_error_code(std::errc::invalid_argument), "unknown file test");
}

bool file_newer(std::string_view left, std::string_view right) {
    if (left.find('\0') != std::string_view::npos || right.find('\0') != std::string_view::npos) {
        return false;
    }
    const std::string first(left);
    const std::string second(right);
    struct stat a{}, b{};
    if (::stat(first.c_str(), &a) != 0) {
        return false;
    }
    if (::stat(second.c_str(), &b) != 0) {
        return true;
    }
    const auto at = modified_time(a);
    const auto bt = modified_time(b);
    return at.tv_sec > bt.tv_sec || (at.tv_sec == bt.tv_sec && at.tv_nsec > bt.tv_nsec);
}

bool file_same(std::string_view left, std::string_view right) {
    if (!filename(left) || !filename(right)) {
        return false;
    }
    const std::string first(left);
    const std::string second(right);
    struct stat a{}, b{};
    return ::stat(first.c_str(), &a) == 0 && ::stat(second.c_str(), &b) == 0 &&
           a.st_dev == b.st_dev && a.st_ino == b.st_ino;
}

CommandResult try_chdir(std::string_view path) {
    if (!filename(path)) {
        return path_failure("cd: invalid path", EINVAL);
    }
    const std::string name(path);
    if (::chdir(name.c_str()) != 0) {
        return path_failure("cd: " + name, errno);
    }
    return {};
}

std::string getcwd() {
    std::vector<char> buffer(256);
    while (::getcwd(buffer.data(), buffer.size()) == nullptr) {
        if (errno != ERANGE) {
            throw SetupError({errno, std::generic_category()}, "getcwd", 1);
        }
        if (buffer.size() > buffer.max_size() / 2) {
            throw std::length_error("working directory exceeds string capacity");
        }
        buffer.resize(buffer.size() * 2);
    }
    return std::string(buffer.data());
}

PathResult try_getcwd() {
    try {
        return {getcwd(), {}};
    } catch (const SetupError &error) {
        return {{}, path_failure("getcwd", error.code().value())};
    }
}

PathResult try_mkdtemp(std::string_view parent) {
    if (!filename(parent)) {
        return {{}, path_failure("mkdtemp: invalid parent", EINVAL)};
    }
    std::string path;
    if (parent.front() != '/') {
        try {
            path = getcwd();
        } catch (const SetupError &error) {
            return {{}, path_failure("mkdtemp: getcwd", error.code().value())};
        }
        if (path.back() != '/') {
            path += '/';
        }
    }
    // Keep symlink/.. resolution in the kernel; only the selector's output is normalized.
    path.append(parent);
    if (path.back() != '/') {
        path += '/';
    }
    path += "sash.XXXXXX";
    if (::mkdtemp(path.data()) == nullptr) {
        return {{}, path_failure("mkdtemp: " + std::string(parent), errno)};
    }
    return {std::move(path), {}};
}

SelectionResult try_glob(const std::vector<std::string> &patterns) {
    Array<std::string> result;
    for (const std::string_view pattern : patterns) {
        if (pattern.find('\0') != std::string_view::npos) {
            return {{}, {1, "glob: patterns cannot contain NUL"}};
        }
        const auto separator = pattern.rfind('/');
        const auto directory = separator == std::string_view::npos
                                   ? std::string_view(".")
                                   : pattern.substr(0, separator == 0 ? 1 : separator);
        const auto name =
            separator == std::string_view::npos ? pattern : pattern.substr(separator + 1);
        const auto star = name.find('*');
        if (directory.find('*') != std::string_view::npos) {
            return {{}, {1, "glob: stars are allowed only in the final filename component"}};
        }
        if (star != std::string_view::npos && name.find('*', star + 1) != std::string_view::npos) {
            return {{}, {1, "glob: patterns allow at most one star"}};
        }
        auto selected = select_directory(directory, "glob", [&](std::string_view entry) {
            if (entry.front() == '.' && (name.empty() || name.front() != '.')) {
                return false;
            }
            if (star == std::string_view::npos) {
                return entry == name;
            }
            const auto suffix = name.substr(star + 1);
            return entry.size() >= name.size() - 1 &&
                   entry.substr(0, star) == name.substr(0, star) &&
                   entry.substr(entry.size() - suffix.size()) == suffix;
        });
        if (!selected.result.success()) {
            return {{}, std::move(selected.result)};
        }
        append_batch(result, std::move(selected.values));
    }
    return {std::move(result), {}};
}

SelectionResult try_rglob(std::string_view directory, const std::vector<std::string> &patterns) {
    Array<std::string> result;
    for (const auto &text : patterns) {
        const auto pattern = compile_regex(text);
        auto selected = select_directory(
            directory, "rglob", [&](std::string_view entry) { return match(entry, pattern); });
        if (!selected.result.success()) {
            return {{}, std::move(selected.result)};
        }
        append_batch(result, std::move(selected.values));
    }
    return {std::move(result), {}};
}

} // namespace sash
