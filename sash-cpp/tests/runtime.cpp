#include "sash/runtime.hpp"

#include <algorithm>
#include <cerrno>
#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <filesystem>
#include <fstream>
#include <functional>
#include <limits>
#include <memory>
#include <poll.h>
#include <stdexcept>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <utility>

namespace {

enum class AllocationFailureMode { AtLeast, Exact };

std::size_t allocation_failure_size = 0;
std::size_t rejected_allocations = 0;
AllocationFailureMode allocation_failure_mode = AllocationFailureMode::AtLeast;

} // namespace

// Test-only allocation faults leave the small launch allocations available.
void *operator new(std::size_t size) {
    if (allocation_failure_size != 0 && (allocation_failure_mode == AllocationFailureMode::Exact
                                             ? size == allocation_failure_size
                                             : size >= allocation_failure_size)) {
        ++rejected_allocations;
        throw std::bad_alloc{};
    }
    if (void *memory = std::malloc(size == 0 ? 1 : size)) {
        return memory;
    }
    throw std::bad_alloc{};
}

void *operator new[](std::size_t size) { return ::operator new(size); }
void operator delete(void *memory) noexcept { std::free(memory); }
void operator delete[](void *memory) noexcept { ::operator delete(memory); }
void operator delete(void *memory, std::size_t) noexcept { ::operator delete(memory); }
void operator delete[](void *memory, std::size_t) noexcept { ::operator delete(memory); }

namespace {

struct AllocationFailure {
    explicit AllocationFailure(std::size_t size,
                               AllocationFailureMode mode = AllocationFailureMode::AtLeast) {
        allocation_failure_size = size;
        allocation_failure_mode = mode;
    }
    ~AllocationFailure() {
        allocation_failure_size = 0;
        allocation_failure_mode = AllocationFailureMode::AtLeast;
    }
};

struct HandshakeWriter {
    int &fd;
    ~HandshakeWriter() {
        const int owned = std::exchange(fd, -1);
        if (::close(owned) < 0) {
            (void)std::fputs("test: cannot close handshake writer\n", stderr);
            std::_Exit(1);
        }
    }
};

void require(bool condition, const char *message) {
    if (!condition) {
        throw std::runtime_error(message);
    }
}

void default_signal(int number) {
    require(std::signal(number, SIG_DFL) != SIG_ERR, "restore default signal disposition");
    sigset_t signals;
    require((::sigemptyset)(&signals) == 0 && (::sigaddset)(&signals, number) == 0 &&
                ::sigprocmask(SIG_UNBLOCK, &signals, nullptr) == 0,
            "unblock test signal");
}

struct ChildResult {
    int status;
    std::string diagnostic;
};

ChildResult run_child(const std::function<int()> &body) {
    int errors[2];
    require(::pipe(errors) == 0, "pipe test diagnostics");
    const pid_t pid = ::fork();
    if (pid < 0) {
        ::close(errors[0]);
        ::close(errors[1]);
        throw std::runtime_error("fork test child");
    }
    if (pid == 0) {
        ::close(errors[0]);
        if (::dup2(errors[1], 2) < 0) {
            std::_Exit(1);
        }
        ::close(errors[1]);
        try {
            std::_Exit(body());
        } catch (const std::exception &error) {
            std::fprintf(stderr, "child: %s\n", error.what());
            std::_Exit(1);
        }
    }
    ::close(errors[1]);
    std::string diagnostic;
    char buffer[1024];
    while (true) {
        const auto count = ::read(errors[0], buffer, sizeof(buffer));
        if (count < 0 && errno == EINTR) {
            continue;
        }
        require(count >= 0, "read test diagnostics");
        if (count == 0) {
            break;
        }
        diagnostic.append(buffer, static_cast<std::size_t>(count));
    }
    ::close(errors[0]);
    int status;
    pid_t waited;
    do {
        waited = ::waitpid(pid, &status, 0);
    } while (waited < 0 && errno == EINTR);
    require(waited == pid && WIFEXITED(status), "test child did not exit normally");
    return {WEXITSTATUS(status), std::move(diagnostic)};
}

void in_child(const std::function<void()> &body) {
    const auto result = run_child([&] {
        body();
        return 0;
    });
    if (result.status != 0) {
        throw std::runtime_error("test child failed: " + result.diagnostic);
    }
}

void prepare_fd_limit_fixture() {
    require(::dup2(2, 0) == 0 && ::dup2(2, 1) == 1, "open fd-limit fixture stdio");
    // Initialize sanitizer vptr metadata before restricting its own descriptor access.
    const auto initialized = sash::try_execute(std::string("\0", 1), {});
    const auto *error = std::get_if<sash::SetupError>(&initialized.outcome);
    require(error != nullptr && error->code() == std::errc::invalid_argument,
            "initialize runtime exception paths before limiting fds");
    bool heap_fault = false;
    try {
        const AllocationFailure fault(1);
        const std::string control(256, 'x');
    } catch (const std::bad_alloc &) {
        heap_fault = true;
    }
    require(heap_fault, "initialize fatal heap metadata before limiting fds");
}

class RedirectFiles {
  public:
    RedirectFiles() {
        require(::mkdtemp(directory_) != nullptr, "create redirect fixture directory");
    }
    ~RedirectFiles() noexcept {
        std::error_code error;
        std::filesystem::remove_all(directory_, error);
        if (error) {
            std::fprintf(stderr, "redirect fixture cleanup: %s\n", error.message().c_str());
            std::_Exit(1);
        }
    }
    RedirectFiles(const RedirectFiles &) = delete;
    RedirectFiles &operator=(const RedirectFiles &) = delete;

    std::string path(std::string_view name) const {
        return std::string(directory_) + "/" + std::string(name);
    }
    void put(std::string_view name, std::string_view bytes) const {
        std::ofstream output(path(name), std::ios::binary);
        require(static_cast<bool>(output), "open redirect fixture output");
        output.write(bytes.data(), static_cast<std::streamsize>(bytes.size()));
        output.close();
        require(static_cast<bool>(output), "write redirect fixture output");
    }
    std::string get(std::string_view name) const {
        std::ifstream input(path(name), std::ios::binary);
        require(static_cast<bool>(input), "open redirect fixture input");
        std::string bytes{std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
        require(!input.bad(), "read redirect fixture input");
        return bytes;
    }

  private:
    char directory_[sizeof("/tmp/sash-cpp-redirect.XXXXXX")] = "/tmp/sash-cpp-redirect.XXXXXX";
};

void command_outcomes() {
    const auto output = sash::capture_stdout([] {
        const auto failed = sash::try_write("not written", -1);
        require(!failed.success() && failed.status == 2, "caught write must retain failure");
        bool checked = false;
        try {
            sash::check(failed);
        } catch (const sash::CommandError &error) {
            checked = error.status() == 2;
        }
        require(checked, "checked write must throw");
        (void)sash::try_write("discarded", -1);
        sash::write("continued");
    });
    require(output == "continued", "discarded command must not stop later work");
    require(!sash::try_write("", -1).success(), "empty write must not hide an invalid fd");
}

void program_boundary() {
    const auto handled = run_child([] {
        if (sash::try_write("caught", -1).success()) {
            return 1;
        }
        (void)sash::try_write("discarded", -1);
        return 0;
    });
    require(handled.status == 0 && handled.diagnostic.empty(), "handled failures must be silent");

    const auto aborted = run_child([] {
        return sash::run("./demo", [] {
            sash::write("fail", -1);
            std::_Exit(99);
        });
    });
    const auto reason = std::error_code(EBADF, std::generic_category()).message();
    require(aborted.status == 2, "uncaught command error must exit nonzero");
    require(aborted.diagnostic == "./demo: write: " + reason + "\n",
            "uncaught error must be reported once with the invoked program name");
}

void binary_and_large_capture() {
    std::string expected(256 * 1024, 'x');
    expected += std::string("\0end\n\n", 6);
    const auto output = sash::capture_stdout([&] { sash::write(expected); });
    require(output == expected, "capture must preserve large binary output and newlines");
    require(sash::capture_stdout([] {}).empty(), "empty capture");
}

void capture_storage_contract(const std::string &helper) {
    require(sash::capture_stdout([] {
                struct stat storage{};
                require(::fstat(1, &storage) == 0 && S_ISREG(storage.st_mode),
                        "in-process capture must provide a regular file");
                require(storage.st_nlink == 0, "capture storage must be unlinked before the body");
#if defined(__APPLE__)
                require((storage.st_mode & 0077) == 0, "capture file must be private");
#endif
                sash::write("ok");
            }) == "ok",
            "unlinked capture storage must support ordinary fd writes");
    in_child([&] {
        const auto missing = std::filesystem::absolute(helper).string() + ".capture-temp.missing";
        require(!std::filesystem::exists(missing), "capture temp fixture must not exist");
        require(::setenv("TMPDIR", missing.c_str(), 1) == 0, "set invalid capture temp directory");
#if defined(__APPLE__)
        bool called = false;
        bool failed = false;
        try {
            (void)sash::capture_stdout([&] { called = true; });
        } catch (const sash::SetupError &error) {
            failed =
                (error.code() == std::errc::no_such_file_or_directory ||
                 error.code() == std::errc::not_a_directory) &&
                std::string(error.what()).find("locate capture directory") != std::string::npos;
        }
        require(failed && !called, "invalid capture directory must fail before the body");
#else
        require(sash::capture_stdout([] { sash::write("memfd"); }) == "memfd",
                "Linux memfd capture must not consult a temporary directory");
#endif
        require(sash::capture_pipeline({{helper, {"stdout-pipe"}}}) == "pipe",
                "external-only capture must not require a temporary directory");
    });
}

void echo_empty_words() {
    const auto output = sash::capture_stdout([] {
        sash::echo({std::string_view{}, "x", "", ""});
        sash::echo({});
    });
    require(output == " x  \n\n", "echo must retain empty-word separators");
}

void nested_capture_and_unwind() {
    std::string target = "unchanged";
    const auto outer = sash::capture_stdout([&] {
        sash::write("before:");
        require(sash::capture_stdout([] { sash::echo({"inner"}); }) == "inner\n", "inner capture");
        try {
            target = sash::capture_stdout([] {
                sash::write("partial");
                sash::write("fail", -1);
            });
        } catch (const sash::CommandError &) {
            sash::write("caught:");
        }
        sash::write("after");
    });
    require(outer == "before:caught:after", "unwinding must restore the enclosing capture");
    require(target == "unchanged", "failed capture must not assign partial output");
}

void capture_attempts() {
    in_child([] {
        const auto complete = sash::try_capture_stdout([] { sash::write("complete\n"); });
        require(std::get<std::string>(complete) == "complete\n",
                "capture attempts retain raw output bytes");
        bool escaped = false;
        const auto outer = sash::capture_stdout([&] {
            sash::write("before:");
            try {
                (void)sash::try_capture_stdout([] {
                    sash::write("unpublished");
                    throw sash::SetupError(std::make_error_code(std::errc::permission_denied),
                                           "capture body marker", 7);
                });
            } catch (const sash::SetupError &error) {
                escaped =
                    error.status() == 7 && error.code() == std::errc::permission_denied &&
                    std::string(error.what()).find("capture body marker") != std::string::npos;
                sash::write("caught:");
            }
            sash::write("after");
        });
        require(escaped && outer == "before:caught:after",
                "body exceptions escape capture I/O outcomes and restore the enclosing capture");

        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get capture attempt fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust capture attempt descriptors");
        bool called = false;
        const auto failed = sash::try_capture_stdout([&] { called = true; });
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore capture attempt fd limit");
        const auto *error = std::get_if<sash::SetupError>(&failed);
        require(error && error->status() == 2 && error->code() == std::errc::too_many_files_open &&
                    !called,
                "capture I/O failure retains its outcome and does not run the body");
        require(sash::capture_stdout([] { sash::write("restored"); }) == "restored",
                "capture attempts release partial setup ownership");
    });
}

void buffer_bytes_and_descriptors() {
    const std::string bytes = std::string(256 * 1024, 'x') + std::string("\0end\r\n\n", 7);
    in_child([&] {
        struct stat before{};
        require(::fstat(1, &before) == 0, "inspect stdout before memory capture");
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get buffer capture fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust buffer capture descriptors");
        const auto captured = sash::capture_buffer([&] {
            struct stat inside{};
            require(::fstat(1, &inside) == 0 && inside.st_dev == before.st_dev &&
                        inside.st_ino == before.st_ino,
                    "memory capture must leave stdout unchanged");
            sash::write({});
            sash::write(bytes);
            bool called = false;
            const auto failed = sash::try_capture_stdout([&] { called = true; });
            const auto *error = std::get_if<sash::SetupError>(&failed);
            require(error && error->code() == std::errc::too_many_files_open && !called,
                    "kernel capture must still need descriptors");
            require(sash::try_write("invalid", -1).status == 2,
                    "memory capture must not intercept other descriptors");
            sash::echo({"", "tail", ""});
        });
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore buffer capture fd limit");
        require(captured == bytes + " tail \n",
                "memory capture preserves counted bytes and resumes after failed kernel setup");
        require(sash::capture_buffer([] {}).empty(), "empty memory capture");
    });
}

void buffer_scopes_and_unwind() {
    const std::string large(8192, 'x');
    std::string target = "unchanged";
    bool body_failed = false;
    bool allocation_failed = false;
    const auto descriptor = sash::capture_stdout([&] {
        const auto outer = sash::capture_buffer([&] {
            sash::write("before:");
            require(sash::capture_buffer([] { sash::echo({"inner"}); }) == "inner\n",
                    "nested memory capture retains its own output");
            require(sash::capture_stdout([] {
                        sash::echo({"kernel"});
                        const auto memory = sash::capture_buffer([] { sash::write("memory"); });
                        sash::write(memory);
                    }) == "kernel\nmemory",
                    "kernel capture suspends the outer buffer and can own an inner buffer");
            try {
                target = sash::capture_buffer([] {
                    sash::write("unpublished");
                    throw sash::SetupError(std::make_error_code(std::errc::permission_denied),
                                           "buffer body marker", 7);
                });
            } catch (const sash::SetupError &error) {
                body_failed =
                    error.status() == 7 && error.code() == std::errc::permission_denied &&
                    std::string(error.what()).find("buffer body marker") != std::string::npos;
                sash::write("caught:");
            }
            try {
                const AllocationFailure failure(4096);
                target = sash::capture_buffer([&] { sash::write(large); });
            } catch (const std::bad_alloc &) {
                allocation_failed = true;
                sash::write("oom:");
            }
            sash::write("after");
        });
        require(outer == "before:caught:oom:after",
                "unwinding restores the enclosing buffer without publishing partial bytes");
        sash::write("visible");
    });
    require(
        descriptor == "visible" && target == "unchanged" && body_failed && allocation_failed,
        "buffer completion restores fd output and preserves body/allocation exception identity");
}

void buffer_children_and_parent_reader() {
    in_child([] {
        const auto descriptor = sash::capture_stdout([] {
            const auto memory = sash::capture_buffer([] {
                sash::write("parent:");
                const auto captured = sash::try_capture_stages(
                    {{"stage", [](const sash::StageContext &) -> std::int64_t {
                          const auto own =
                              sash::capture_buffer([] { sash::write("stage-buffer"); });
                          sash::echo({own});
                          return 0;
                      }}});
                sash::check(captured.pipeline);
                require(captured.output == "stage-buffer\n",
                        "generated stage detaches the parent buffer before creating its own");
                const auto pid =
                    sash::spawn({"job", [](const sash::StageContext &) -> std::int64_t {
                                     sash::write("job:");
                                     return 0;
                                 }});
                require(sash::outcome_status(sash::wait_child(pid)) == 0, "wait for buffered job");
                sash::check(sash::try_read_stages({{"reader",
                                                    [](const sash::StageContext &) -> std::int64_t {
                                                        sash::echo({"row"});
                                                        return 0;
                                                    }}},
                                                  [](sash::LineReader &reader) {
                                                      std::string line;
                                                      while (reader.readline(line)) {
                                                          sash::write(line);
                                                      }
                                                  }));
                sash::write(":end");
            });
            require(memory == "parent:row:end",
                    "parent reader output stays in its buffer across generated launches");
            sash::write("visible");
        });
        require(descriptor == "job:visible",
                "background output uses inherited stdout, never the copied parent buffer");
    });
}

void restored_stdout() {
    in_child([] {
        struct stat before{};
        require(::fstat(1, &before) == 0, "inspect original stdout");
        const int flags = ::fcntl(1, F_GETFD);
        require(flags >= 0 && ::fcntl(1, F_SETFD, flags | FD_CLOEXEC) == 0, "mark stdout cloexec");
        require(sash::capture_stdout([] { sash::write("ok"); }) == "ok", "capture stdout");
        struct stat after{};
        require(::fstat(1, &after) == 0, "inspect restored stdout");
        require(before.st_dev == after.st_dev && before.st_ino == after.st_ino,
                "restore original stdout destination");
        require(::fcntl(1, F_GETFD) == (flags | FD_CLOEXEC), "restore stdout descriptor flags");
    });
    in_child([] {
        require(::close(1) == 0, "close original stdout");
        require(sash::capture_stdout([] { sash::write("closed"); }) == "closed",
                "closed stdout capture");
        errno = 0;
        require(::fcntl(1, F_GETFD) < 0 && errno == EBADF, "restore originally closed stdout");
    });
}

void allocation_failure_and_fd_lifetime() {
    in_child([] {
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust descriptor allocation");
        bool called = false;
        bool failed = false;
#if defined(__APPLE__)
        const char *storage_operation = "create capture file";
#else
        const char *storage_operation = "memfd_create";
#endif
        try {
            (void)sash::capture_stdout([&] { called = true; });
        } catch (const sash::SetupError &error) {
            failed = error.code().value() == EMFILE &&
                     std::string(error.what()).find(storage_operation) != std::string::npos;
        }
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore fd limit");
        require(failed && !called, "capture storage failure must not execute the body");

        auto limited = original;
        limited.rlim_cur = 32;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit descriptors for leak check");
        for (int i = 0; i < 128; ++i) {
            require(sash::capture_stdout([] { sash::write("x"); }) == "x",
                    "capture leaked descriptors");
        }
    });
}

void ecmascript_regex() {
    const auto empty = sash::compile_regex(std::string_view{});
    require(std::regex_search(std::string{}, empty), "empty pattern");
    const auto repeated = sash::compile_regex(R"(^([a-z]+)-\1$)");
    require(std::regex_match(std::string("go-go"), repeated), "ECMAScript backreference");
    require(!std::regex_match(std::string("go-no"), repeated), "regex non-match");
    bool failed = false;
    try {
        (void)sash::compile_regex("[");
    } catch (const sash::CommandError &error) {
        failed = error.status() == 2;
    }
    require(failed, "invalid regex must not become a non-match");
    require(sash::is_regex("") && sash::is_regex(R"(^([a-z]+)-\1$)") && !sash::is_regex("[") &&
                !sash::is_regex(std::string_view("a\0b", 3)) && sash::is_regex(R"(a\x00b)"),
            "r? distinguishes malformed/NUL candidates from valid actual-engine patterns");

    bool allocation_failed = false;
    const auto before = rejected_allocations;
    try {
        AllocationFailure failure(1);
        (void)sash::is_regex("abc");
    } catch (const std::bad_alloc &) {
        allocation_failed = true;
    }
    require(allocation_failed && rejected_allocations > before,
            "r? must propagate allocation failure rather than answer false");

#ifdef _GLIBCXX_REGEX_STATE_LIMIT
    bool resource_failed = false;
    try {
        (void)sash::is_regex("a{" + std::to_string(_GLIBCXX_REGEX_STATE_LIMIT) + "}");
    } catch (const std::regex_error &error) {
        resource_failed = error.code() == std::regex_constants::error_space;
    }
    require(resource_failed, "r? must propagate the engine's resource-limit failure");
#endif

    const auto removed = sash::sub_result("a", sash::compile_regex("a"), "");
    const auto missed = sash::gsub_result("abc", sash::compile_regex("z"), "");
    const auto empty_match = sash::match_result("", empty);
    const auto no_match = sash::match_result("a", sash::compile_regex("z"));
    require(removed.matched && removed.text.empty() && !missed.matched && missed.text == "abc" &&
                empty_match.matched && empty_match.text.empty() && !no_match.matched &&
                no_match.text.empty(),
            "regex text and verdict are independent, including empty success and unchanged miss");
}

void process_outcomes(const std::string &helper) {
    for (const int status : {0, 7, 127, 128 + SIGTERM}) {
        const auto result = sash::try_execute(helper, {"exit", std::to_string(status)});
        const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
        require(exit != nullptr && exit->status == status, "retain a real child exit");
        require(result.success() == (status == 0), "only exit zero is successful");
        if (status != 0) {
            bool checked = false;
            try {
                sash::check(result);
            } catch (const sash::CommandError &error) {
                checked = error.status() == status;
            }
            require(checked, "checked child exit must retain the status");
        }
    }
    const auto signaled = sash::try_execute(helper, {"signal", std::to_string(SIGTERM)});
    const auto *signal = std::get_if<sash::ProcessSignal>(&signaled.outcome);
    require(signal != nullptr && signal->number == SIGTERM && !signaled.success(),
            "signal termination must remain distinct from an encoded normal exit");
    bool checked = false;
    try {
        sash::check(signaled);
    } catch (const sash::CommandError &error) {
        checked = error.status() == 128 + SIGTERM;
    }
    require(checked, "encode a signal only at the checked boundary");
}

void process_program_boundary(const std::string &helper) {
    const auto handled = run_child([&] {
        if (sash::try_execute(helper, {"exit", "7"}).success()) {
            return 1;
        }
        (void)sash::try_execute(helper, {"exit", "9"});
        const auto missing = sash::try_execute(helper + ".missing");
        return std::holds_alternative<sash::SetupError>(missing.outcome) ? 0 : 1;
    });
    require(handled.status == 0 && handled.diagnostic.empty(),
            "caught and discarded process failures must be silent and continue");

    const auto aborted = run_child([&] {
        return sash::run("./demo", [&] {
            sash::execute(helper, {"exit", "7"});
            std::_Exit(99);
        });
    });
    require(aborted.status == 7 &&
                aborted.diagnostic == "./demo: " + helper + ": command failed (exit 7)\n",
            "an uncaught process failure must report once and stop later work");

    const auto setup = run_child([&] {
        return sash::run("./demo", [&] {
            sash::execute(helper + ".missing");
            std::_Exit(99);
        });
    });
    const auto reason = std::error_code(ENOENT, std::generic_category()).message();
    require(setup.status == 127 &&
                setup.diagnostic == "./demo: exec " + helper + ".missing: " + reason + "\n",
            "an uncaught exec error projects status 127 and retains its OS reason");
}

void external_output(const std::string &helper) {
    const std::vector<std::string> words{
        "alpha beta", "", "'quoted'", "$HOME; $(echo bad)", "*", "<", ">", "\\", "\n"};
    std::vector<std::string> arguments{"args"};
    std::string expected;
    for (const auto &word : words) {
        arguments.push_back(word);
        expected += word;
        expected += '\0';
    }
    require(sash::capture_stdout([&] { sash::execute(helper, arguments); }) == expected,
            "arguments must survive without shell parsing or losing empty words");
    require(sash::capture_stdout([&] { sash::execute(helper, {"args"}); }).empty(),
            "no arguments must remain distinct from an empty argument");

    expected.assign(256 * 1024, 'x');
    expected.append("\0end\n\n", 6);
    expected += "parent";
    require(sash::capture_stdout([&] {
                sash::execute(helper, {"binary"});
                sash::write("parent");
            }) == expected,
            "external binary output must share capture position with later parent output");

    std::string target = "unchanged";
    const auto output = sash::capture_stdout([&] {
        try {
            target = sash::capture_stdout([&] {
                sash::execute(helper, {"args", "partial"});
                sash::execute(helper, {"exit", "7"});
            });
        } catch (const sash::CommandError &) {
            sash::write("caught");
        }
    });
    require(output == "caught" && target == "unchanged",
            "external failure must restore capture before reporting or assigning");

    in_child([&] {
        const std::string value = "spaces=$HOME; literal";
        require(::setenv("SASH_CPP_LAUNCH_TEST", value.c_str(), 1) == 0, "set helper environment");
        require(sash::capture_stdout(
                    [&] { sash::execute(helper, {"env", "SASH_CPP_LAUNCH_TEST"}); }) == value,
                "inherit the actual environment without interpretation");
        const auto directory = std::filesystem::absolute(helper).parent_path().string();
        require(::setenv("PATH", directory.c_str(), 1) == 0, "set helper PATH");
        const auto bare = std::filesystem::path(helper).filename().string();
        require(!std::filesystem::exists(bare), "bare helper must not be in the working directory");
        const auto result = sash::try_execute(bare, {"exit", "0"});
        const auto *error = std::get_if<sash::SetupError>(&result.outcome);
        require(error != nullptr && error->code().value() == ENOENT, "do not search PATH");
    });
}

void exec_failures(const std::string &helper) {
    const auto directory = std::filesystem::path(helper).parent_path();
    for (const auto &fixture : {std::pair{helper + ".missing", ENOENT},
                                std::pair{(directory / "not-executable").string(), EACCES},
                                std::pair{(directory / "no-shebang").string(), ENOEXEC}}) {
        const auto result = sash::try_execute(fixture.first);
        const auto *error = std::get_if<sash::SetupError>(&result.outcome);
        require(error != nullptr && error->code().value() == fixture.second,
                "exec failure must not become a child exit or a shell fallback");
        bool checked = false;
        try {
            sash::check(result);
        } catch (const sash::SetupError &failure) {
            checked = failure.code().value() == fixture.second;
        }
        require(checked, "checked setup failure must retain its type and errno");
    }
    const auto output = sash::capture_stdout([&] {
        const auto path = helper + std::string("\0ignored", 8);
        const auto bad_path = sash::try_execute(path, {"args", "must not run"});
        const auto bad_argument = sash::try_execute(helper, {"args", std::string("one\0two", 7)});
        for (const auto *result : {&bad_path, &bad_argument}) {
            const auto *error = std::get_if<sash::SetupError>(&result->outcome);
            require(error != nullptr && error->code() == std::errc::invalid_argument,
                    "reject interior NUL before starting an executable");
        }
    });
    require(output.empty(), "invalid arguments must not run a truncated command");
}

void process_replacement_failures(const std::string &helper) {
    const auto directory = std::filesystem::path(helper).parent_path();
    for (const auto &fixture : {std::pair{helper + ".missing", ENOENT},
                                std::pair{(directory / "not-executable").string(), EACCES},
                                std::pair{(directory / "no-shebang").string(), ENOEXEC}}) {
        const auto result = run_child([&] {
            bool caught = false;
            int errors = 0;
            const auto status = sash::run(
                "replacement",
                [&] {
                    try {
                        sash::exec_program(fixture.first);
                    } catch (const sash::SetupError &) {
                        caught = true;
                    }
                },
                [](const sash::Shutdown &) {
                    throw std::runtime_error("replacement entered EXIT");
                },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(shutdown.reason == sash::ShutdownReason::Failure &&
                                shutdown.status == 127,
                            "exec syscall failure enters ERR with status 127");
                });
            require(!caught && errors == 1,
                    "replacement failure is terminal, not inspectable setup");
            return status;
        });
        require(result.status == 127 &&
                    result.diagnostic.find("exec " + fixture.first) != std::string::npos &&
                    result.diagnostic.find(
                        std::error_code(fixture.second, std::generic_category()).message()) !=
                        std::string::npos &&
                    std::count(result.diagnostic.begin(), result.diagnostic.end(), '\n') == 1,
                "replacement retains one errno diagnostic and never falls back to a shell");
    }
    for (const bool bad_path : {false, true}) {
        const auto result = run_child([&] {
            return sash::run(
                "nul-replacement",
                [&] {
                    sash::exec_program(bad_path ? helper + std::string("\0ignored", 8) : helper,
                                       {"args", std::string("one\0two", 7)});
                },
                nullptr,
                [](const sash::Shutdown &shutdown) {
                    require(shutdown.status == 1, "replacement argv guards use terminal status 1");
                });
        });
        require(result.status == 1 && result.diagnostic.find("NUL") != std::string::npos &&
                    std::count(result.diagnostic.begin(), result.diagnostic.end(), '\n') == 1,
                "replacement rejects NUL without executing a truncated command");
    }
    for (const bool from_err : {false, true}) {
        const auto result = run_child([&] {
            int errors = 0;
            const auto status = sash::run(
                "handler-replacement",
                [&] {
                    if (from_err) {
                        sash::fail_program(7);
                    }
                    sash::exit_program(7);
                },
                [&](const sash::Shutdown &) { sash::exec_program(helper + ".missing"); },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    if (from_err) {
                        sash::exec_program(helper + ".missing");
                    }
                    require(shutdown.status == 127, "failed EXIT replacement enters ERR");
                });
            require(errors == 1, "failed ERR replacement must not reenter the handler");
            return status;
        });
        require(result.status == 127 &&
                    std::count(result.diagnostic.begin(), result.diagnostic.end(), '\n') == 1,
                "handler replacement failure reports once and terminates");
    }
}

std::vector<std::string> descriptor_probe_arguments() {
    std::vector<std::string> arguments{"fds"};
    for (int fd = 3; fd < 128; ++fd) {
        const int flags = ::fcntl(fd, F_GETFD);
        if (flags >= 0 && (flags & FD_CLOEXEC) == 0) {
            arguments.push_back(std::to_string(fd));
        } else if (flags < 0) {
            require(errno == EBADF, "inspect inherited descriptors");
        }
    }
    return arguments;
}

void process_descriptors(const std::string &helper) {
    for (int fd = 0; fd < 3; ++fd) {
        in_child([&] {
            const int flags = ::fcntl(fd, F_GETFD);
            int saved = -1;
            if (flags >= 0) {
                saved = ::fcntl(fd, F_DUPFD_CLOEXEC, 3);
                require(saved >= 0 && ::close(fd) == 0, "close a standard descriptor");
            } else {
                require(errno == EBADF, "inspect standard descriptor");
            }
            const auto result = sash::try_execute(helper, {"closed", std::to_string(fd)});
            const bool closed = ::fcntl(fd, F_GETFD) < 0 && errno == EBADF;
            if (saved >= 0) {
                require(::dup2(saved, fd) == fd && ::fcntl(fd, F_SETFD, flags) == 0 &&
                            ::close(saved) == 0,
                        "restore test descriptor");
            }
            require(result.success() && closed,
                    "exec error channels must preserve closed standard descriptors");
        });
    }
    in_child([&] {
        const auto arguments = descriptor_probe_arguments();
        require(sash::capture_stdout([&] {
                    sash::execute(helper, arguments);
                    sash::write("parent");
                }) == "parent",
                "capture and exec-private descriptors must not survive exec");
    });
}

void partial_error_pipe(const std::string &helper) {
    const int available = ::fcntl(2, F_DUPFD_CLOEXEC, 3);
    require(available >= 0 && ::close(available) == 0, "locate the first free private descriptor");
    if (::close(0) < 0) {
        require(errno == EBADF, "close test stdin");
    }
    struct rlimit original{};
    require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get partial-pipe fd limit");
    auto limited = original;
    limited.rlim_cur = static_cast<rlim_t>(available + 1);
    require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit private descriptor relocation");
    const auto result = sash::try_execute(helper, {"exit", "0"});
    require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore partial-pipe fd limit");
    const auto *error = std::get_if<sash::SetupError>(&result.outcome);
    require(error != nullptr && error->code().value() == EMFILE &&
                std::string(error->what()).find("save descriptor") != std::string::npos,
            "pipe creation must succeed but relocation must fail");
    require(::fcntl(0, F_GETFD) < 0 && errno == EBADF, "failed setup must leave stdin closed");
    require(::fcntl(available, F_GETFD) < 0 && errno == EBADF,
            "failed relocation must release both pipe ends");
}

void process_resources(const std::string &helper) {
    in_child([&] {
        const auto output = sash::capture_stdout([&] {
            struct rlimit original{};
            require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get process fd limit");
            auto none = original;
            none.rlim_cur = 0;
            require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust process descriptors");
            const auto result = sash::try_execute(helper, {"args", "must not run"});
            require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore process fd limit");
            const auto *error = std::get_if<sash::SetupError>(&result.outcome);
            require(error != nullptr && error->code().value() == EMFILE &&
                        std::string(error->what()).find("create exec error pipe") !=
                            std::string::npos,
                    "error-pipe allocation failure must not become an ordinary exit");
        });
        require(output.empty(), "failed setup must not execute the command");
    });
    in_child([&] { partial_error_pipe(helper); });
    in_child([&] {
        struct rlimit limit{};
        require(::getrlimit(RLIMIT_NOFILE, &limit) == 0, "get process leak-check fd limit");
        limit.rlim_cur = std::min(limit.rlim_cur, rlim_t{32});
        require(::setrlimit(RLIMIT_NOFILE, &limit) == 0, "limit process descriptors");
        for (int i = 0; i < 64; ++i) {
            require(sash::try_execute(helper, {"exit", "0"}).success(),
                    "process descriptors leaked");
        }
        int status;
        errno = 0;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "foreground children must already be reaped");
    });
    in_child([&] {
        require(std::signal(SIGCHLD, SIG_IGN) != SIG_ERR, "ignore SIGCHLD for wait-error fixture");
        const auto result = sash::try_execute(helper, {"exit", "0"});
        const auto *error = std::get_if<sash::SetupError>(&result.outcome);
        require(error != nullptr && error->code().value() == ECHILD,
                "unavailable child status must be a wait error, not success");
    });
}

void reader_records(const std::string &helper) {
    const std::vector<std::string> expected{"alpha", "", std::string("nul\0inside\r", 11), "last"};
    std::vector<std::string> records;
    sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &input) {
        std::string line = "old";
        while (input.readline(line)) {
            records.push_back(line);
        }
        require(line.empty(), "EOF must clear the line target");
        line = "old again";
        require(!input.readline(line) && line.empty(), "repeated EOF must clear the target");
    });
    require(records == expected, "readline must preserve binary records and an unterminated tail");
    sash::read_from(helper, {"exit", "0"}, [&](sash::LineReader &input) {
        std::string line = "old";
        require(!input.readline(line) && line.empty(),
                "empty input must be EOF, not an empty line");
    });
    sash::read_from(helper, {"binary"}, [&](sash::LineReader &input) {
        std::string line;
        require(input.readline(line) &&
                    line == std::string(256 * 1024, 'x') + std::string("\0end", 4),
                "read a binary line larger than pipe capacity");
        require(input.readline(line) && line.empty(), "a terminated empty record is successful");
        require(!input.readline(line) && line.empty(), "newline must not invent a final record");
    });
}

void reader_streaming(const std::string &helper) {
    in_child([&] {
        int control[2];
        require(::pipe(control) == 0 && ::fcntl(control[1], F_SETFD, FD_CLOEXEC) == 0,
                "create handshake channel");
        sash::read_from(helper, {"handshake", std::to_string(control[0])},
                        [&](sash::LineReader &input) {
                            std::string line;
                            const bool ready = input.readline(line) && line == "ready";
                            sash::write("Y", control[1]);
                            require(::close(control[1]) == 0, "close handshake writer");
                            require(ready, "consumer must run before producer can finish");
                            require(input.readline(line) && line == "done",
                                    "producer must see consumer's handshake");
                            require(!input.readline(line), "handshake producer must reach EOF");
                        });
        require(::close(control[0]) == 0, "close handshake reader");
    });
}

void reader_outcomes(const std::string &helper) {
    for (const int status : {7, 127}) {
        int consumed = 0;
        const auto result = sash::try_read_from(helper, {"records", std::to_string(status)},
                                                [&](sash::LineReader &input) {
                                                    std::string line;
                                                    while (input.readline(line)) {
                                                        ++consumed;
                                                    }
                                                });
        const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
        require(exit != nullptr && exit->status == status && consumed == 4,
                "consume streaming effects before evaluating a producer's nonzero exit");
        bool checked = false;
        try {
            sash::check(result);
        } catch (const sash::CommandError &error) {
            checked = error.status() == status;
        }
        require(checked, "checking a producer must retain its exit status");
    }
    bool called = false;
    const auto missing =
        sash::try_read_from(helper + ".missing", {}, [&](sash::LineReader &) { called = true; });
    const auto *error = std::get_if<sash::SetupError>(&missing.outcome);
    require(error != nullptr && error->code().value() == ENOENT && !called,
            "failed exec must not invoke a consumer or become exit 127");
    const auto nul = sash::try_read_from(helper, {"args", std::string("one\0two", 7)},
                                         [&](sash::LineReader &) { called = true; });
    error = std::get_if<sash::SetupError>(&nul.outcome);
    require(error != nullptr && error->code() == std::errc::invalid_argument && !called,
            "a reader command must share argv NUL checks before running");
    in_child([&] {
        default_signal(SIGPIPE);
        const auto early = sash::try_read_from(helper, {"flood"}, [](sash::LineReader &) {});
        const auto *signal = std::get_if<sash::ProcessSignal>(&early.outcome);
        require(signal != nullptr && signal->number == SIGPIPE,
                "close an early reader before waiting and retain the producer's SIGPIPE");
        bool preserved = false;
        try {
            (void)sash::try_read_from(helper, {"flood"}, [](sash::LineReader &) {
                throw sash::SetupError(std::make_error_code(std::errc::permission_denied),
                                       "consumer marker");
            });
        } catch (const sash::SetupError &failure) {
            preserved = failure.code() == std::errc::permission_denied &&
                        std::string(failure.what()).find("consumer marker") != std::string::npos;
        }
        require(preserved, "consumer failure must propagate, not become the producer's result");
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "early and unwound producers must both be reaped");
    });
}

void install_stdin(std::string_view bytes) {
    int input[2];
    require(::pipe(input) == 0, "create original stdin");
    sash::write(bytes, input[1]);
    require(::close(input[1]) == 0, "close original stdin writer");
    if (input[0] != 0) {
        require(::dup2(input[0], 0) == 0 && ::close(input[0]) == 0, "install original stdin");
    }
}

void standalone_reader() {
    in_child([] {
        install_stdin(std::string("first\n\nnul\0inside\r\nlast", 23));
        std::string line = "old";
        require(sash::readline(line) && line == "first", "standalone first line");
        char next = 0;
        require(::read(0, &next, 1) == 1 && next == '\n',
                "standalone readline must not consume another reader's bytes");
        require(sash::readline(line) && line == std::string("nul\0inside\r", 11),
                "standalone readline preserves NUL and carriage return");
        require(sash::readline(line) && line == "last", "standalone unterminated tail");
        require(!sash::readline(line) && line.empty(), "standalone EOF publishes an empty value");
        line = "kept";
        require(::close(0) == 0, "close standalone reader input");
        bool failed = false;
        try {
            (void)sash::readline(line);
        } catch (const sash::SetupError &error) {
            failed = error.code() == std::errc::bad_file_descriptor;
        }
        require(failed && line == "kept", "failed standalone read preserves the ordinary target");
    });
    in_child([] {
        install_stdin(std::string(64, 'x') + "\n");
        std::string line = "kept";
        bool failed = false;
        try {
            const AllocationFailure fault(31);
            (void)sash::readline(line);
        } catch (const std::bad_alloc &) {
            failed = true;
        }
        require(failed && line == "kept", "failed line construction publishes no partial value");
    });
}

void reader_scopes(const std::string &helper) {
    in_child([&] {
        install_stdin("program stdin");
        const auto descriptor_probe = descriptor_probe_arguments();
        std::vector<std::string> outer_records;
        const auto output = sash::capture_stdout([&] {
            sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &outer) {
                std::string line;
                while (outer.readline(line)) {
                    outer_records.push_back(line);
                    int inner_records = 0;
                    sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &inner) {
                        sash::execute(helper, descriptor_probe);
                        std::string nested;
                        while (inner.readline(nested)) {
                            ++inner_records;
                        }
                    });
                    require(inner_records == 4, "nested reader must have its own stream");
                    require(sash::capture_stdout([&] {
                                sash::execute(helper, {"args", "inner"});
                            }) == std::string("inner\0", 6),
                            "capture inside reader must use its own stdout and child");
                    if (outer_records.size() == 1) {
                        require(sash::capture_stdout([&] { sash::execute(helper, {"stdin"}); }) ==
                                    "program stdin",
                                "a command in the reader body must inherit program stdin");
                    }
                    sash::write("body\n");
                }
            });
            sash::write("after\n");
        });
        require(outer_records.size() == 4 && outer_records.back() == "last",
                "inner readers and captures must not steal outer records");
        require(output == "body\nbody\nbody\nbody\nafter\n",
                "reader commands must not rebind the parent's captured stdout");
    });
}

std::int64_t reader_pid(sash::LineReader &input) {
    std::string line;
    require(input.readline(line), "producer must report its pid");
    const auto pid = std::stoll(line);
    require(pid > 0, "producer pid must be positive");
    return pid;
}

std::int64_t await_job_release(int reader, int writer) {
    if (::close(writer) < 0) {
        return 78;
    }
    pollfd input{reader, POLLIN, 0};
    int ready;
    do {
        ready = ::poll(&input, 1, 2000);
    } while (ready < 0 && errno == EINTR);
    char reply = 0;
    return ready > 0 && ::read(reader, &reply, 1) == 1 && reply == 'Y' ? 7 : 79;
}

void generated_job_lifetime() {
    in_child([] {
        int control[2];
        require(::pipe(control) == 0, "create job completion handshake");
        std::int64_t pid = -1;
        int changed = 0, exits = 0, errors = 0;
        const auto status = sash::run(
            "job-parent",
            [&] {
                pid = sash::spawn({"job", [&](const sash::StageContext &) -> std::int64_t {
                                       changed = 1;
                                       return await_job_release(control[0], control[1]);
                                   }});
            },
            [&](const sash::Shutdown &) { ++exits; }, [&](const sash::Shutdown &) { ++errors; });
        require(::write(control[1], "Y", 1) == 1, "release job after parent run completed");
        require(::close(control[0]) == 0 && ::close(control[1]) == 0, "close job handshake");
        const auto waited = sash::wait_child(pid);
        require(
            status == 0 && changed == 0 && exits == 1 && errors == 0 && waited.pid == pid &&
                sash::outcome_status(waited) == 7,
            "launch and parent completion must not await the job or inherit its writes/handlers");
        require(sash::wait_child(pid).pid == -1, "a completed job is reaped only once");
    });
}

void generated_job_isolation(const std::string &helper) {
    in_child([&] {
        default_signal(SIGPIPE);
        int control[2];
        require(::pipe(control) == 0, "create reader/job handshake");
        std::int64_t pid = -1;
        const auto producer =
            sash::try_read_from(helper, {"flood-records"}, [&](sash::LineReader &input) {
                std::string first;
                require(input.readline(first), "start reader producer before launching job");
                pid = sash::spawn({"isolated-job", [&](const sash::StageContext &) -> std::int64_t {
                                       bool refused = false;
                                       try {
                                           std::string inherited;
                                           (void)input.readline(inherited);
                                       } catch (const sash::SetupError &error) {
                                           refused =
                                               error.code() == std::errc::operation_not_permitted;
                                       }
                                       const auto released =
                                           await_job_release(control[0], control[1]);
                                       return refused ? released : 80;
                                   }});
            });
        require(::write(control[1], "Y", 1) == 1, "release job after producer completion");
        require(::close(control[0]) == 0 && ::close(control[1]) == 0, "close reader/job handshake");
        const auto waited = sash::wait_child(pid);
        require(sash::outcome_status(producer) == 128 + SIGPIPE && waited.pid == pid &&
                    sash::outcome_status(waited) == 7,
                "a live job must close inherited private reader fds and reject copied readers");
    });
}

void generated_job_failures(const std::string &helper) {
    RedirectFiles files;
    for (int kind : {0, 1, 2}) {
        const auto result = run_child([&] {
            return sash::run("job-parent", [&] {
                const auto pid = sash::spawn(
                    {"job", [&](const sash::StageContext &context) -> std::int64_t {
                         if (kind == 0) {
                             context.redirect(sash::Redirect::write(files.path("missing/file")));
                         }
                         if (kind == 1) {
                             context.exec(helper + ".missing", {});
                         }
                         throw sash::CommandError(17, "job body marker");
                     }});
                const auto waited = sash::wait_child(pid);
                require(waited.pid == pid && sash::outcome_status(waited) == (kind == 0   ? 2
                                                                              : kind == 1 ? 127
                                                                                          : 17),
                        "job failures must retain their own terminal status");
            });
        });
        const auto marker = kind == 2 ? "job body marker" : "No such file or directory";
        require(result.status == 0 && result.diagnostic.find(marker) != std::string::npos &&
                    std::count(result.diagnostic.begin(), result.diagnostic.end(), '\n') == 1,
                "a job without a completion owner must report its failure exactly once");
    }
    for (const sash::Stage &job :
         {sash::Stage{"empty", {}},
          sash::Stage{"marked", [](const sash::StageContext &) -> std::int64_t { return 0; },
                      sash::StageMark::Discard}}) {
        bool refused = false;
        try {
            (void)sash::spawn(job);
        } catch (const sash::SetupError &error) {
            refused = error.code() == std::errc::invalid_argument;
        }
        require(refused, "job launch requires an unmarked callback");
    }
}

void public_wait_outcomes(const std::string &helper) {
    in_child([&] {
        for (bool any : {false, true}) {
            for (int status : {0, 7, 128 + SIGTERM}) {
                const auto result = sash::try_read_from(
                    helper, {"pid-exit", std::to_string(status)}, [&](sash::LineReader &input) {
                        const auto pid = reader_pid(input);
                        const auto waited = [&] {
                            const AllocationFailure fault(1);
                            return sash::wait_child(any ? std::nullopt : std::optional{pid});
                        }();
                        const auto *exit = std::get_if<sash::ProcessExit>(&waited.outcome);
                        require(waited.pid == pid && exit != nullptr && exit->status == status &&
                                    sash::outcome_status(waited) == status,
                                "public wait must return the actual pid and full child exit");
                        const auto repeated = sash::wait_child(pid);
                        const auto *error = std::get_if<std::error_code>(&repeated.outcome);
                        require(repeated.pid == -1 && error != nullptr &&
                                    error->value() == ECHILD &&
                                    sash::outcome_status(repeated) == -1,
                                "public wait must not replay a retained completion");
                    });
                const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
                require(exit != nullptr && exit->status == status,
                        "reader must reuse the publicly reaped exit, including zero");
            }
        }
        const auto result = sash::try_read_from(
            helper, {"pid-signal", std::to_string(SIGTERM)}, [&](sash::LineReader &input) {
                const auto pid = reader_pid(input);
                const auto waited = sash::wait_child(pid);
                const auto *signal = std::get_if<sash::ProcessSignal>(&waited.outcome);
                require(waited.pid == pid && signal != nullptr && signal->number == SIGTERM &&
                            sash::outcome_status(waited) == 128 + SIGTERM,
                        "public wait must distinguish a signal from the same numeric exit");
            });
        const auto *signal = std::get_if<sash::ProcessSignal>(&result.outcome);
        require(signal != nullptr && signal->number == SIGTERM,
                "reader must retain the actual signal outcome");
        const auto missing = sash::wait_child();
        const auto *error = std::get_if<std::error_code>(&missing.outcome);
        require(missing.pid == -1 && error != nullptr && error->value() == ECHILD &&
                    sash::outcome_status(missing) == -1,
                "wait-any without children returns an explicit error and negative pid/status");
        for (const auto selector :
             {std::numeric_limits<std::int64_t>::min(), std::numeric_limits<std::int64_t>::max()}) {
            const auto invalid = sash::wait_child(selector);
            const auto *cause = std::get_if<std::error_code>(&invalid.outcome);
            require(invalid.pid == -1 && cause != nullptr && *cause == std::errc::invalid_argument,
                    "an unrepresentable wait selector must not select a different child");
        }
        const auto group =
            sash::try_read_from(helper, {"group-exit", "13"}, [&](sash::LineReader &input) {
                const auto pid = reader_pid(input);
                const auto current_group = sash::wait_child(0);
                const auto *cause = std::get_if<std::error_code>(&current_group.outcome);
                require(current_group.pid == -1 && cause != nullptr && cause->value() == ECHILD,
                        "explicit zero selects the caller's process group, not every child");
                const auto selected_group = sash::wait_child(-pid);
                require(selected_group.pid == pid && sash::outcome_status(selected_group) == 13,
                        "a negative selector waits for a child in the named process group");
            });
        require(sash::outcome_status(group) == 13,
                "group-selected public waits retain the producer's completion");
        const auto child = ::fork();
        require(child >= 0, "fork an unregistered child");
        if (child == 0) {
            std::_Exit(11);
        }
        const auto unregistered = sash::wait_child(child);
        const auto *exit = std::get_if<sash::ProcessExit>(&unregistered.outcome);
        require(unregistered.pid == child && exit != nullptr && exit->status == 11,
                "public wait may reap an ordinary process-owned child without a job table");
    });
}

void reader_public_waits(const std::string &helper) {
    in_child([&] {
        const auto pipeline = sash::try_read_pipeline(
            {{helper, {"pid-exit", "7"}}, {helper, {"relay", "3"}}}, [&](sash::LineReader &input) {
                const auto first = reader_pid(input);
                const auto one = sash::wait_child(first);
                const auto two = sash::wait_child();
                require(one.pid == first && sash::outcome_status(one) == 7 && two.pid > 0 &&
                            two.pid != first && sash::outcome_status(two) == 3,
                        "public waits must identify both pipeline children separately");
            });
        require(pipeline.setup_errors.empty() && pipeline.stages.size() == 2 &&
                    pipeline.stages[0] && pipeline.stages[1] &&
                    sash::outcome_status(*pipeline.stages[0]) == 7 &&
                    sash::outcome_status(*pipeline.stages[1]) == 3 &&
                    sash::outcome_status(pipeline) == 7,
                "completion must retain all publicly reaped stages in source order");
        const auto outer =
            sash::try_read_from(helper, {"pid-exit", "5"}, [&](sash::LineReader &input) {
                const auto outer_pid = reader_pid(input);
                const auto inner =
                    sash::try_read_from(helper, {"pid-exit", "9"}, [&](sash::LineReader &nested) {
                        const auto inner_pid = reader_pid(nested);
                        const auto outer_wait = sash::wait_child(outer_pid);
                        const auto inner_wait = sash::wait_child(inner_pid);
                        require(outer_wait.pid == outer_pid &&
                                    sash::outcome_status(outer_wait) == 5 &&
                                    inner_wait.pid == inner_pid &&
                                    sash::outcome_status(inner_wait) == 9,
                                "a wait inside an inner reader may reap the outer producer");
                    });
                require(sash::outcome_status(inner) == 9,
                        "inner completion must retain only its own outcome");
            });
        require(sash::outcome_status(outer) == 5,
                "outer completion must retain its outcome after the inner scope ends");

        struct Stop {};
        bool stopped = false;
        try {
            sash::read_from(helper, {"pid-exit", "7"}, [&](sash::LineReader &input) {
                const auto waited = sash::wait_child(reader_pid(input));
                require(sash::outcome_status(waited) == 7, "reap before unwinding the reader");
                throw Stop{};
            });
        } catch (const Stop &) {
            stopped = true;
        }
        require(stopped, "reader cleanup must not reap again or replace an active transfer");

        pid_t forked = -1;
        const auto parent =
            sash::try_read_from(helper, {"pid-exit", "7"}, [&](sash::LineReader &input) {
                require(sash::outcome_status(sash::wait_child(reader_pid(input))) == 7,
                        "retain a parent-owned outcome before a fork");
                forked = ::fork();
                require(forked >= 0, "fork with a retained parent completion");
            });
        if (forked == 0) {
            const auto *error = std::get_if<sash::SetupError>(&parent.outcome);
            std::_Exit(error != nullptr && error->code().value() == ECHILD ? 0 : 1);
        }
        require(sash::outcome_status(parent) == 7 &&
                    sash::outcome_status(sash::wait_child(forked)) == 0,
                "a forked child must not adopt a parent's cached completion");
    });
}

void public_wait_interrupted(const std::string &helper) {
    const auto result =
        sash::try_read_from(helper, {"pid-exit", "7"}, [&](sash::LineReader &input) {
            const auto waited = sash::wait_child(reader_pid(input));
            const auto *error = std::get_if<std::error_code>(&waited.outcome);
            require(waited.pid == -1 && error != nullptr && error->value() == EINTR &&
                        sash::outcome_status(waited) == -1,
                    "an interrupted public wait returns the error rather than retrying");
        });
    const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
    require(exit != nullptr && exit->status == 7,
            "an interrupted public wait must leave the child for reader completion");
}

void reader_resources(const std::string &helper) {
    for (int fd = 0; fd < 3; ++fd) {
        in_child([&] {
            if (::close(fd) < 0) {
                require(errno == EBADF, "close standard descriptor for reader");
            }
            int count = 0;
            sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &input) {
                std::string line;
                while (input.readline(line)) {
                    ++count;
                }
            });
            require(count == 4 && ::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                    "reader plumbing must leave closed standard descriptors closed");
            count = 0;
            sash::read_pipeline({{helper, {"records", "0"}}, {helper, {"relay"}}},
                                [&](sash::LineReader &input) {
                                    std::string line;
                                    while (input.readline(line)) {
                                        ++count;
                                    }
                                });
            require(count == 4 && ::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                    "pipeline wiring must preserve closed parent standard descriptors");
        });
    }
    in_child([&] {
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get reader fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust reader descriptors");
        bool called = false;
        const auto result = sash::try_read_from(helper, {"records", "0"},
                                                [&](sash::LineReader &) { called = true; });
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore reader fd limit");
        const auto *error = std::get_if<sash::SetupError>(&result.outcome);
        require(error != nullptr && error->code().value() == EMFILE && !called &&
                    std::string(error->what()).find("create command output pipe") !=
                        std::string::npos,
                "failed output-pipe construction must not invoke a consumer");
        auto limited = original;
        limited.rlim_cur = std::min(limited.rlim_cur, rlim_t{32});
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit reader leak-check descriptors");
        for (int i = 0; i < 32; ++i) {
            sash::read_from(helper, {"exit", "0"}, [](sash::LineReader &) {});
        }
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "reader completion must reap every producer without leaking descriptors");
    });
}

void pipeline_streaming(const std::string &helper) {
    sash::read_pipeline({{helper, {"binary"}}, {helper, {"relay"}}, {helper, {"relay"}}},
                        [&](sash::LineReader &input) {
                            std::string line;
                            require(input.readline(line) && line == std::string(256 * 1024, 'x') +
                                                                        std::string("\0end", 4),
                                    "stream a large binary line through multiple stages");
                            require(input.readline(line) && line.empty(), "retain the empty line");
                            require(!input.readline(line), "pipeline must deliver EOF");
                        });
    in_child([&] {
        int control[2];
        require(::pipe(control) == 0 && ::fcntl(control[1], F_SETFD, FD_CLOEXEC) == 0,
                "create pipeline handshake");
        sash::read_pipeline(
            {{helper, {"handshake", std::to_string(control[0])}},
             {helper, {"relay"}},
             {helper, {"relay"}}},
            [&](sash::LineReader &input) {
                std::string line;
                const bool ready = input.readline(line) && line == "ready";
                sash::write("Y", control[1]);
                require(::close(control[1]) == 0 && ready, "all stages must run before waiting");
                require(input.readline(line) && line == "done", "relay the consumer handshake");
                require(!input.readline(line), "handshake must reach pipeline EOF");
            });
        require(::close(control[0]) == 0, "close pipeline handshake reader");
    });
}

void pipeline_outcomes(const std::string &helper) {
    for (const auto &[statuses, first_failure] :
         {std::pair{std::array{7, 0, 0}, 7}, std::pair{std::array{7, 3, 2}, 7},
          std::pair{std::array{0, 4, 0}, 4}, std::pair{std::array{3, 7, 9}, 3}}) {
        int consumed = 0;
        const auto result =
            sash::try_read_pipeline({{helper, {"records", std::to_string(statuses[0])}},
                                     {helper, {"relay", std::to_string(statuses[1])}},
                                     {helper, {"relay", std::to_string(statuses[2])}}},
                                    [&](sash::LineReader &input) {
                                        std::string line;
                                        while (input.readline(line)) {
                                            ++consumed;
                                        }
                                    });
        require(!result.success() && result.setup_errors.empty() && consumed == 4,
                "upstream failures count after consumer effects complete");
        for (std::size_t i = 0; i < statuses.size(); ++i) {
            require(result.stages[i] &&
                        std::get<sash::ProcessExit>(result.stages[i]->outcome).status ==
                            statuses[i],
                    "retain every stage's actual exit");
        }
        bool checked = false;
        try {
            sash::check(result);
        } catch (const sash::CommandError &error) {
            checked = error.status() == first_failure;
        }
        require(checked, "checked pipeline must select the first failure in source order");
        require(sash::outcome_status(result) == first_failure,
                "nonchecking projection selects the same first failure, not the maximum");
        for (std::size_t i = 0; i < statuses.size(); ++i) {
            require(sash::outcome_status(*result.stages[i]) == statuses[i],
                    "nonchecking projection retains every full process outcome");
        }
    }
    const auto signaled = sash::try_read_pipeline({{helper, {"exit", "0"}},
                                                   {helper, {"signal", std::to_string(SIGTERM)}},
                                                   {helper, {"relay", "7"}}},
                                                  [](sash::LineReader &) {});
    require(signaled.stages[1] &&
                std::get<sash::ProcessSignal>(signaled.stages[1]->outcome).number == SIGTERM,
            "retain a pipeline stage's signal identity");
    bool checked = false;
    try {
        sash::check(signaled);
    } catch (const sash::CommandError &error) {
        checked = error.status() == 128 + SIGTERM;
    }
    require(checked, "the first failed stage's signal takes precedence over a later exit");
    require(sash::outcome_status(signaled) == 128 + SIGTERM &&
                sash::outcome_status(*signaled.stages[1]) == 128 + SIGTERM,
            "nonchecking projection uses the same signal encoding");
    const auto successful = sash::try_capture_pipeline({{helper, {"exit", "0"}}});
    require(sash::outcome_status(successful.pipeline) == 0,
            "successful capture has a zero projected status");
    const sash::SetupError wait_error(std::make_error_code(std::errc::io_error), "late wait");
    const sash::PipelineResult late_setup{{sash::ProcessResult{"first", sash::ProcessExit{7}},
                                           sash::ProcessResult{"second", wait_error}},
                                          {{1, wait_error}}};
    bool setup_checked = false;
    try {
        sash::check(late_setup);
    } catch (const sash::SetupError &error) {
        setup_checked = error.code() == std::errc::io_error;
    }
    require(setup_checked && sash::outcome_status(late_setup) == 2,
            "a later parent wait error takes precedence over the first failed exit");
    for (const sash::PipelineResult &malformed :
         {sash::PipelineResult{}, sash::PipelineResult{{std::nullopt}, {}},
          sash::PipelineResult{{sash::ProcessResult{"first", sash::ProcessExit{7}}, std::nullopt},
                               {}},
          sash::PipelineResult{{std::nullopt}, {}, {sash::StageMark::Discard}},
          sash::PipelineResult{{sash::ProcessResult{"first", sash::ProcessExit{0}}},
                               {},
                               {sash::StageMark::None, sash::StageMark::Discard}}}) {
        require(!malformed.success(), "malformed or unstarted pipelines cannot succeed");
        bool rejected = false;
        try {
            (void)sash::outcome_status(malformed);
        } catch (const sash::SetupError &) {
            rejected = true;
        }
        require(rejected, "projection must reject malformed outcomes and marks");
    }
    in_child([&] {
        require(std::signal(SIGCHLD, SIG_IGN) != SIG_ERR, "ignore pipeline child statuses");
        const auto result = sash::try_read_pipeline(
            {{helper, {"exit", "0"}}, {helper, {"relay"}}, {helper, {"relay"}}},
            [](sash::LineReader &input) {
                std::string line;
                require(!input.readline(line), "consume the empty pipeline before waiting");
            });
        require(result.setup_errors.size() == 3 && !result.success(),
                "retain each unavailable child status, not an invented success");
        for (const auto &stage : result.stages) {
            require(stage && std::get<sash::SetupError>(stage->outcome).code().value() == ECHILD,
                    "an unobservable started stage must retain its wait error");
        }
    });
}

void pipeline_construction(const std::string &helper) {
    bool called = false;
    bool empty = false;
    try {
        (void)sash::try_read_pipeline({}, [&](sash::LineReader &) { called = true; });
    } catch (const sash::SetupError &error) {
        empty = error.code() == std::errc::invalid_argument;
    }
    require(empty && !called, "an empty pipeline is invalid, not a successful empty stream");
    const auto nul = sash::try_read_pipeline(
        {{helper, {"records", "0"}}, {helper, {"args", std::string("bad\0arg", 7)}}},
        [&](sash::LineReader &) { called = true; });
    require(nul.setup_errors.size() == 1 && nul.setup_errors[0].stage == 1 && !nul.stages[0] &&
                !nul.stages[1] && !called &&
                nul.setup_errors[0].error.code() == std::errc::invalid_argument,
            "prepare every argv before launching any stage");
    in_child([&] {
        std::string target = "unchanged";
        const auto missing =
            sash::try_read_pipeline({{helper, {"exit", "7"}},
                                     {helper, {"exit", "0"}},
                                     {helper + ".missing", {}},
                                     {helper, {"relay"}}},
                                    [&](sash::LineReader &input) { (void)input.readline(target); });
        require(missing.setup_errors.size() == 1 && missing.setup_errors[0].stage == 2 &&
                    missing.setup_errors[0].origin == sash::PipelineErrorOrigin::Child &&
                    missing.stages[0] && missing.stages[1] && missing.stages[2] &&
                    missing.stages[3] && target.empty() &&
                    std::get<sash::SetupError>(missing.stages[2]->outcome).code().value() ==
                        ENOENT &&
                    sash::outcome_status(*missing.stages[2]) == 127,
                "child exec failure must retain errno without skipping later stages or consumer");
        bool checked = false;
        try {
            sash::check(missing);
        } catch (const sash::CommandError &error) {
            checked = error.status() == 7;
        }
        require(checked && sash::outcome_status(missing) == 7,
                "earlier effective stage failure precedes a later child exec failure");
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "partial pipeline construction must reap every started child");
    });
    in_child([&] {
        const int available = ::fcntl(2, F_DUPFD_CLOEXEC, 3);
        require(available >= 0 && ::close(available) == 0, "locate free pipeline descriptors");
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get pipeline fd limit");
        auto limited = original;
        limited.rlim_cur = static_cast<rlim_t>(available + 2);
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit pipeline pipe construction");
        const auto result = sash::try_read_pipeline(
            {{helper, {"exit", "0"}}, {helper, {"relay"}}, {helper, {"relay"}}},
            [&](sash::LineReader &) { called = true; });
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore pipeline fd limit");
        require(result.setup_errors.size() == 1 && result.setup_errors[0].stage == 1 &&
                    !result.stages[0] && !result.stages[1] && !called &&
                    result.setup_errors[0].error.code().value() == EMFILE,
                "second pipe allocation failure must not run a consumer or invent stage exits");
        require(::fcntl(available, F_GETFD) < 0 && errno == EBADF &&
                    ::fcntl(available + 1, F_GETFD) < 0 && errno == EBADF,
                "release the first pipe after partial allocation");
    });
}

void pipeline_scopes(const std::string &helper) {
    in_child([&] {
        install_stdin("program stdin");
        const auto probe = descriptor_probe_arguments();
        int count = 0;
        const auto output = sash::capture_stdout([&] {
            sash::read_pipeline(
                {{helper, {"records", "0"}}, {helper, {"relay"}}}, [&](sash::LineReader &outer) {
                    std::string line;
                    while (outer.readline(line)) {
                        ++count;
                        int nested = 0;
                        sash::read_pipeline({{helper, {"records", "0"}}, {helper, {"relay"}}},
                                            [&](sash::LineReader &inner) {
                                                sash::execute(helper, probe);
                                                std::string value;
                                                while (inner.readline(value)) {
                                                    ++nested;
                                                }
                                            });
                        require(nested == 4, "nested pipeline keeps its own reader");
                        if (count == 1) {
                            require(sash::capture_stdout([&] {
                                        sash::execute(helper, {"stdin"});
                                    }) == "program stdin",
                                    "pipeline body commands retain parent stdin");
                        }
                        sash::write("body\n");
                    }
                });
            sash::write("after\n");
        });
        require(count == 4 && output == "body\nbody\nbody\nbody\nafter\n",
                "nested pipelines and captures preserve outer stream and parent output");
        default_signal(SIGPIPE);
        bool preserved = false;
        try {
            (void)sash::try_read_pipeline(
                {{helper, {"flood"}}, {helper, {"relay"}}, {helper, {"relay"}}},
                [](sash::LineReader &) { throw sash::CommandError(23, "consumer marker"); });
        } catch (const sash::CommandError &error) {
            preserved = error.status() == 23;
        }
        require(preserved, "consumer exception survives close-before-wait of every stage");
        struct rlimit limit{};
        require(::getrlimit(RLIMIT_NOFILE, &limit) == 0, "get pipeline leak-check limit");
        limit.rlim_cur = std::min(limit.rlim_cur, rlim_t{32});
        require(::setrlimit(RLIMIT_NOFILE, &limit) == 0, "limit pipeline leak-check descriptors");
        for (int i = 0; i < 16; ++i) {
            sash::read_pipeline({{helper, {"exit", "0"}}, {helper, {"relay"}}},
                                [](sash::LineReader &) {});
        }
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "completed and unwound pipeline children must all be reaped");
    });
}

sash::Stage command_stage(std::string executable, std::vector<std::string> arguments,
                          sash::StageMark mark = sash::StageMark::None) {
    return {executable,
            [executable, arguments = std::move(arguments)](const sash::StageContext &stage)
                -> std::int64_t { stage.exec(executable, arguments); },
            mark};
}

void generated_stage_streaming(const std::string &helper) {
    in_child([&] {
        int control[2];
        require(::pipe(control) == 0, "create generated-stage handshake");
        bool parent_changed = false;
        const auto result = sash::try_read_stages(
            {{"generated",
              [&](const sash::StageContext &stage) -> std::int64_t {
                  parent_changed = true;
                  sash::write(std::to_string(::getpid()) + "\nready\n");
                  char reply = 0;
                  ssize_t count;
                  do {
                      count = ::read(control[0], &reply, 1);
                  } while (count < 0 && errno == EINTR);
                  if (count != 1 || reply != 'Y') {
                      return 29;
                  }
                  stage.exec(helper, {"pid-exit", "7"});
              }},
             command_stage(helper, {"relay"})},
            [&, reads = std::make_unique<int>(0)](sash::LineReader &input) {
                std::string pid, line;
                require(input.readline(pid) && input.readline(line) && line == "ready",
                        "stage evaluation must run concurrently with later stages and reader");
                ++*reads;
                sash::write("Y", control[1]);
                require(input.readline(line) && line == pid && std::stoll(pid) != ::getpid(),
                        "direct stage exec must preserve the generated child's pid");
                const auto waited = sash::wait_child(std::stoll(pid));
                require(waited.pid == std::stoll(pid) && sash::outcome_status(waited) == 7 &&
                            !input.readline(line) && *reads == 1,
                        "public wait must reap the direct exec child before private completion");
            });
        require(!parent_changed && result.setup_errors.empty() && result.stages.size() == 2 &&
                    result.stages[0] && result.stages[1] &&
                    sash::outcome_status(*result.stages[0]) == 7 && result.stages[1]->success() &&
                    sash::outcome_status(result) == 7,
                "retain reaped stage outcome without publishing child writes to parent");
        require(::close(control[0]) == 0 && ::close(control[1]) == 0,
                "close generated-stage handshake");
    });
}

void generated_stage_exec_failure(const std::string &helper) {
    for (const auto mark :
         {sash::StageMark::None, sash::StageMark::Discard, sash::StageMark::Negate}) {
        const auto result = sash::try_run_stages({command_stage(helper + ".missing", {}, mark)});
        require(result.setup_errors.size() == 1 && result.setup_errors[0].stage == 0 &&
                    result.setup_errors[0].origin == sash::PipelineErrorOrigin::Child &&
                    result.setup_errors[0].error.code() == std::errc::no_such_file_or_directory &&
                    result.stages[0] &&
                    std::holds_alternative<sash::SetupError>(result.stages[0]->outcome) &&
                    sash::outcome_status(*result.stages[0]) == 127,
                "marked exec failure retains typed errno and its raw status-127 projection");
        const bool handled = mark != sash::StageMark::None;
        require(result.success() == handled && sash::outcome_status(result) == (handled ? 0 : 127),
                "stage marks handle a recoverable child exec failure");
        bool typed = false;
        try {
            sash::check(result);
        } catch (const sash::SetupError &error) {
            typed = error.code() == std::errc::no_such_file_or_directory && error.status() == 127;
        }
        require(typed != handled, "checking agrees with marked selection and retains errno");
    }
}

void process_replacement_stage_failures(const std::string &helper) {
    for (const bool bad_argument : {false, true}) {
        for (const auto mark :
             {sash::StageMark::None, sash::StageMark::Discard, sash::StageMark::Negate}) {
            const auto result = sash::try_run_stages(
                {{"replace",
                  [&](const sash::StageContext &) -> std::int64_t {
                      sash::exec_program(bad_argument ? helper : helper + ".missing",
                                         {"args", std::string("one\0two", bad_argument ? 7 : 3)});
                  },
                  mark}});
            const auto status = bad_argument ? 1 : 127;
            const auto code =
                bad_argument ? std::errc::invalid_argument : std::errc::no_such_file_or_directory;
            require(result.setup_errors.size() == 1 && result.setup_errors[0].stage == 0 &&
                        result.setup_errors[0].origin == sash::PipelineErrorOrigin::Child &&
                        result.setup_errors[0].error.code() == code &&
                        result.setup_errors[0].error.status() == status && result.stages[0] &&
                        std::holds_alternative<sash::SetupError>(result.stages[0]->outcome) &&
                        sash::outcome_status(*result.stages[0]) == status,
                    "callee replacement preserves typed child failure and its actual status");
            const bool handled = mark != sash::StageMark::None;
            require(result.success() == handled &&
                        sash::outcome_status(result) == (handled ? 0 : status),
                    "stage marks affect replacement selection, not its raw failure");
            bool typed = false;
            try {
                sash::check(result);
            } catch (const sash::SetupError &error) {
                typed = error.code() == code && error.status() == status;
            }
            require(typed != handled, "checked replacement retains typed child provenance");
        }
    }
    const auto ordinary =
        sash::try_run_stages({command_stage(helper, {"args", std::string("one\0two", 7)})});
    require(ordinary.setup_errors.size() == 1 && ordinary.setup_errors[0].error.status() == 2,
            "StageContext retains its existing public argv setup status");
}

void generated_stage_redirects(const std::string &helper) {
    const auto failures = run_child([&] {
        for (const auto mark :
             {sash::StageMark::None, sash::StageMark::Discard, sash::StageMark::Negate}) {
            const auto captured = sash::try_capture_stages(
                {{"redirected",
                  [&](const sash::StageContext &stage) -> std::int64_t {
                      stage.redirect(sash::Redirect::read(helper + ".missing"));
                      sash::write("body ran");
                      return 0;
                  },
                  mark}});
            const auto &result = captured.pipeline;
            require(captured.output.empty() && result.setup_errors.size() == 1 &&
                        result.setup_errors[0].stage == 0 &&
                        result.setup_errors[0].origin == sash::PipelineErrorOrigin::Child &&
                        result.setup_errors[0].error.code() ==
                            std::errc::no_such_file_or_directory &&
                        result.stages[0] &&
                        std::holds_alternative<sash::SetupError>(result.stages[0]->outcome) &&
                        sash::outcome_status(*result.stages[0]) == 2,
                    "failed stage redirect retains typed child errno and never runs the body");
            const bool handled = mark != sash::StageMark::None;
            require(result.success() == handled &&
                        sash::outcome_status(result) == (handled ? 0 : 2),
                    "redirect marks change only the failure's contribution");
            bool typed = false;
            try {
                sash::check(result);
            } catch (const sash::SetupError &error) {
                typed = error.code() == std::errc::no_such_file_or_directory && error.status() == 2;
            }
            require(typed != handled, "checking a redirect retains its typed error unless handled");
        }
        return 0;
    });
    require(failures.status == 0 && failures.diagnostic.empty(),
            "handled stage redirects do not report an uncaught diagnostic");

    for (const bool body_error : {false, true}) {
        const auto failure = run_child([&] {
            const auto result = sash::try_run_stages(
                {{"operand-or-body",
                  [&](const sash::StageContext &stage) -> std::int64_t {
                      const auto target = [&] {
                          if (!body_error) {
                              throw sash::SetupError(
                                  std::make_error_code(std::errc::invalid_argument),
                                  "target expression");
                          }
                          return sash::Redirect::read("/dev/null");
                      };
                      stage.redirect(target());
                      throw sash::SetupError(std::make_error_code(std::errc::invalid_argument),
                                             "ordinary body");
                  },
                  sash::StageMark::Discard}});
            require(result.success() && result.setup_errors.empty() && result.stages[0] &&
                        std::holds_alternative<sash::ProcessExit>(result.stages[0]->outcome) &&
                        sash::outcome_status(*result.stages[0]) == 2,
                    "target and body exceptions are not transported as redirect setup errors");
            return 0;
        });
        require(failure.status == 0 &&
                    failure.diagnostic.find(body_error ? "ordinary body" : "target expression") !=
                        std::string::npos &&
                    std::count(failure.diagnostic.begin(), failure.diagnostic.end(), '\n') == 1,
                "operand and body checks still run inside a marked stage");
    }
}

void generated_stage_outcomes(const std::string &helper) {
    const auto first = sash::try_run_stages(
        {{"first", [](const sash::StageContext &) -> std::int64_t { return 3; }},
         {"last", [](const sash::StageContext &) -> std::int64_t { return 7; }}});
    require(sash::outcome_status(first) == 3 && first.stages[1] &&
                sash::outcome_status(*first.stages[1]) == 7,
            "generated pipeline selects the first failure without losing later outcomes");
    generated_stage_exec_failure(helper);
    in_child([&] {
        int control[2];
        require(::pipe(control) == 0, "create late-exec handshake");
        const auto result = sash::try_run_stages(
            {{"first", [](const sash::StageContext &) -> std::int64_t { return 3; }},
             {"late-exec",
              [&](const sash::StageContext &stage) -> std::int64_t {
                  char reply;
                  if (::read(control[0], &reply, 1) != 1 || reply != 'Y') {
                      return 29;
                  }
                  stage.exec(helper + ".missing");
              }},
             {"last", [&](const sash::StageContext &) -> std::int64_t {
                  sash::write("Y", control[1]);
                  return 9;
              }}});
        require(result.setup_errors.size() == 1 && result.setup_errors[0].stage == 1 &&
                    result.setup_errors[0].error.code() == std::errc::no_such_file_or_directory &&
                    sash::outcome_status(*result.stages[0]) == 3 &&
                    sash::outcome_status(*result.stages[1]) == 127 &&
                    sash::outcome_status(*result.stages[2]) == 9 &&
                    sash::outcome_status(result) == 3,
                "late typed exec failure cannot override an earlier effective stage failure");
        bool checked = false;
        try {
            sash::check(result);
        } catch (const sash::CommandError &error) {
            checked = error.status() == 3;
        }
        require(checked && ::close(control[0]) == 0 && ::close(control[1]) == 0,
                "checking uses the same source-order selection after concurrent completion");
    });
    const auto invalid =
        sash::try_capture_stages({command_stage(helper, {"args", std::string("bad\0word", 8)})});
    require(invalid.output.empty() && invalid.pipeline.setup_errors.size() == 1 &&
                invalid.pipeline.setup_errors[0].error.code() == std::errc::invalid_argument,
            "generated exec must refuse NUL arguments rather than run truncated words");
    for (const auto mark :
         {sash::StageMark::None, sash::StageMark::Discard, sash::StageMark::Negate}) {
        for (const int status : {0, 7}) {
            const auto captured =
                sash::try_capture_stages({{"marked",
                                           [status](const sash::StageContext &) -> std::int64_t {
                                               sash::write("executed\n");
                                               return status;
                                           },
                                           mark},
                                          command_stage(helper, {"relay"})});
            const int effective = mark == sash::StageMark::Discard  ? 0
                                  : mark == sash::StageMark::Negate ? (status == 0 ? 1 : 0)
                                                                    : status;
            require(captured.output == "executed\n" &&
                        sash::outcome_status(*captured.pipeline.stages[0]) == status &&
                        sash::outcome_status(captured.pipeline) == effective &&
                        captured.pipeline.success() == (effective == 0),
                    "marks change only the contribution, never execution, bytes or raw exit");
            int checked_status = 0;
            try {
                sash::check(captured.pipeline);
            } catch (const sash::CommandError &error) {
                checked_status = error.status();
            }
            require(checked_status == effective, "checking and marked projection agree");
        }
        const auto signaled =
            sash::try_run_stages({command_stage(helper, {"signal", std::to_string(SIGTERM)}, mark),
                                  command_stage(helper, {"exit", "0"})});
        require(std::get<sash::ProcessSignal>(signaled.stages[0]->outcome).number == SIGTERM &&
                    sash::outcome_status(signaled) ==
                        (mark == sash::StageMark::None ? 128 + SIGTERM : 0),
                "discard and negation handle a signal without erasing its identity");
    }
    const auto ordered = sash::try_run_stages(
        {{"first", [](const sash::StageContext &) -> std::int64_t { return 3; }},
         {"last", [](const sash::StageContext &) -> std::int64_t { return 0; },
          sash::StageMark::Negate}});
    require(sash::outcome_status(ordered) == 3 && sash::outcome_status(*ordered.stages[1]) == 0,
            "an earlier failure precedes a later negated success");
    in_child([&] {
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get stage fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust stage descriptors");
        const auto result =
            sash::try_run_stages({command_stage(helper, {"exit", "0"}, sash::StageMark::Discard),
                                  command_stage(helper, {"exit", "0"}, sash::StageMark::Negate)});
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore stage fd limit");
        require(!result.success() && sash::outcome_status(result) == 2 && !result.stages[0] &&
                    !result.stages[1] && result.setup_errors.size() == 1 &&
                    result.setup_errors[0].origin == sash::PipelineErrorOrigin::Parent &&
                    result.setup_errors[0].error.code().value() == EMFILE,
                "stage marks cannot hide parent construction failure or invent child outcomes");
        bool checked = false;
        try {
            sash::check(result);
        } catch (const sash::SetupError &error) {
            checked = error.code().value() == EMFILE;
        }
        require(checked, "parent construction failure remains checked outside marks");
    });
}

void generated_stage_scopes(const std::string &helper) {
    in_child([&] {
        const auto output = sash::try_capture_stages(
            {{"nested",
              [&](const sash::StageContext &) -> std::int64_t {
                  const auto inner = sash::try_capture_stages(
                      {command_stage(helper, {"binary"}), command_stage(helper, {"relay"})});
                  sash::check(inner.pipeline);
                  sash::write(inner.output);
                  return 0;
              }},
             command_stage(helper, {"relay"})});
        sash::check(output.pipeline);
        require(output.output == std::string(256 * 1024, 'x') + std::string("\0end\n\n", 6),
                "nested generated captures retain large counted output and raw trailing newlines");
        default_signal(SIGPIPE);
        const std::vector<sash::Stage> flood{{"generated-flood",
                                              [](const sash::StageContext &) -> std::int64_t {
                                                  const std::string block(8192, 'x');
                                                  for (;;) {
                                                      sash::write(block);
                                                  }
                                              }},
                                             command_stage(helper, {"relay"}),
                                             command_stage(helper, {"relay"})};
        const auto closed = sash::try_read_stages(flood, [](sash::LineReader &) {});
        require(closed.setup_errors.empty() && sash::outcome_status(closed) == 128 + SIGPIPE,
                "generated children cannot retain a reader that prevents early-close SIGPIPE");
        bool preserved = false;
        try {
            (void)sash::try_read_stages(flood, [](sash::LineReader &) {
                throw sash::CommandError(23, "generated reader marker");
            });
        } catch (const sash::CommandError &error) {
            preserved = error.status() == 23;
        }
        int status;
        require(preserved && ::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "consumer unwind closes every endpoint before accounting for generated children");
    });
}

void generated_stage_isolation(const std::string &helper) {
    in_child([&] {
        sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &outer) {
            std::string line;
            require(outer.readline(line) && line == "alpha", "prime parent reader buffer");
            const auto result = sash::try_run_stages(
                {{"borrowed-reader", [&](const sash::StageContext &) -> std::int64_t {
                      int refused = 0;
                      try {
                          std::string value;
                          (void)outer.readline(value);
                      } catch (const sash::SetupError &error) {
                          refused += error.code() == std::errc::operation_not_permitted;
                      }
                      try {
                          (void)outer.read();
                      } catch (const sash::SetupError &error) {
                          refused += error.code() == std::errc::operation_not_permitted;
                      }
                      return refused == 2 ? 0 : 19;
                  }}});
            sash::check(result);
            require(outer.readline(line) && line.empty() && outer.readline(line) &&
                        line == std::string("nul\0inside\r", 11) && outer.readline(line) &&
                        line == "last" && !outer.readline(line),
                    "child reader refusal must not consume the parent's buffered input");
        });
    });
    const auto terminal = run_child([&] {
        int exits = 0, errors = 0, child_writes = 0;
        const int status = sash::run(
            "stage-parent",
            [&] {
                const auto result = sash::try_run_stages(
                    {{"child-exit",
                      [&](const sash::StageContext &) -> std::int64_t {
                          ++child_writes;
                          sash::exit_program(7);
                      }},
                     {"child-fail",
                      [](const sash::StageContext &) -> std::int64_t { sash::fail_program(0); }},
                     {"child-error", [](const sash::StageContext &) -> std::int64_t {
                          throw sash::CommandError(13, "child marker");
                      }}});
                require(child_writes == 0 && exits == 0 && errors == 0 &&
                            sash::outcome_status(*result.stages[0]) == 7 &&
                            sash::outcome_status(*result.stages[1]) == 0 &&
                            sash::outcome_status(*result.stages[2]) == 13,
                        "stage exits and failures must neither unwind nor invoke parent handlers");
            },
            [&](const sash::Shutdown &) { ++exits; }, [&](const sash::Shutdown &) { ++errors; });
        require(status == 0 && exits == 1 && errors == 0, "only the parent dispatches its EXIT");
        return 0;
    });
    require(terminal.status == 0 && terminal.diagnostic == "child-error: child marker\n",
            "generated child diagnostics use the inherited invoker channel");
}

void pipeline_fork_failure(const std::string &helper, bool generated = false) {
    require(
        sash::run(
            "pipeline-fork-fixture",
            [&] {
                default_signal(SIGPIPE);
                bool called = false;
                bool continued = false;
                int errors = 0;
                int status = 0;
                const auto descriptors = descriptor_probe_arguments();
                const auto diagnostic = sash::capture_stdout([&] {
                    sash::redirected({sash::Redirect::duplicate(2, 1)}, [&] {
                        status = sash::run(
                            "pipeline-fork",
                            [&] {
                                const auto body = [&](sash::LineReader &) { called = true; };
                                if (generated) {
                                    (void)sash::try_read_stages(
                                        {command_stage(helper, {"flood"}, sash::StageMark::Discard),
                                         command_stage(helper, {"relay"}, sash::StageMark::Negate),
                                         command_stage(helper, {"relay"},
                                                       sash::StageMark::Discard)},
                                        body);
                                } else {
                                    (void)sash::try_read_pipeline({{helper, {"flood"}},
                                                                   {helper, {"relay"}},
                                                                   {helper, {"relay"}}},
                                                                  body);
                                }
                                continued = true;
                            },
                            [](const sash::Shutdown &) {
                                require(false, "fatal pipeline fork selected EXIT");
                            },
                            [&](const sash::Shutdown &shutdown) {
                                ++errors;
                                int child_status;
                                require(shutdown.reason == sash::ShutdownReason::Failure &&
                                            shutdown.status == 1 && !called && !continued &&
                                            ::waitpid(-1, &child_status, WNOHANG) < 0 &&
                                            errno == ECHILD,
                                        "failed later fork must close pipes and reap before ERR");
                            });
                    });
                });
                require(status == 1 && errors == 1 && !called && !continued &&
                            diagnostic ==
                                "pipeline-fork: fork " + helper + ": " +
                                    std::error_code(EAGAIN, std::generic_category()).message() +
                                    "\n" &&
                            descriptor_probe_arguments() == descriptors,
                        "partial pipeline fork failure cannot become a handled result or leak "
                        "descriptors");
            }) == 0,
        "pipeline fork fixture completes");
}

void pipeline_wait_failure(const std::string &helper, bool generated = false) {
    const auto body = [](sash::LineReader &input) {
        std::string line;
        require(!input.readline(line), "consume the empty pipeline before the wait fault");
    };
    const auto result =
        generated
            ? sash::try_read_stages({command_stage(helper, {"exit", "0"}, sash::StageMark::Discard),
                                     command_stage(helper, {"relay"}, sash::StageMark::Discard),
                                     command_stage(helper, {"relay"}, sash::StageMark::Discard)},
                                    body)
            : sash::try_read_pipeline(
                  {{helper, {"exit", "0"}}, {helper, {"relay"}}, {helper, {"relay"}}}, body);
    require(result.setup_errors.size() == 1 && result.setup_errors[0].stage == 0 &&
                result.setup_errors[0].origin == sash::PipelineErrorOrigin::Parent &&
                result.setup_errors[0].error.code().value() == EIO && !result.success(),
            "retain the first wait error separately from recovered stage outcomes");
    for (const auto &stage : result.stages) {
        require(stage && std::holds_alternative<sash::ProcessExit>(stage->outcome) &&
                    std::get<sash::ProcessExit>(stage->outcome).status == 0,
                "cleanup reaping must preserve every actual child exit");
    }
    bool checked = false;
    try {
        sash::check(result);
    } catch (const sash::SetupError &error) {
        checked = error.code().value() == EIO;
    }
    int status;
    require(checked && ::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
            "the original wait failure remains checked after all children are accounted for");
}

void pipeline_capture_bytes(const std::string &helper) {
    const char records[] = "alpha\n\nnul\0inside\r\nlast";
    const auto captured = sash::try_capture_pipeline({{helper, {"records", "0"}}});
    require(captured.pipeline.success() &&
                captured.output == std::string(records, sizeof(records) - 1),
            "pipeline capture must retain separators, NUL, CR, and an unterminated tail");
    require(sash::capture_pipeline({{helper, {"exit", "0"}}}).empty(),
            "a successful empty producer yields an empty capture");
    require(sash::capture_pipeline({{helper, {"stdout-pipe"}}}) == "pipe",
            "external-only capture must give its terminal command a pipe, not a capture file");

    std::string expected(256 * 1024, 'x');
    expected.append("\0end\n\n", 6);
    for (const int count : {1, 3}) {
        std::vector<sash::Command> commands{{helper, {"binary"}}};
        for (int i = 1; i < count; ++i) {
            commands.push_back({helper, {"relay"}});
        }
        require(sash::capture_pipeline(commands) == expected,
                "drain large binary captures before waiting, without trimming final newlines");
    }
}

void pipeline_capture_outcomes(const std::string &helper) {
    const char records[] = "alpha\n\nnul\0inside\r\nlast";
    const auto failed =
        sash::try_capture_pipeline({{helper, {"records", "7"}}, {helper, {"relay", "3"}}});
    require(failed.output == std::string(records, sizeof(records) - 1) &&
                !failed.pipeline.success() && failed.pipeline.setup_errors.empty() &&
                failed.pipeline.stages.size() == 2 && failed.pipeline.stages[0] &&
                failed.pipeline.stages[1] &&
                std::get<sash::ProcessExit>(failed.pipeline.stages[0]->outcome).status == 7 &&
                std::get<sash::ProcessExit>(failed.pipeline.stages[1]->outcome).status == 3,
            "capture bytes and every failed producer outcome must survive together");
    std::string target = "unchanged";
    bool checked = false;
    try {
        target = sash::capture_pipeline({{helper, {"records", "7"}}, {helper, {"relay", "3"}}});
    } catch (const sash::CommandError &error) {
        checked = error.status() == 7;
    }
    require(checked && target == "unchanged",
            "checking the first failure must precede capture assignment");

    bool empty = false;
    try {
        (void)sash::try_capture_pipeline({});
    } catch (const sash::SetupError &error) {
        empty = error.code() == std::errc::invalid_argument;
    }
    require(empty, "an empty command list is invalid, not a successful empty capture");
    const auto nul = sash::try_capture_pipeline(
        {{helper, {"records", "0"}}, {helper, {"args", std::string("bad\0arg", 7)}}});
    require(nul.output.empty() && nul.pipeline.setup_errors.size() == 1 &&
                nul.pipeline.setup_errors[0].stage == 1 &&
                nul.pipeline.setup_errors[0].error.code() == std::errc::invalid_argument &&
                !nul.pipeline.stages[0] && !nul.pipeline.stages[1],
            "invalid capture argv must leave all stages unstarted and output empty");
    require(sash::outcome_status(nul.pipeline) == 2,
            "setup errors retain the driver's existing setup status");
    in_child([&] {
        default_signal(SIGPIPE);
        const auto missing = sash::try_capture_pipeline(
            {{helper, {"flood"}}, {helper + ".missing", {}}, {helper, {"relay"}}});
        require(
            missing.output.empty() && missing.pipeline.setup_errors.size() == 1 &&
                missing.pipeline.setup_errors[0].stage == 1 && missing.pipeline.stages[0] &&
                missing.pipeline.setup_errors[0].origin == sash::PipelineErrorOrigin::Child &&
                missing.pipeline.stages[1] && missing.pipeline.stages[2] &&
                std::get<sash::ProcessSignal>(missing.pipeline.stages[0]->outcome).number ==
                    SIGPIPE &&
                std::get<sash::SetupError>(missing.pipeline.stages[1]->outcome).code().value() ==
                    ENOENT,
            "child capture setup failure must close pipes and retain every stage");
        require(sash::outcome_status(missing.pipeline) == 128 + SIGPIPE &&
                    sash::outcome_status(*missing.pipeline.stages[1]) == 127,
                "an earlier signaled producer precedes a later child exec failure");
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "failed capture execution must reap every started child");
    });
    in_child([&] {
        require(std::signal(SIGCHLD, SIG_IGN) != SIG_ERR, "ignore captured child status");
        const auto unobserved = sash::try_capture_pipeline({{helper, {"records", "0"}}});
        require(unobserved.output == std::string(records, sizeof(records) - 1) &&
                    unobserved.pipeline.setup_errors.size() == 1 &&
                    unobserved.pipeline.setup_errors[0].error.code().value() == ECHILD &&
                    !unobserved.pipeline.success(),
                "an unavailable child status must not erase already captured bytes");
    });
}

void pipeline_capture_scopes(const std::string &helper) {
    in_child([&] {
        install_stdin("program stdin");
        const auto probe = descriptor_probe_arguments();
        struct stat stdin_before{};
        require(::fstat(0, &stdin_before) == 0, "inspect original capture stdin");
        int count = 0;
        const auto output = sash::capture_stdout([&] {
            sash::write("before\n");
            sash::read_pipeline(
                {{helper, {"records", "0"}}, {helper, {"relay"}}}, [&](sash::LineReader &outer) {
                    std::string line;
                    while (outer.readline(line)) {
                        ++count;
                        require(
                            sash::capture_pipeline({{helper, probe}, {helper, {"relay"}}}).empty(),
                            "nested capture-private fds must not survive exec");
                        const auto label = "nested " + std::to_string(count);
                        require(sash::capture_pipeline({{helper, {"args", label}},
                                                        {helper, {"relay"}}}) == label + '\0',
                                "nested raw capture must not steal outer records");
                        if (count == 1) {
                            require(sash::capture_pipeline(
                                        {{helper, {"stdin"}}, {helper, {"relay"}}}) ==
                                        "program stdin",
                                    "captured commands inherit program stdin, not the reader");
                        }
                        sash::write("body\n");
                    }
                });
            std::string target = "unchanged";
            try {
                target = sash::capture_pipeline({{helper, {"records", "7"}}, {helper, {"relay"}}});
            } catch (const sash::CommandError &error) {
                require(error.status() == 7, "retain nested capture failure");
                sash::write("caught\n");
            }
            require(target == "unchanged", "failed pipe capture leaves its assignment untouched");
            sash::write("after\n");
        });
        require(count == 4 && output == "before\nbody\nbody\nbody\nbody\ncaught\nafter\n",
                "raw capture must leave the enclosing capture destination and reader intact");
        struct stat stdin_after{};
        require(::fstat(0, &stdin_after) == 0 && stdin_before.st_dev == stdin_after.st_dev &&
                    stdin_before.st_ino == stdin_after.st_ino,
                "raw capture must not rebind parent stdin");
    });
}

void pipeline_capture_resources(const std::string &helper) {
    in_child([&] {
        for (int fd = 0; fd < 3; ++fd) {
            if (::close(fd) < 0) {
                require(errno == EBADF, "close standard descriptor for raw capture");
            }
        }
        require(sash::capture_pipeline({{helper, {"args", "closed"}}, {helper, {"relay"}}}) ==
                    std::string("closed\0", 7),
                "raw capture must work with every parent standard descriptor closed");
        for (int fd = 0; fd < 3; ++fd) {
            require(::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                    "raw capture plumbing must preserve closed parent descriptors");
        }
    });
    in_child([&] {
        default_signal(SIGPIPE);
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get raw capture fd limit");
        auto none = original;
        none.rlim_cur = 0;
        require(::setrlimit(RLIMIT_NOFILE, &none) == 0, "exhaust raw capture descriptors");
        const auto failed = sash::try_capture_pipeline({{helper, {"records", "0"}}});
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore raw capture fd limit");
        require(failed.output.empty() && failed.pipeline.setup_errors.size() == 1 &&
                    failed.pipeline.setup_errors[0].error.code().value() == EMFILE &&
                    !failed.pipeline.stages[0],
                "pipe allocation failure returns setup failure, not empty successful output");

        std::array<int, 128> descriptors{};
        for (int fd = 0; fd < static_cast<int>(descriptors.size()); ++fd) {
            descriptors[fd] = ::fcntl(fd, F_GETFD);
            require(descriptors[fd] >= 0 || errno == EBADF, "snapshot raw capture descriptors");
        }
        auto limited = original;
        limited.rlim_cur = std::min(limited.rlim_cur, rlim_t{32});
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit raw capture leak-check fds");
        for (int i = 0; i < 16; ++i) {
            const auto captured =
                sash::try_capture_pipeline({{helper, {"args", "bytes"}}, {helper, {"relay", "7"}}});
            require(captured.output == std::string("bytes\0", 6) && !captured.pipeline.success(),
                    "failed producer captures must not leak descriptors or bytes");
        }
        std::string target = "unchanged";
        bool allocation_failed = false;
        {
            const AllocationFailure fault(64 * 1024);
            try {
                target = sash::capture_pipeline({{helper, {"binary"}}, {helper, {"relay"}}});
            } catch (const std::bad_alloc &) {
                allocation_failed = true;
            }
        }
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore raw capture leak-check limit");
        require(allocation_failed && target == "unchanged",
                "collector allocation failure must propagate before assignment");
        for (int fd = 0; fd < static_cast<int>(descriptors.size()); ++fd) {
            require(::fcntl(fd, F_GETFD) == descriptors[fd],
                    "completed and unwound captures must release every private descriptor");
        }
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "allocation failure and ordinary capture completion must reap every child");
    });
}

void pipeline_capture_read_failure(const std::string &helper) {
    default_signal(SIGPIPE);
    std::string target = "unchanged";
    bool failed = false;
    try {
        target = sash::capture_pipeline({{helper, {"binary"}}});
    } catch (const sash::SetupError &error) {
        failed = error.code().value() == EIO &&
                 std::string(error.what()).find("read command output") != std::string::npos;
    }
    int status;
    require(failed && target == "unchanged" && ::waitpid(-1, &status, WNOHANG) < 0 &&
                errno == ECHILD,
            "a consumer read error must throw, preserve the target, and close before reaping");
}

void pipeline_capture_read_interrupted(const std::string &helper) {
    std::string expected(256 * 1024, 'x');
    expected.append("\0end\n\n", 6);
    require(sash::capture_pipeline({{helper, {"binary"}}}) == expected,
            "retry interrupted capture reads without losing or duplicating bytes");
}

void pipeline_capture_wait_failure(const std::string &helper) {
    std::string expected(256 * 1024, 'x');
    expected.append("\0end\n\n", 6);
    const auto captured = sash::try_capture_pipeline({{helper, {"binary"}}});
    require(captured.output == expected && captured.pipeline.setup_errors.size() == 1 &&
                captured.pipeline.setup_errors[0].error.code().value() == EIO &&
                captured.pipeline.stages[0] &&
                std::get<sash::ProcessExit>(captured.pipeline.stages[0]->outcome).status == 0,
            "a recovered wait error retains captured bytes and the actual child exit");
    bool checked = false;
    try {
        sash::check(captured.pipeline);
    } catch (const sash::SetupError &error) {
        checked = error.code().value() == EIO;
    }
    int status;
    require(checked && ::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
            "capture completion must account for the child without hiding the first wait error");
}

void fork_failure(const std::string &helper) {
    require(
        sash::run(
            "fork-fixture",
            [&] {
                enum class Phase { Main, Exit, Error };
                enum class Form { Command, Reader, Capture, Job };
                for (const auto phase : {Phase::Main, Phase::Exit, Phase::Error}) {
                    for (const auto form :
                         {Form::Command, Form::Reader, Form::Capture, Form::Job}) {
                        bool continued = false;
                        bool consumed = false;
                        bool escaped = false;
                        std::string target = "unchanged";
                        int exits = 0;
                        int errors = 0;
                        int status = 0;
                        const auto descriptors = descriptor_probe_arguments();
                        const auto launch = [&] {
                            switch (form) {
                            case Form::Command:
                                (void)sash::try_execute(helper, {"args", "must not run"}).success();
                                break;
                            case Form::Reader:
                                (void)sash::try_read_from(
                                    helper, {"args", "must not run"},
                                    [&](sash::LineReader &) { consumed = true; });
                                break;
                            case Form::Capture:
                                target =
                                    sash::try_capture_pipeline({{helper, {"args", "must not run"}}})
                                        .output;
                                break;
                            case Form::Job:
                                (void)sash::spawn(
                                    {helper, [&](const sash::StageContext &) -> std::int64_t {
                                         consumed = true;
                                         return 0;
                                     }});
                                break;
                            }
                            continued = true;
                        };
                        const auto diagnostic = sash::capture_stdout([&] {
                            sash::redirected({sash::Redirect::duplicate(2, 1)}, [&] {
                                try {
                                    status = sash::run(
                                        "fork",
                                        [&] {
                                            if (phase == Phase::Main) {
                                                launch();
                                            } else if (phase == Phase::Error) {
                                                sash::fail_program(7);
                                            }
                                        },
                                        [&](const sash::Shutdown &) {
                                            ++exits;
                                            if (phase == Phase::Exit) {
                                                launch();
                                            }
                                        },
                                        [&](const sash::Shutdown &shutdown) {
                                            ++errors;
                                            require(shutdown.reason ==
                                                            sash::ShutdownReason::Failure &&
                                                        shutdown.status ==
                                                            (phase == Phase::Error ? 7 : 1),
                                                    "ERR must receive the fatal fork or explicit "
                                                    "incoming cause");
                                            if (phase == Phase::Error) {
                                                launch();
                                            }
                                        });
                                } catch (const std::system_error &) {
                                    escaped = true;
                                }
                            });
                        });
                        int child_status;
                        require(!escaped && status == 1 && errors == 1 &&
                                    exits == (phase == Phase::Exit ? 1 : 0) && !continued &&
                                    !consumed && target == "unchanged",
                                "fork failure must bypass handled results and terminate ERR "
                                "without re-entry");
                        require(diagnostic ==
                                    "fork: fork " + helper + ": " +
                                        std::error_code(EAGAIN, std::generic_category()).message() +
                                        "\n",
                                "each failed fork reports its actual cause once and never executes "
                                "the command");
                        require(descriptor_probe_arguments() == descriptors &&
                                    ::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                                "fatal fork unwinding must release private descriptors without "
                                "inventing children");
                    }
                }
            }) == 0,
        "fork failure fixture completes");
}

void interrupted_wait(const std::string &helper) {
    const auto result = sash::try_execute(helper, {"exit", "7"});
    const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
    require(exit != nullptr && exit->status == 7, "retry interrupted wait and retain child status");
}

void lifecycle_completion() {
    int ends = 0;
    bool unwound = false;
    struct BodyLifetime {
        bool &finished;
        ~BodyLifetime() { finished = true; }
    };
    require(sash::run(
                "complete", [&] { BodyLifetime lifetime{unwound}; },
                [&](const sash::Shutdown &shutdown) {
                    ++ends;
                    require(unwound && shutdown.reason == sash::ShutdownReason::Completed &&
                                shutdown.status == 0 && shutdown.signal == 0,
                            "normal EXIT must follow body unwinding");
                }) == 0 &&
                ends == 1,
            "normal completion runs EXIT once");
    ends = 0;
    unwound = false;
    require(sash::run(
                "exit",
                [&] {
                    BodyLifetime lifetime{unwound};
                    sash::exit_program(7);
                },
                [&](const sash::Shutdown &shutdown) {
                    ++ends;
                    require(unwound && shutdown.reason == sash::ShutdownReason::ExplicitExit &&
                                shutdown.status == 7 && shutdown.signal == 0,
                            "explicit exit must remain distinct from command failure");
                }) == 7 &&
                ends == 1,
            "EXIT must preserve the requested status");
    ends = 0;
    require(sash::run(
                "override", [] { sash::fail_program(7); }, nullptr,
                [&](const sash::Shutdown &shutdown) {
                    ++ends;
                    require(shutdown.status == 7, "ERR receives the original status");
                    sash::exit_program(9);
                }) == 9 &&
                ends == 1,
            "exit in ERR overrides without re-entering it");
    require(sash::run("without-handlers", [] { sash::exit_program(6); }) == 6,
            "the entry form must support explicit exit without handlers");
}

void lifecycle_failures() {
    const auto failed = run_child([] {
        int ends = 0;
        const int status = sash::run(
            "failed", [] { sash::check(sash::CommandResult{7, "body failed"}); }, nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 7 &&
                            shutdown.signal == 0,
                        "ERR receives the uncaught body failure");
                bool caught = false;
                try {
                    sash::write("not written", -1);
                } catch (const sash::CommandError &error) {
                    caught = error.status() == 2;
                }
                require(caught, "ERR handles its own checked failure explicitly");
                (void)sash::try_write("discarded", -1);
            });
        require(ends == 1, "body failure must run ERR once");
        return status;
    });
    require(failed.status == 7 && failed.diagnostic == "failed: body failed\n",
            "explicit ERR handling must neither replace nor rediagnose incoming failure");

    const auto allocated = run_child([] {
        int ends = 0;
        const int status = sash::run(
            "allocation",
            [] {
                AllocationFailure fault(1);
                sash::signal(SIGUSR1, sash::SignalDisposition::Flag);
            },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 2,
                        "signal snapshot allocation uses the ordinary body boundary");
            });
        require(ends == 1, "allocation failure must still run ERR");
        return status;
    });
    require(allocated.status == 2 && allocated.diagnostic == "allocation: out of memory\n",
            "the final allocation diagnostic must not allocate");

    bool escaped = false;
    bool later = false;
    try {
        (void)sash::run(
            "invalid-host-ERR", [] { sash::fail_program(1); }, nullptr,
            [&](const sash::Shutdown &) {
                sash::write("unhandled", -1);
                later = true;
            });
    } catch (const sash::CommandError &error) {
        escaped = error.status() == 2;
    }
    require(escaped && !later,
            "invalid unhandled host ERR must escape rather than receive implicit checking");

    const auto exit_call = run_child([] {
        return sash::run(
            "EXIT-function", [] {},
            [](const sash::Shutdown &) {
                const auto f = []() -> int {
                    sash::check(sash::CommandResult{4, "function body failed"});
                    return 7;
                };
                (void)f();
            },
            [](const sash::Shutdown &shutdown) {
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 4,
                        "discarding an EXIT helper result must not discard its body failure");
            });
    });
    require(exit_call.status == 4 &&
                exit_call.diagnostic == "EXIT-function: function body failed\n",
            "EXIT helpers retain their ordinary internal checks");

    const auto body_call = run_child([] {
        return sash::run(
            "outside-function",
            [] {
                const auto f = []() -> int {
                    sash::check(sash::CommandResult{4, "function body failed"});
                    return 7;
                };
                (void)f();
            },
            nullptr,
            [](const sash::Shutdown &shutdown) {
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 4,
                        "discarding a function result must not discard its body failure");
            });
    });
    require(body_call.status == 4 &&
                body_call.diagnostic == "outside-function: function body failed\n",
            "ordinary function checks remain independent of result discard");
}

void lifecycle_scopes(const std::string &helper) {
    in_child([&] {
        default_signal(SIGPIPE);
        const auto probe = descriptor_probe_arguments();
        struct stat before{};
        require(::fstat(1, &before) == 0, "inspect program stdout before shutdown");
        std::string target = "unchanged";
        int ends = 0;
        const auto output = sash::capture_stdout([&] {
            const int status = sash::run(
                "unwind",
                [&] {
                    target = sash::capture_stdout([&] {
                        sash::write("private\n");
                        sash::read_pipeline(
                            {{helper, {"flood-records"}}, {helper, {"relay"}}},
                            [&](sash::LineReader &input) {
                                std::string line;
                                require(input.readline(line) && line.size() == 8191,
                                        "the producers must be active before program exit");
                                sash::exit_program(5);
                            });
                    });
                },
                [&](const sash::Shutdown &shutdown) {
                    ++ends;
                    require(shutdown.reason == sash::ShutdownReason::ExplicitExit &&
                                shutdown.status == 5 && target == "unchanged",
                            "exit unwinds capture without assigning partial output");
                    int child_status;
                    require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                            "EXIT must see every foreground producer already reaped");
                    require(sash::try_execute(helper, probe).success(),
                            "capture and pipeline-private fds must close before EXIT");
                    sash::write("EXIT\n");
                });
            require(status == 5 && ends == 1, "resource exit must preserve its status once");
            sash::write("caller\n");
        });
        require(output == "EXIT\ncaller\n", "EXIT must write to the restored program channel");
        struct stat after{};
        require(::fstat(1, &after) == 0 && before.st_dev == after.st_dev &&
                    before.st_ino == after.st_ino,
                "shutdown must restore the enclosing program stdout");
    });
}

void lifecycle_signals() {
    in_child([] {
        default_signal(SIGUSR1);
        default_signal(SIGUSR2);
        require(sash::run(
                    "FLAG",
                    [] {
                        sash::signal(SIGUSR1, sash::SignalDisposition::Flag);
                        sash::signal(SIGUSR2, sash::SignalDisposition::Exit);
                        require(std::raise(SIGUSR1) == 0, "deliver FLAG");
                        sash::checkpoint();
                        require(sash::signum() == SIGUSR1, "FLAG must retain its signal identity");
                        sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                        sash::checkpoint();
                        sash::clear_signum();
                        require(sash::signum() == 0, "clear only the most recent signal");
                    },
                    [](const sash::Shutdown &shutdown) {
                        require(shutdown.reason == sash::ShutdownReason::Completed,
                                "a historical FLAG cannot become an EXIT request");
                    }) == 0,
                "FLAG must not trigger a different or newly armed EXIT disposition");
        require(sash::run(
                    "EXIT",
                    [] {
                        sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                        sash::signal(SIGUSR2, sash::SignalDisposition::Flag);
                        require(std::raise(SIGUSR1) == 0 && std::raise(SIGUSR2) == 0,
                                "deliver EXIT followed by FLAG");
                        sash::checkpoint();
                        throw std::runtime_error("EXIT checkpoint returned");
                    },
                    [](const sash::Shutdown &shutdown) {
                        require(shutdown.reason == sash::ShutdownReason::Signal &&
                                    shutdown.status == 128 + SIGUSR1 &&
                                    shutdown.signal == SIGUSR1 && sash::signum() == SIGUSR2,
                                "latest FLAG must not overwrite the pending EXIT identity");
                    }) == 128 + SIGUSR1,
                "encode the triggering signal only at the exit boundary");
        require(sash::run(
                    "clear-pending",
                    [] {
                        sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                        require(std::raise(SIGUSR1) == 0, "deliver clear-pending signal");
                        sash::clear_signum();
                        sash::checkpoint();
                    },
                    [](const sash::Shutdown &shutdown) {
                        require(shutdown.signal == SIGUSR1 && sash::signum() == 0,
                                "clearing signum must not suppress pending EXIT");
                    }) == 128 + SIGUSR1,
                "pending EXIT survives an explicit most-recent reset");
        int ends = 0;
        require(sash::run(
                    "EXIT-signal", [] {},
                    [&](const sash::Shutdown &shutdown) {
                        ++ends;
                        sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                        require(std::raise(SIGUSR1) == 0, "deliver signal within EXIT");
                        sash::checkpoint();
                        require(shutdown.status == 0 && sash::signum() == SIGUSR1,
                                "EXIT keeps signal information without re-entry");
                    }) == 0 &&
                    ends == 1,
                "EXIT checkpoints must not start a second shutdown");
        require(sash::run("ignored",
                          [] {
                              sash::signal(SIGUSR1, sash::SignalDisposition::Ignore);
                              require(std::raise(SIGUSR1) == 0 && sash::signum() == 0,
                                      "ignored signals must be invisible");
                              sash::signal(SIGUSR1, sash::SignalDisposition::Default);
                              struct sigaction action{};
                              require(::sigaction(SIGUSR1, nullptr, &action) == 0 &&
                                          action.sa_handler == SIG_DFL,
                                      "DFL must install the kernel default");
                          }) == 0,
                "IGN and DFL are ordinary explicit dispositions");
    });
}

void lifecycle_signal_scopes() {
    in_child([] {
        default_signal(SIGUSR1);
        struct sigaction original{};
        require(::sigaction(SIGUSR1, nullptr, &original) == 0, "read original signal disposition");
        bool escaped = false;
        try {
            (void)sash::run(
                "restore-host-ERR",
                [] {
                    sash::signal(SIGUSR1, sash::SignalDisposition::Flag);
                    sash::fail_program(1);
                },
                nullptr, [](const sash::Shutdown &) { sash::write("unhandled", -1); });
        } catch (const sash::CommandError &) {
            escaped = true;
        }
        struct sigaction restored{};
        require(escaped && ::sigaction(SIGUSR1, nullptr, &restored) == 0 &&
                    restored.sa_handler == original.sa_handler &&
                    restored.sa_flags == original.sa_flags,
                "an escaping invalid host ERR must restore the original disposition");
        sigset_t mask;
        require(::sigprocmask(SIG_BLOCK, nullptr, &mask) == 0 &&
                    (::sigismember)(&mask, SIGUSR1) == 0,
                "lifecycle handoffs must restore the incoming signal mask");
        require(sash::signum() == 0, "completed drivers must not leak signal state");
    });
    const auto invalid = run_child([] {
        return sash::run(
            "invalid-signal", [] { sash::signal(SIGKILL, sash::SignalDisposition::Flag); }, nullptr,
            [](const sash::Shutdown &shutdown) {
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 2,
                        "failed registration uses the ordinary body error boundary");
            });
    });
    require(invalid.status == 2 &&
                invalid.diagnostic.find("install signal disposition") != std::string::npos &&
                invalid.diagnostic.find("cleanup failed") == std::string::npos,
            "failed registration must not leave a snapshot that fails again during restoration");
}

void lifecycle_foreground_signals(const std::string &helper) {
    in_child([&] {
        default_signal(SIGUSR1);
        for (const auto disposition :
             {sash::SignalDisposition::Flag, sash::SignalDisposition::Exit}) {
            bool completed = false;
            int ends = 0;
            const int status = sash::run(
                "foreground-signal",
                [&] {
                    sash::signal(SIGUSR1, disposition);
                    sash::checkpoint();
                    require(sash::try_execute(helper, {"signal-parent", std::to_string(SIGUSR1)})
                                .success(),
                            "a signal must not erase foreground command completion");
                    completed = true;
                    require(sash::signum() == SIGUSR1, "record the actual foreground signal");
                    sash::checkpoint();
                },
                [&](const sash::Shutdown &shutdown) {
                    ++ends;
                    require(completed,
                            "blocking foreground work completes before checkpoint shutdown");
                    int child_status;
                    require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                            "signal shutdown must not leave a foreground child");
                    require(shutdown.reason == (disposition == sash::SignalDisposition::Exit
                                                    ? sash::ShutdownReason::Signal
                                                    : sash::ShutdownReason::Completed),
                            "foreground FLAG and EXIT must keep separate behavior");
                });
            require(status == (disposition == sash::SignalDisposition::Exit ? 128 + SIGUSR1 : 0) &&
                        ends == 1,
                    "foreground signals use ordinary-context EXIT once");
        }
    });
    in_child([&] {
        default_signal(SIGPIPE);
        default_signal(SIGUSR1);
        int ack[2];
        require(::pipe(ack) == 0, "create signal producer handshake");
        require(::fcntl(ack[1], F_SETFD, FD_CLOEXEC) == 0,
                "the acknowledgement writer must not survive exec");
        std::string target = "unchanged";
        bool acknowledged = false;
        const auto output = sash::capture_stdout([&] {
            const int status = sash::run(
                "pipeline-signal",
                [&] {
                    sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                    target = sash::capture_stdout([&] {
                        sash::read_pipeline(
                            {{helper,
                              {"signal-handshake", std::to_string(SIGUSR1),
                               std::to_string(ack[0])}},
                             {helper, {"relay"}}},
                            [&](sash::LineReader &input) {
                                HandshakeWriter writer{ack[1]};
                                std::string line;
                                require(input.readline(line) && line == "ready",
                                        "signal producer must wait for the consumer");
                                sash::write("Y", ack[1]);
                                acknowledged = true;
                                require(input.readline(line), "retry signal-interrupted reader");
                                sash::checkpoint();
                                throw std::runtime_error("pipeline EXIT checkpoint returned");
                            });
                    });
                },
                [&](const sash::Shutdown &shutdown) {
                    require(
                        acknowledged && shutdown.signal == SIGUSR1 && target == "unchanged",
                        "signal during an active capture must unwind without partial assignment");
                    int child_status;
                    require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                            "signal unwind closes every pipeline endpoint before reaping");
                    sash::write("EXIT\n");
                });
            require(status == 128 + SIGUSR1, "captured pipeline uses the recorded EXIT signal");
        });
        require(::close(ack[0]) == 0 && ack[1] == -1, "close signal handshake");
        require(output == "EXIT\n", "signal EXIT must use the restored program stdout");
    });
    const auto before_ack = run_child([&] {
        int ack[2];
        require(::pipe(ack) == 0 && ::fcntl(ack[1], F_SETFD, FD_CLOEXEC) == 0,
                "prepare an exec-private acknowledgement writer");
        int ends = 0;
        const int status = sash::run(
            "before-ack",
            [&] {
                sash::read_from(
                    helper, {"signal-handshake", std::to_string(SIGUSR1), std::to_string(ack[0])},
                    [&](sash::LineReader &input) {
                        HandshakeWriter writer{ack[1]};
                        std::string line;
                        require(input.readline(line) && line == "ready",
                                "the producer must wait for acknowledgement");
                        sash::check(
                            sash::CommandResult{4, "consumer failed before acknowledgement"});
                    });
            },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 4,
                        "consumer failure must survive producer handshake EOF");
                int child_status;
                require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                        "pre-acknowledgement failure must reap its producer before ERR");
            });
        require(::close(ack[0]) == 0 && ack[1] == -1 && ends == 1,
                "the failed consumer must close its borrowed acknowledgement channel");
        return status;
    });
    require(before_ack.status == 4 && before_ack.diagnostic ==
                                          "command-helper: missing signal handshake reply\n"
                                          "before-ack: consumer failed before acknowledgement\n",
            "consumer failure before acknowledgement must finish without timeout or force-kill");
    const auto closed_output = run_child([&] {
        default_signal(SIGPIPE);
        int ack[2];
        require(::pipe(ack) == 0 && ::fcntl(ack[1], F_SETFD, FD_CLOEXEC) == 0,
                "prepare an exec-private output-close handshake");
        const auto result = sash::try_read_from(
            helper, {"signal-handshake", std::to_string(SIGUSR1), std::to_string(ack[0])},
            [&](sash::LineReader &input) {
                std::string line;
                require(input.readline(line) && line == "ready",
                        "read readiness before closing the unacknowledged producer output");
            });
        const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
        require(exit != nullptr && exit->status == 2 && ::fcntl(ack[1], F_GETFD) >= 0,
                "closed output must release the producer while the acknowledgement writer lives");
        int child_status;
        require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                "the unacknowledged producer must be reaped after output closes");
        require(::close(ack[0]) == 0 && ::close(ack[1]) == 0, "close the output-only handshake");
        return 0;
    });
    require(closed_output.status == 0 &&
                closed_output.diagnostic ==
                    "command-helper: signal output closed before acknowledgement\n",
            "ready/read/close must detect pipe closure without acknowledgement or scheduling luck");
    const auto child_exec_failure = run_child([&] {
        require(std::signal(SIGPIPE, SIG_IGN) != SIG_ERR,
                "make an unacknowledged producer's failed write return exit 2");
        int ack[2];
        require(::pipe(ack) == 0 && ::fcntl(ack[1], F_SETFD, FD_CLOEXEC) == 0,
                "prepare a failed-stage acknowledgement channel");
        bool called = false;
        int ends = 0;
        const int status = sash::run(
            "child-exec-failure",
            [&] {
                sash::read_pipeline(
                    {{helper,
                      {"signal-handshake", std::to_string(SIGUSR1), std::to_string(ack[0])}},
                     {helper + ".missing", {}}},
                    [&](sash::LineReader &) {
                        HandshakeWriter writer{ack[1]};
                        called = true;
                    });
            },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(
                    called && shutdown.reason == sash::ShutdownReason::Failure &&
                        shutdown.status == 2,
                    "child exec failure must allow the consumer and retain the earlier failure");
                int child_status;
                require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                        "closed output must release the unacknowledged producer");
            });
        require(::close(ack[0]) == 0 && ack[1] == -1 && ends == 1,
                "the consumer must adopt its writer and ERR must run once after cleanup");
        return status;
    });
    require(child_exec_failure.status == 2 &&
                child_exec_failure.diagnostic.find("child-exec-failure: " + helper +
                                                   ": command failed (exit 2)\n") !=
                    std::string::npos,
            ("child exec failure must complete without timeout or force-kill: status " +
             std::to_string(child_exec_failure.status) + ", " + child_exec_failure.diagnostic)
                .c_str());
}

void lifecycle_main_only() {
    in_child([] {
        int marker[2];
        require(::pipe(marker) == 0, "create main-only EXIT marker");
        pid_t child = -1;
        require(sash::run(
                    "main-only",
                    [&] {
                        child = ::fork();
                        require(child >= 0, "fork program body fixture");
                    },
                    [&](const sash::Shutdown &) { sash::write("E", marker[1]); }) == 0,
                "program owner must complete normally");
        int status;
        require(::waitpid(child, &status, 0) == child && WIFEXITED(status) &&
                    WEXITSTATUS(status) == 0,
                "forked body must leave without parent EXIT");
        require(::close(marker[1]) == 0, "close EXIT marker writer");
        char bytes[2];
        require(::read(marker[0], bytes, sizeof(bytes)) == 1 && bytes[0] == 'E',
                "only the main process may write the EXIT marker");
        require(::close(marker[0]) == 0, "close EXIT marker reader");

        child = -1;
        int ends = 0;
        require(sash::run(
                    "fork-in-EXIT", [] {},
                    [&](const sash::Shutdown &) {
                        ++ends;
                        child = ::fork();
                        require(child >= 0, "fork EXIT fixture");
                        if (child == 0) {
                            sash::exit_program(6);
                        }
                    }) == 0 &&
                    ends == 1,
                "fork inside EXIT must not re-enter it");
        require(::waitpid(child, &status, 0) == child && WIFEXITED(status) &&
                    WEXITSTATUS(status) == 6,
                "a forked EXIT child must take its own explicit exit");
    });
}

void lifecycle_signal_install_failure() {
    int ends = 0;
    const int status = sash::run(
        "signal-fault", [] { sash::signal(SIGUSR1, sash::SignalDisposition::Flag); }, nullptr,
        [&](const sash::Shutdown &shutdown) {
            ++ends;
            require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 2,
                    "expected injected signal installation failure");
        });
    require(status == 2 && ends == 1, "installation failure must reach ERR once");
}

void lifecycle_signal_err_failure(bool mask_failure) {
    bool caught = false;
    const int status = sash::run(
        "ERR-signal-fault", [] { sash::fail_program(7); }, nullptr,
        [&](const sash::Shutdown &) {
            try {
                sash::signal(SIGUSR1, sash::SignalDisposition::Flag);
            } catch (const sash::SetupError &error) {
                caught =
                    error.code().value() == EIO &&
                    std::string(error.what())
                            .find(mask_failure ? "block signals during lifecycle handoff"
                                               : "install signal disposition") != std::string::npos;
            }
        });
    require(caught && status == 7, "ERR must explicitly catch setup failure and preserve status");
}

void lifecycle_signal_restore_failure() {
    (void)sash::run(
        "restore-fault", [] { sash::signal(SIGUSR1, sash::SignalDisposition::Flag); },
        [](const sash::Shutdown &) { (void)sash::try_write("__EXIT_BEFORE_RESTORE__\n", 2); });
    throw std::runtime_error("expected injected fatal signal restoration failure");
}

void lifecycle_handoff_failure() {
    {
        AllocationFailure fault(1);
        (void)sash::run(
            "handoff-fault", [] {},
            [](const sash::Shutdown &) { (void)sash::try_write("__HANDOFF_HANDLER__\n", 2); });
    }
    throw std::runtime_error("expected injected fatal lifecycle handoff failure");
}

void terminal_routing() {
    const std::int64_t statuses[] = {0,
                                     1,
                                     -1,
                                     256,
                                     -256,
                                     4294967296,
                                     std::numeric_limits<std::int64_t>::min(),
                                     std::numeric_limits<std::int64_t>::max()};
    for (const auto status : statuses) {
        const int expected = static_cast<int>(static_cast<std::uint64_t>(status) & 255);
        int exits = 0;
        int errors = 0;
        require(sash::run(
                    "wide-exit", [=] { sash::exit_program(status); },
                    [&](const sash::Shutdown &shutdown) {
                        ++exits;
                        require(shutdown.status == status &&
                                    shutdown.reason == sash::ShutdownReason::ExplicitExit,
                                "every explicit exit selects EXIT with its full integer status");
                    },
                    [&](const sash::Shutdown &) { ++errors; }) == expected &&
                    exits == 1 && errors == 0,
                "explicit exit routes by cause independently of its complete integer");
        exits = errors = 0;
        require(sash::run(
                    "wide-fallthrough", [=]() -> std::int64_t { return status; },
                    [&](const sash::Shutdown &shutdown) {
                        ++exits;
                        require(shutdown.status == status &&
                                    shutdown.reason == sash::ShutdownReason::Completed,
                                "fall-through selects EXIT even when its status is nonzero");
                    },
                    [&](const sash::Shutdown &) { ++errors; }) == expected &&
                    exits == 1 && errors == 0,
                "successful cleanup preserves the complete fall-through status");

        const auto failure = run_child([=] {
            int exits = 0;
            int errors = 0;
            const int result = sash::run(
                "wide-fail", [=] { sash::fail_program(status); },
                [&](const sash::Shutdown &) { ++exits; },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(shutdown.status == status && shutdown.signal == 0 &&
                                shutdown.reason == sash::ShutdownReason::Failure,
                            "explicit fail supplies ERR its full status, including zero");
                });
            require(exits == 0 && errors == 1, "explicit fail selects only ERR");
            return result;
        });
        require(failure.status == expected && failure.diagnostic.empty(),
                "explicit fail is a quiet terminal request, not a command failure diagnostic");
    }

    int calls = 0;
    require(sash::run(
                "no-EXIT", [] { sash::exit_program(256); }, nullptr,
                [&](const sash::Shutdown &) { ++calls; }) == 0 &&
                calls == 0,
            "missing EXIT cannot substitute ERR");
    require(sash::run(
                "no-ERR", [] { sash::fail_program(256); }, [&](const sash::Shutdown &) { ++calls; },
                nullptr) == 0 &&
                calls == 0,
            "missing ERR cannot substitute EXIT even when the process byte is zero");
    require(sash::run(
                "empty-ERR", [] { sash::fail_program(7); }, nullptr,
                [](const sash::Shutdown &) {}) == 7,
            "an explicitly present empty ERR preserves its incoming status");
    require(sash::run(
                "empty-EXIT", [] { sash::exit_program(7); }, [](const sash::Shutdown &) {},
                [&](const sash::Shutdown &) { ++calls; }) == 7 &&
                calls == 0,
            "an explicitly present empty EXIT preserves its incoming nonzero status");
    require(sash::run(
                "default-fail", [] { sash::fail_program(); },
                [](const sash::Shutdown &) { require(false, "default fail entered EXIT"); },
                [](const sash::Shutdown &shutdown) {
                    require(shutdown.status == 1, "fail defaults to status one");
                }) == 1,
            "default fail selects ERR");
    require(sash::run(
                "caught",
                [&] {
                    try {
                        sash::check(sash::CommandResult{7, "caught"});
                    } catch (const sash::CommandError &) {
                        require(calls == 0, "caught failure cannot dispatch a handler");
                    }
                },
                [&](const sash::Shutdown &) { ++calls; },
                [](const sash::Shutdown &) { require(false, "caught failure entered ERR"); }) ==
                    0 &&
                calls == 1,
            "continued caught failure eventually selects only orderly EXIT");
}

void terminal_exit_failures() {
    const auto checked = run_child([] {
        int exits = 0;
        int errors = 0;
        bool later = false;
        const int status = sash::run(
            "checked-EXIT", [] {},
            [&](const sash::Shutdown &shutdown) {
                ++exits;
                require(shutdown.status == 0, "EXIT receives its orderly entry");
                sash::check(sash::CommandResult{7, "cleanup failed"});
                later = true;
            },
            [&](const sash::Shutdown &shutdown) {
                ++errors;
                require(exits == 1 && !later && shutdown.reason == sash::ShutdownReason::Failure &&
                            shutdown.status == 7,
                        "uncaught checked EXIT failure replaces the incoming status for ERR");
            });
        require(exits == 1 && errors == 1, "checked EXIT can progress to ERR only once");
        return status;
    });
    require(checked.status == 7 && checked.diagnostic == "checked-EXIT: cleanup failed\n",
            "checked EXIT failure is diagnosed once before ERR");

    for (const std::int64_t requested : {0, 7, 256}) {
        const int expected = static_cast<int>(static_cast<std::uint64_t>(requested) & 255);
        int exits = 0;
        int errors = 0;
        require(sash::run(
                    "EXIT-exit", [] {},
                    [&](const sash::Shutdown &) {
                        ++exits;
                        sash::exit_program(requested);
                    },
                    [&](const sash::Shutdown &) { ++errors; }) == expected &&
                    exits == 1 && errors == 0,
                "exit in EXIT terminates directly for every requested status");
        exits = errors = 0;
        require(sash::run(
                    "EXIT-fail", []() -> std::int64_t { return 23; },
                    [&](const sash::Shutdown &shutdown) {
                        ++exits;
                        require(shutdown.status == 23, "EXIT receives its original status");
                        sash::fail_program(requested);
                    },
                    [&](const sash::Shutdown &shutdown) {
                        ++errors;
                        require(shutdown.status == requested &&
                                    shutdown.reason == sash::ShutdownReason::Failure,
                                "fail in EXIT replaces its incoming status and enters ERR");
                    }) == expected &&
                    exits == 1 && errors == 1,
                "explicit fail progresses from EXIT to ERR even at zero");
        exits = errors = 0;
        require(sash::run(
                    "ERR-exit", [] { sash::fail_program(23); },
                    [&](const sash::Shutdown &) { ++exits; },
                    [&](const sash::Shutdown &) {
                        ++errors;
                        sash::exit_program(requested);
                    }) == expected &&
                    exits == 0 && errors == 1,
                "exit in ERR terminates directly with its replacement status");
        exits = errors = 0;
        require(sash::run(
                    "ERR-fail", [] { sash::fail_program(23); },
                    [&](const sash::Shutdown &) { ++exits; },
                    [&](const sash::Shutdown &) {
                        ++errors;
                        sash::fail_program(requested);
                    }) == expected &&
                    exits == 0 && errors == 1,
                "fail in ERR terminates directly without re-entry");
    }

    const auto setup = run_child([] {
        int errors = 0;
        const int status = sash::run(
            "EXIT-setup", [] {},
            [](const sash::Shutdown &) {
                throw sash::SetupError(std::make_error_code(std::errc::io_error), "cleanup setup");
            },
            [&](const sash::Shutdown &shutdown) {
                ++errors;
                require(shutdown.status == 2, "EXIT operand/setup failure enters ERR");
            });
        require(errors == 1, "EXIT setup failure dispatches ERR exactly once");
        return status;
    });
    require(setup.status == 2 && setup.diagnostic.find("EXIT-setup: cleanup setup") == 0,
            "EXIT setup failure retains its diagnostic");
}

void terminal_fatal_faults() {
    const auto arithmetic = run_child([] {
        int errors = 0;
        bool later = false;
        const int status = sash::run(
            "ERR-arithmetic", [] { (void)sash::div(1, 0); }, nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++errors;
                require(shutdown.status == 2, "first fatal arithmetic fault attempts ERR");
                (void)sash::neg(std::numeric_limits<std::int64_t>::min());
                later = true;
            });
        require(errors == 1 && !later, "fatal ERR fault terminates without retry or continuation");
        return status;
    });
    require(arithmetic.status == 2 &&
                arithmetic.diagnostic ==
                    "ERR-arithmetic: division by zero\nERR-arithmetic: arithmetic overflow\n",
            "each fatal arithmetic fault is diagnosed once");

    const auto allocation = run_child([] {
        int errors = 0;
        bool later = false;
        int status = 0;
        const auto before = rejected_allocations;
        {
            const AllocationFailure fault(1);
            status = sash::run(
                "ERR-allocation", [] { const std::string value(256, 'x'); }, nullptr,
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(shutdown.status == 2 && rejected_allocations == before + 1,
                            "ERR entry must allocate nothing with the allocation fault still live");
                    const std::string value(256, 'y');
                    later = true;
                });
        }
        require(status == 2 && errors == 1 && !later && rejected_allocations == before + 2,
                "first heap fault enters ERR and a second heap fault stops it");
        return status;
    });
    require(allocation.status == 2 &&
                allocation.diagnostic ==
                    "ERR-allocation: out of memory\nERR-allocation: out of memory\n",
            "fatal heap entry and diagnostics need no fresh C++ allocation");

    const auto exit_heap = run_child([] {
        int errors = 0;
        int status = 0;
        const auto before = rejected_allocations;
        {
            const AllocationFailure fault(1);
            status = sash::run(
                "EXIT-heap", [] {},
                [](const sash::Shutdown &) { const std::string value(256, 'x'); },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(shutdown.status == 2 && rejected_allocations == before + 1,
                            "first heap fault in EXIT attempts allocation-free ERR");
                });
        }
        require(status == 2 && errors == 1 && rejected_allocations == before + 1,
                "EXIT heap dispatch adds no allocation or retry");
        return status;
    });
    require(exit_heap.status == 2 && exit_heap.diagnostic == "EXIT-heap: out of memory\n",
            "EXIT heap fault retains its original fatal status");

    const auto startup = run_child([] {
        prepare_fd_limit_fixture();
        const int reserved = ::fcntl(1, F_DUPFD_CLOEXEC, 9);
        require(reserved >= 9 && ::close(reserved) == 0, "choose a closed source fd for startup");
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "read startup descriptor limit");
        auto limited = original;
        limited.rlim_cur = 3;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "force invoker snapshot failure");
        bool body = false;
        bool recovered = false;
        int errors = 0;
        int status = 0;
        const auto before = rejected_allocations;
        {
            const AllocationFailure fault(1);
            status = sash::run(
                "startup-heap", {reserved}, [&] { body = true; },
                [](const sash::Shutdown &) { require(false, "startup heap fault selected EXIT"); },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(!body && shutdown.status == 2 && rejected_allocations == before + 1,
                            "startup heap fault attempts ERR without allocating on entry");
                    require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore limit in ERR");
                    allocation_failure_size = 0;
                    std::vector<int> occupied;
                    while (true) {
                        const int fd = ::open("/dev/null", O_RDONLY | O_CLOEXEC);
                        require(fd >= 0 && fd <= reserved,
                                "fill descriptors below reserved source");
                        if (fd == reserved) {
                            require(::close(fd) == 0, "leave source descriptor closed");
                            break;
                        }
                        occupied.push_back(fd);
                    }
                    const auto output = sash::capture_stdout([&] {
                        require(::fcntl(reserved, F_GETFD) < 0 && errno == EBADF,
                                "startup ERR must retain source reservations without snapshots");
                        sash::write("recovered");
                    });
                    for (const int fd : occupied) {
                        require(::close(fd) == 0, "close startup recovery fillers");
                    }
                    recovered = output == "recovered";
                });
        }
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore startup descriptor limit");
        require(status == 2 && !body && recovered && errors == 1,
                "startup ERR sees ready globals and independently live source metadata");
        return status;
    });
    require(startup.status == 2 && startup.diagnostic == "startup-heap: out of memory\n",
            "heap failure during startup error construction must still attempt ERR");
}

void terminal_signal_guards(const std::string &helper) {
    in_child([&] {
        default_signal(SIGUSR1);
        for (const bool accepted : {false, true}) {
            std::string current = "initial";
            bool resolved = false;
            bool later = false;
            const int status = sash::run(
                "protected-return",
                [&] {
                    sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                    const auto acquire = [&] {
                        require(std::raise(SIGUSR1) == 0, "receive signal inside acquisition");
                        sash::checkpoint(true);
                        require(sash::signum() == SIGUSR1, "deferral must not mask receipt");
                        return std::string("fresh");
                    };
                    current = acquire();
                    sash::checkpoint(true);
                    if (!accepted) {
                        current = "fallback";
                    }
                    resolved = true;
                    sash::checkpoint();
                    later = true;
                },
                [&](const sash::Shutdown &shutdown) {
                    require(resolved && !later && current == (accepted ? "fresh" : "fallback") &&
                                shutdown.reason == sash::ShutdownReason::Signal &&
                                shutdown.signal == SIGUSR1,
                            "EXIT cannot split a return acquisition from attest/replacement");
                },
                [](const sash::Shutdown &) { require(false, "protected signal selected ERR"); });
            require(status == 128 + SIGUSR1, "resolved protected span dispatches the pending EXIT");
        }

        const auto failed = run_child([] {
            bool exited = false;
            int errors = 0;
            const int status = sash::run(
                "protected-failure",
                [] {
                    sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                    require(std::raise(SIGUSR1) == 0, "receive pending failure signal");
                    sash::checkpoint(true);
                    sash::check(sash::CommandResult{7, "acquisition failed"});
                },
                [&](const sash::Shutdown &) { exited = true; },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(!exited && shutdown.reason == sash::ShutdownReason::Failure &&
                                shutdown.status == 7 && sash::signum() == SIGUSR1,
                            "pending EXIT cannot convert protected failure into orderly dispatch");
                    require(std::raise(SIGUSR1) == 0, "receive signal inside ERR");
                    sash::checkpoint();
                });
            require(errors == 1, "signals cannot re-enter ERR");
            return status;
        });
        require(failed.status == 7 &&
                    failed.diagnostic == "protected-failure: acquisition failed\n",
                "ordinary failure takes precedence over deferred signal dispatch");

        for (const bool failure : {false, true}) {
            for (const std::int64_t requested : {0, 7, 256}) {
                const int expected = static_cast<int>(static_cast<std::uint64_t>(requested) & 255);
                int exits = 0;
                int errors = 0;
                require(sash::run(
                            "protected-explicit",
                            [&] {
                                sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                                require(std::raise(SIGUSR1) == 0, "receive pending EXIT signal");
                                sash::checkpoint(true);
                                if (failure) {
                                    sash::fail_program(requested);
                                }
                                sash::exit_program(requested);
                            },
                            [&](const sash::Shutdown &shutdown) {
                                ++exits;
                                require(!failure && shutdown.status == requested &&
                                            shutdown.signal == 0 &&
                                            shutdown.reason == sash::ShutdownReason::ExplicitExit,
                                        "explicit exit remains orderly despite pending signal");
                            },
                            [&](const sash::Shutdown &shutdown) {
                                ++errors;
                                require(failure && shutdown.status == requested &&
                                            shutdown.signal == 0 &&
                                            shutdown.reason == sash::ShutdownReason::Failure,
                                        "explicit fail keeps its cause despite pending signal");
                            }) == expected &&
                            exits == (failure ? 0 : 1) && errors == (failure ? 1 : 0),
                        "signal protection never defers or reclassifies explicit exit/fail");
            }
        }

        bool false_edge = false;
        bool later = false;
        require(sash::run(
                    "protected-reader",
                    [&] {
                        sash::signal(SIGUSR1, sash::SignalDisposition::Exit);
                        sash::read_from(helper, {"exit", "0"}, [&](sash::LineReader &input) {
                            std::string line = "old";
                            require(!input.readline(line),
                                    "empty producer takes false reader edge");
                            false_edge = true;
                            require(std::raise(SIGUSR1) == 0, "receive reader completion signal");
                            sash::checkpoint(true);
                        });
                        sash::checkpoint();
                        later = true;
                    },
                    [&](const sash::Shutdown &shutdown) {
                        require(false_edge && !later && shutdown.signal == SIGUSR1,
                                "post-reader poll dispatches without inventing a body attest");
                        int child_status;
                        require(::waitpid(-1, &child_status, WNOHANG) < 0 && errno == ECHILD,
                                "reader completion reaps its child before protected EXIT");
                    }) == 128 + SIGUSR1,
                "reader false edge and completion preserve signal dispatch");
    });
}

void terminal_resources(const std::string &helper) {
    RedirectFiles files;
    in_child([&] {
        const auto probe = descriptor_probe_arguments();
        std::string pending = "initial";
        std::string report;
        int saved = 17;
        int errors = 0;
        const auto output = sash::capture_stdout([&] {
            const int status = sash::run(
                "handler-resources", [] {},
                [&](const sash::Shutdown &) {
                    saved = 23;
                    pending = sash::capture_stdout([&] {
                        sash::write("unpublished");
                        sash::fail_program(256);
                    });
                },
                [&](const sash::Shutdown &shutdown) {
                    ++errors;
                    require(shutdown.status == 256 && saved == 23 && pending == "initial",
                            "ERR sees completed global writes, never an interrupted assignment");
                    require(sash::try_execute(helper, probe).success(),
                            "EXIT capture fds must close before ERR");
                    report = sash::capture_stdout([] { sash::write("cleanup"); });
                    (void)sash::try_write(report);
                });
            require(status == 0 && errors == 1 && report == "cleanup",
                    "ERR capture has an independent restored scope");
        });
        require(output == "cleanup", "ERR output must not append to an interrupted EXIT capture");

        const auto restored = sash::capture_stdout([&] {
            require(sash::run(
                        "second-restore", [] {},
                        [&](const sash::Shutdown &) {
                            const int fd = ::open(files.path("raw").c_str(),
                                                  O_WRONLY | O_CREAT | O_TRUNC, 0600);
                            require(fd >= 0 && ::dup2(fd, 1) == 1 && ::close(fd) == 0,
                                    "change stdout after first invoker restoration");
                            sash::fail_program(7);
                        },
                        [](const sash::Shutdown &) { (void)sash::try_write("ERR"); }) == 7,
                    "EXIT-to-ERR retains original invoker snapshots");
        });
        require(restored == "ERR" && files.get("raw").empty(),
                "invoker stdout must be restored again before ERR");

        int marker[2];
        require(::pipe(marker) == 0, "create main-only ERR marker");
        pid_t child = -1;
        require(sash::run(
                    "child-ERR",
                    [&] {
                        struct ChildUnwind {
                            int fd;
                            pid_t owner = ::getpid();
                            ~ChildUnwind() {
                                if (::getpid() != owner && ::write(fd, "U", 1) != 1) {
                                    std::_Exit(1);
                                }
                            }
                        } lifetime{marker[1]};
                        child = ::fork();
                        require(child >= 0, "fork ERR ownership fixture");
                        sash::fail_program(256);
                    },
                    nullptr,
                    [&](const sash::Shutdown &) { (void)sash::try_write("E", marker[1]); }) == 0,
                "parent explicit fail enters ERR even when the process byte is zero");
        int status;
        require(::waitpid(child, &status, 0) == child && WIFEXITED(status) &&
                    WEXITSTATUS(status) == 0,
                "child keeps only the process byte without parent's ERR");
        require(::close(marker[1]) == 0, "close ERR marker writer");
        char bytes[2];
        require(::read(marker[0], bytes, sizeof(bytes)) == 1 && bytes[0] == 'E',
                "only the owner runs ERR and the child cannot unwind parent ownership");
        require(::close(marker[0]) == 0, "close ERR marker reader");
    });
}

void collection_cells() {
    sash::Array<std::string> strings;
    sash::Array<std::int64_t> integers;
    sash::Map<std::string> labels;
    sash::Map<std::int64_t> counts;
    require(sash::cell(strings, 99).empty() && sash::cell(integers, 99) == 0 &&
                sash::cell(labels, "absent").empty() && sash::cell(counts, "absent") == 0,
            "missing cells must read typed zero");
    require(strings.empty() && integers.empty() && labels.empty() && counts.empty(),
            "reads must not insert missing cells");
    sash::set_cell(strings, 2, "");
    sash::set_cell(strings, 5, "present");
    sash::set_cell(integers, 2, 0);
    sash::set_cell(integers, 5, 7);
    sash::set_cell(labels, "-1", "");
    sash::set_cell(counts, "-1", 0);
    require(sash::len(strings) == 2 && sash::len(integers) == 2 && sash::len(labels) == 1 &&
                sash::len(counts) == 1,
            "length must count present cells, including empty and zero values");
    auto forwarded = [](sash::Array<std::int64_t> &first, sash::Array<std::int64_t> &second) {
        sash::set_cell(first, 5, sash::cell(second, 5) + 1);
        sash::unset(second, 2);
    };
    auto forward = [&](sash::Array<std::int64_t> &array) { forwarded(array, array); };
    forward(integers);
    require(sash::cell(integers, 5) == 8 && sash::len(integers) == 1,
            "C++ forwarded and aliased references must preserve collection identity");
    auto copy = strings;
    sash::set_cell(strings, 5, "changed");
    require(sash::cell(copy, 5) == "present", "whole-container copies must be independent");

    for (const auto index : {std::int64_t{-1}, std::numeric_limits<std::int64_t>::min()}) {
        const std::function<void()> operations[] = {
            [&] { (void)sash::cell(strings, index); },
            [&] { sash::set_cell(strings, index, "invalid"); },
            [&] { sash::unset(strings, index); },
            [&] { (void)sash::cell(integers, index); },
            [&] { sash::set_cell(integers, index, 3); },
            [&] { sash::unset(integers, index); },
        };
        for (const auto &operation : operations) {
            bool rejected = false;
            try {
                operation();
            } catch (const sash::SetupError &error) {
                rejected = error.code() == std::errc::invalid_argument &&
                           std::string(error.what()).find("nonnegative") != std::string::npos;
            }
            require(rejected, "negative indices must fail for every indexed-cell operation");
        }
    }
    require(sash::len(strings) == 2 && sash::cell(strings, 5) == "changed" &&
                sash::len(integers) == 1 && sash::cell(integers, 5) == 8,
            "invalid indices must leave collections unchanged");
    sash::unset(labels, "-1");
    sash::unset(counts, "absent");
    require(labels.empty() && sash::cell(counts, "-1") == 0 && sash::len(counts) == 1,
            "negative-looking string keys remain valid and missing deletion does not insert");
    strings.clear();
    integers.clear();
    require(sash::len(strings) == 0 && sash::len(integers) == 0, "clear must remove all cells");
}

void collection_traversal() {
    const std::string original(256, 'a');
    sash::Array<std::string> array{{2, original}, {5, "old"}, {9, "deleted"}};
    auto &alias = array;
    std::vector<std::string> seen;
    for (const auto &value : sash::values(array)) {
        if (value == original) {
            sash::unset(alias, 2);
            require(value == original, "loop values must survive erasure of their source cell");
            sash::set_cell(alias, 1, "earlier");
            sash::set_cell(alias, 2, "reinserted");
            sash::set_cell(alias, 3, "inserted");
            sash::set_cell(alias, 5, "updated");
            sash::unset(alias, 9);
        } else if (value == "updated") {
            alias.clear();
            require(value == "updated", "loop values must survive clearing the collection");
            sash::set_cell(alias, 0, "earlier after clear");
            sash::set_cell(alias, 6, "last");
        }
        seen.push_back(value);
    }
    require(seen == std::vector<std::string>{original, "inserted", "updated", "last"},
            "live traversal must resume at the next greater key after aliased mutations");

    sash::Map<std::int64_t> map{{"delta", 4}, {"bravo", 2}, {"foxtrot", 6}};
    std::vector<std::string> entries;
    for (const auto &key : sash::keys(map)) {
        const auto value = sash::cell(map, key);
        if (key == "bravo") {
            sash::unset(map, key);
            require(key == "bravo", "key loop variables must survive erasing the current cell");
            sash::set_cell(map, "alpha", 1);
            sash::set_cell(map, "bravo", 20);
            sash::set_cell(map, "charlie", 3);
            sash::set_cell(map, "delta", 40);
            sash::unset(map, "foxtrot");
        }
        entries.push_back(key + ":" + std::to_string(value));
    }
    require(entries == std::vector<std::string>{"bravo:2", "charlie:3", "delta:40"},
            "map traversal must be sorted, live, and never revisit earlier/current keys");
    sash::Map<std::int64_t> clear_map{{"a", 1}, {"b", 2}};
    for (const auto value : sash::values(clear_map)) {
        clear_map.clear();
        require(value == 1, "map value traversal must copy the current value");
    }
    sash::Array<std::int64_t> numbers{{2, 2}, {5, 5}};
    std::vector<std::int64_t> visited;
    for (const auto value : sash::values(numbers)) {
        visited.push_back(value);
        if (value == 2) {
            sash::set_cell(numbers, 3, 3);
            continue;
        }
        break;
    }
    require(visited == std::vector<std::int64_t>{2, 3},
            "continue must advance the live cursor and break must stop it");
    const sash::Array<std::int64_t> empty;
    for (const auto value : sash::values(empty)) {
        (void)value;
        require(false, "empty live traversal must not produce a value");
    }
}

void collection_values() {
    const std::string bytes("a\0b", 3);
    sash::Map<std::string> map{{"z", "last"}, {"a", ""}, {"m", bytes}};
    auto snapshot = sash::snapshot_keys(map);
    sash::unset(map, "m");
    sash::set_cell(map, "b", "new");
    require(sash::join(snapshot, ",") == "a,m,z" && sash::len(snapshot) == 3,
            "key snapshots must be sorted and independent from later mutation");
    require(sash::join(map, "|") == "|new|last", "map join must traverse sorted values, not keys");
    sash::Array<std::string> binary{{2, ""}, {5, bytes}, {9, std::string(8192, 'x')}};
    require(sash::join(binary, std::string_view("\0", 1)) ==
                std::string("\0", 1) + bytes + std::string("\0", 1) + std::string(8192, 'x'),
            "join must retain empty cells, binary values/separators, and output beyond 4 KiB");
    require(sash::join(binary, "") == bytes + std::string(8192, 'x'),
            "an explicit empty separator must not become the default space");
    sash::Array<std::int64_t> integers{{2, 0}, {5, std::numeric_limits<std::int64_t>::min()}};
    require(sash::join(integers) == "0 -9223372036854775808",
            "integer joins must render typed values, including zero and the signed minimum");
    require(sash::join(sash::Array<std::string>{}).empty(), "empty joins must be empty");

    sash::Array<std::string> pairs{{0, "z"},  {3, "one"},    {5, "a"},      {9, "two"},
                                   {20, "z"}, {21, "three"}, {30, "orphan"}};
    const auto elided = sash::map_pairs_elided(pairs);
    require(
        elided == sash::Map<std::string>{{"a", "two"}, {"z", "three"}},
        "pair conversion must walk sparse values, overwrite duplicate keys and elide the odd tail");
    bool used = false;
    const auto filled = sash::map_pairs_or(pairs, [&] {
        used = true;
        return "extra";
    });
    require(used && sash::cell(filled, "extra") == "orphan" && sash::len(filled) == 3,
            "an odd pair default must supply the key, not the value");
    sash::Array<std::int64_t> numeric_pairs{{0, 2}, {1, 0}, {2, 3}, {3, -7}};
    const auto numeric = sash::map_pairs_required(numeric_pairs, [] {
        throw std::runtime_error("unused pair requirement evaluated");
        return "";
    });
    require(numeric == sash::Map<std::int64_t>{{"2", 0}, {"3", -7}},
            "integer pair conversion must format keys while retaining typed values");
    require(sash::map_pairs_required(sash::Array<std::string>{},
                                     [] {
                                         throw std::runtime_error(
                                             "empty even map evaluated an odd-tail requirement");
                                         return "";
                                     })
                .empty(),
            "an empty array is a valid empty pair map");

    sash::Map<std::int64_t> live{{"a", 1}, {"c", 3}, {"e", 5}, {"g", 7}, {"z", 26}};
    const auto loop_keys = sash::snapshot_keys(live);
    std::vector<std::pair<std::string, std::int64_t>> visits;
    for (const auto key : sash::values(loop_keys)) {
        visits.emplace_back(key, sash::cell(live, key));
        if (key == "a") {
            sash::unset(live, "a");
            sash::unset(live, "c");
            sash::set_cell(live, "a", 10);
            sash::set_cell(live, "b", 2);
        } else if (key == "c") {
            sash::set_cell(live, "c", 30);
            sash::set_cell(live, "e", 50);
        } else if (key == "e") {
            live.clear();
            sash::set_cell(live, "g", 700);
            sash::set_cell(live, "x", 24);
        } else if (key == "g") {
            live = {{"q", 17}, {"z", 260}};
        }
    }
    require(visits ==
                std::vector<std::pair<std::string, std::int64_t>>{
                    {"a", 1}, {"c", 0}, {"e", 50}, {"g", 700}, {"z", 260}},
            "snapshot key loops must keep every original key and read each cell live");
}

void collection_publication() {
    const std::string bytes("a\0b", 3);
    sash::Array<std::string> target{{2, "kept"}, {5, ""}};
    const sash::Array<std::string> source{{3, bytes}, {9, ""}};
    auto forward = [](sash::Array<std::string> &slot, const sash::Array<std::string> &batch) {
        sash::append_batch(slot, batch);
    };
    forward(target, source);
    sash::append_batch(target, {});
    require(
        target == sash::Array<std::string>{{2, "kept"}, {5, ""}, {6, bytes}, {7, ""}} &&
            source == sash::Array<std::string>{{3, bytes}, {9, ""}},
        "batch fills append after the greatest index without losing empty/binary cells or source");

    sash::Array<std::string> ready{{0, std::string(2048, 'x')}, {1, "last"}};
    {
        AllocationFailure fault(1);
        sash::append_batch(target, std::move(ready));
    }
    require(sash::len(target) == 6 && sash::cell(target, 8) == std::string(2048, 'x') &&
                sash::cell(target, 9) == "last",
            "a prepared batch must publish without allocating or copying its values");

    const auto maximum = std::numeric_limits<std::int64_t>::max();
    sash::Array<std::int64_t> numbers{{maximum - 1, 7}};
    bool overflow = false;
    try {
        sash::append_batch(numbers, {{0, 8}, {1, 9}});
    } catch (const sash::ArithmeticError &error) {
        overflow = error.fault() == sash::ArithmeticFault::Overflow;
    }
    require(overflow && numbers == sash::Array<std::int64_t>{{maximum - 1, 7}},
            "append index overflow must be fatal before publishing any part of the batch");
    sash::append_batch(numbers, {{0, 8}});
    sash::append_batch(numbers, {});
    require(numbers == sash::Array<std::int64_t>{{maximum - 1, 7}, {maximum, 8}},
            "the last representable index and an empty batch must remain valid");

    for (const auto index : {std::int64_t{-1}, std::numeric_limits<std::int64_t>::min()}) {
        bool rejected = false;
        try {
            sash::append_batch(target, {{index, "invalid"}});
        } catch (const sash::SetupError &error) {
            rejected = error.code() == std::errc::invalid_argument;
        }
        require(rejected && sash::len(target) == 6 && sash::cell(target, 9) == "last",
                "an invalid batch index must not partially publish");
    }

    sash::Array<std::string> scratch{{0, "expired"}, {1, "old tail"}};
    for (const auto *value : {"first", "second"}) {
        sash::construct_fresh(scratch, [&] { return sash::Array<std::string>{{0, value}}; });
        require(scratch == sash::Array<std::string>{{0, value}},
                "repeated scratch construction must replace rather than accumulate");
    }
    sash::Map<std::int64_t> map{{"expired", 7}};
    sash::construct_fresh(map, [] { return sash::Map<std::int64_t>{{"empty", 0}, {"value", 8}}; });
    require(map == sash::Map<std::int64_t>{{"empty", 0}, {"value", 8}},
            "fresh map construction must preserve integer cells, including stored zero");
    bool failed = false;
    try {
        sash::construct_fresh(map, []() -> sash::Map<std::int64_t> {
            throw sash::ArithmeticError(sash::ArithmeticFault::Overflow);
        });
    } catch (const sash::ArithmeticError &error) {
        failed = error.fault() == sash::ArithmeticFault::Overflow;
    }
    require(failed && map.empty(),
            "failed fresh map construction cannot resurrect an old instance");

    for (const bool fresh : {false, true}) {
        const auto result = run_child([&] {
            const sash::Array<std::string> previous{{2, "kept"}};
            auto destination = previous;
            bool continued = false;
            const auto rejected_before = rejected_allocations;
            return sash::run(
                "publication-report",
                [&] {
                    auto build = [] {
                        sash::Array<std::string> batch{{0, "partial"}};
                        batch.emplace(1, std::string(2048, 'x'));
                        return batch;
                    };
                    AllocationFailure fault(1024);
                    if (fresh) {
                        sash::construct_fresh(destination, build);
                    } else {
                        sash::append_batch(destination, build());
                    }
                    continued = true;
                },
                nullptr,
                [&](const sash::Shutdown &shutdown) {
                    const bool intact = fresh ? destination.empty() : destination == previous;
                    sash::exit_program(shutdown.reason == sash::ShutdownReason::Failure &&
                                               shutdown.status == 2 && intact && !continued &&
                                               rejected_allocations == rejected_before + 1
                                           ? 17
                                           : 18);
                });
        });
        require(result.status == 17 && result.diagnostic == "publication-report: out of memory\n",
                "ERR must observe an unchanged ordinary target or an empty fresh target after OOM");
    }
}

void collection_dispositions() {
    sash::Array<std::string> strings{{2, ""}, {5, "present"}};
    sash::Map<std::int64_t> numbers{{"zero", 0}, {"one", 1}};
    std::size_t calls = 0;
    auto fallback = [&] {
        ++calls;
        return "default";
    };
    require(sash::default_value(sash::cell(strings, 5), fallback) == "present" && calls == 0,
            "defaults must not evaluate an unused fallback");
    require(sash::default_value(sash::cell(strings, 2), fallback) == "default" &&
                sash::default_value(sash::cell(strings, 99), fallback) == "default" && calls == 2 &&
                sash::len(strings) == 2,
            "stored empty and missing string cells must use the same lazy scalar default");
    require(sash::default_value(sash::cell(numbers, "zero"), [] { return std::int64_t{8}; }) == 8 &&
                sash::default_value(sash::cell(numbers, "missing"),
                                    [] { return std::int64_t{9}; }) == 9,
            "integer defaults must test typed zero, not key presence or text");
    require(sash::default_value(std::string{"0"},
                                [] {
                                    throw std::runtime_error(
                                        "nonempty string zero evaluated its fallback");
                                    return "";
                                }) == "0",
            "string zero must remain distinct from integer zero for dispositions");
    require(sash::required_value(sash::cell(strings, 5),
                                 [] {
                                     throw std::runtime_error("unused requirement evaluated");
                                     return "";
                                 }) == "present",
            "required values must not evaluate the message on success");

    const std::function<void()> failures[] = {
        [&] { (void)sash::required_value(sash::cell(strings, 2), [] { return "empty cell"; }); },
        [&] {
            (void)sash::required_value(sash::cell(numbers, "zero"), [] { return "zero cell"; });
        },
        [&] {
            std::vector<std::string> arguments{"kept"};
            try {
                sash::append_splat_required(arguments, sash::Array<std::string>{},
                                            [] { return "empty splat"; });
            } catch (const sash::CommandError &) {
                require(arguments == std::vector<std::string>{"kept"},
                        "a required empty splat must leave earlier arguments unchanged");
                throw;
            }
        },
        [&] {
            (void)sash::map_pairs_required(sash::Array<std::string>{{2, "odd"}},
                                           [] { return "odd pair"; });
        },
    };
    for (const auto &failure : failures) {
        bool rejected = false;
        try {
            failure();
        } catch (const sash::CommandError &error) {
            rejected =
                error.status() == 2 && std::string(error.what()).find("required value: ") == 0;
        }
        require(rejected, "requirements must raise the ordinary checked failure");
    }
    std::vector<std::string> arguments;
    sash::append_argument(arguments, "");
    sash::append_elided(arguments, sash::cell(strings, 2));
    sash::append_elided(arguments, sash::cell(numbers, "zero"));
    sash::append_elided(arguments, sash::cell(numbers, "one"));
    sash::append_elided(arguments, "0");
    sash::append_splat_or(arguments, sash::Array<std::string>{}, [] { return ""; });
    sash::append_splat_or(arguments, strings, [] {
        throw std::runtime_error("unused splat default evaluated");
        return "";
    });
    require(arguments == std::vector<std::string>{"", "1", "0", "", "", "present"},
            "only explicit elision drops a scalar; splats retain present empty cells");
    const auto escaped = run_child([] {
        return sash::run("collection-report", [] {
            (void)sash::required_value(std::string{}, [] { return "missing option"; });
            std::_Exit(99);
        });
    });
    require(escaped.status == 2 &&
                escaped.diagnostic == "collection-report: required value: missing option\n",
            "uncaught collection requirements must reach the existing program boundary once");
}

void collection_arguments(const std::string &helper) {
    sash::Array<std::string> strings{{2, ""}, {7, "a b"}};
    sash::Map<std::int64_t> numbers{{"z", -4}, {"a", 0}};
    std::vector<std::string> arguments{"args"};
    sash::append_argument(arguments, "");
    sash::append_elided(arguments, "");
    sash::append_elided(arguments, std::int64_t{0});
    sash::append_argument(arguments, std::int64_t{0});
    sash::append_splat(arguments, strings);
    sash::append_splat_required(arguments, numbers, [] { return "expected counts"; });
    sash::set_cell(strings, 7, "changed");
    sash::set_cell(numbers, "a", 99);
    const char expected[] = "\0"
                            "0\0"
                            "\0"
                            "a b\0"
                            "0\0"
                            "-4\0";
    require(sash::capture_pipeline({{helper, arguments}}) ==
                std::string(expected, sizeof(expected) - 1),
            "exec arguments must own snapshots, preserve empty cells and stringify integer splats");
    require(sash::capture_pipeline({{helper, {"args"}}}).empty(),
            "zero arguments must remain distinct from one empty argument");
    std::vector<std::string> self{"owned"};
    sash::append_argument(self, self.front());
    require(self == std::vector<std::string>{"owned", "owned"},
            "scalar argument construction must be safe when its source aliases the destination");
    sash::Array<std::string> binary{{0, std::string("x\0y", 3)}};
    std::vector<std::string> invalid{"args"};
    sash::append_splat(invalid, binary);
    require(invalid[1] == std::string("x\0y", 3) && sash::join(binary) == invalid[1],
            "collection and argument preparation must retain counted binary bytes");
    const auto failed = sash::try_execute(helper, invalid);
    const auto *error = std::get_if<sash::SetupError>(&failed.outcome);
    require(error != nullptr && error->code() == std::errc::invalid_argument &&
                std::string(error->what()).find("argument 2 contains NUL") != std::string::npos,
            "the existing exec boundary must reject NUL instead of truncating an argument");
}

void collection_allocation() {
    sash::Array<std::string> array{{2, "short"}, {5, std::string(2048, 'x')}};
    std::vector<std::string> arguments{"kept"};
    bool failed = false;
    {
        AllocationFailure fault(1024);
        try {
            sash::append_splat(arguments, array);
        } catch (const std::bad_alloc &) {
            failed = true;
        }
    }
    require(failed && arguments == std::vector<std::string>{"kept"} && sash::len(array) == 2,
            "failed splat preparation must not publish partial arguments or change its source");
    sash::Map<std::string> map{{std::string(2048, 'k'), "value"}};
    sash::Array<std::string> snapshot{{0, "kept"}};
    failed = false;
    {
        AllocationFailure fault(1024);
        try {
            snapshot = sash::snapshot_keys(map);
        } catch (const std::bad_alloc &) {
            failed = true;
        }
    }
    require(failed && snapshot == sash::Array<std::string>{{0, "kept"}},
            "failed key snapshots must not replace the previous destination");
    failed = false;
    {
        AllocationFailure fault(1024);
        try {
            (void)sash::cell(array, 5);
        } catch (const std::bad_alloc &) {
            failed = true;
        }
        require(sash::cell(array, 99).empty(), "a missing valid cell must not need allocation");
    }
    require(failed && sash::len(array) == 2,
            "allocation errors in a present-cell read must not become a missing-cell zero");
    const auto reported = run_child([] {
        return sash::run("collection-report", [] {
            sash::Array<std::string> array{{2, std::string(2048, 'x')}};
            std::vector<std::string> arguments;
            AllocationFailure fault(1024);
            sash::append_splat(arguments, array);
        });
    });
    require(reported.status == 2 && reported.diagnostic == "collection-report: out of memory\n",
            "collection allocation failures must reach the existing allocation-safe reporter");
}

void arithmetic_values() {
    using Integer = std::int64_t;
    using Binary = Integer (*)(Integer, Integer);
    constexpr auto minimum = std::numeric_limits<Integer>::min();
    constexpr auto maximum = std::numeric_limits<Integer>::max();
    const struct {
        Binary operation;
        Integer left;
        Integer right;
        Integer expected;
        const char *message;
    } values[] = {
        {sash::add, 41, 1, 42, "ordinary checked addition"},
        {sash::add, minimum, maximum, -1, "addition across opposite extremes"},
        {sash::add, maximum, minimum, -1, "addition with INT64_MIN on the right"},
        {sash::add, maximum, -maximum, 0, "addition may cancel at the boundary"},
        {sash::sub, minimum, minimum, 0, "subtracting INT64_MIN from itself"},
        {sash::sub, -1, minimum, maximum, "subtraction of INT64_MIN can reach INT64_MAX"},
        {sash::sub, maximum, maximum, 0, "subtracting INT64_MAX from itself"},
        {sash::sub, minimum, -1, minimum + 1, "subtraction above INT64_MIN"},
        {sash::sub, maximum, 1, maximum - 1, "subtraction below INT64_MAX"},
        {sash::mul, -7, 6, -42, "negative times positive"},
        {sash::mul, 7, -6, -42, "positive times negative"},
        {sash::mul, -7, -6, 42, "negative times negative"},
        {sash::mul, minimum, 1, minimum, "INT64_MIN times one"},
        {sash::mul, 1, minimum, minimum, "one times INT64_MIN"},
        {sash::mul, minimum, 0, 0, "INT64_MIN times zero"},
        {sash::mul, 0, minimum, 0, "zero times INT64_MIN"},
        {sash::mul, maximum / 2, 2, maximum - 1, "positive product at the overflow boundary"},
        {sash::mul, minimum / 2, 2, minimum, "negative product at the overflow boundary"},
        {sash::mul, -maximum, -1, maximum, "negative product at INT64_MAX"},
        {sash::div, -17, 5, -3, "division truncates toward zero"},
        {sash::div, 17, -5, -3, "negative-divisor division"},
        {sash::div, minimum, 1, minimum, "representable division of INT64_MIN"},
        {sash::div, minimum, minimum, 1, "division of equal negative extremes"},
        {sash::mod, -17, 5, -2, "remainder follows the dividend sign"},
        {sash::mod, 17, -5, 2, "negative divisor does not change remainder sign"},
        {sash::mod, minimum, -1, 0, "INT64_MIN modulo minus one is not a fault"},
        {sash::mod, minimum, minimum, 0, "remainder of equal negative extremes"},
        {sash::pow, 0, 0, 1, "zero exponent returns one"},
        {sash::pow, 0, 7, 0, "positive power of zero"},
        {sash::pow, 2, 10, 1024, "ordinary checked exponentiation"},
        {sash::pow, -2, 3, -8, "odd power retains a negative sign"},
        {sash::pow, -2, 63, minimum, "a negative power may reach INT64_MIN exactly"},
        {sash::pow, maximum, 1, maximum, "exponent one must not square an unused base"},
        {sash::pow, minimum, 1, minimum, "INT64_MIN to exponent one"},
        {sash::pow, 1, maximum, 1, "large exponents require a bounded power loop"},
        {sash::pow, -1, maximum, -1, "large odd exponents retain parity"},
        {sash::pow, 2, -3, 0, "negative exponents retain sash's integer result"},
        {sash::pow, 1, minimum, 0, "negative exponents are not negated or converted to unsigned"},
    };
    for (const auto &value : values) {
        try {
            require(value.operation(value.left, value.right) == value.expected, value.message);
        } catch (const sash::ArithmeticError &) {
            require(false, value.message);
        }
    }
    require(sash::neg(0) == 0 && sash::neg(-17) == 17 && sash::neg(maximum) == -maximum,
            "representable negation must preserve the signed value");

    const struct {
        Binary operation;
        Integer left;
        Integer right;
        sash::ArithmeticFault fault;
        const char *diagnostic;
        const char *message;
    } faults[] = {
        {sash::add, maximum, 1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "addition above INT64_MAX must fault"},
        {sash::add, minimum, -1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "addition below INT64_MIN must fault"},
        {sash::add, -1, minimum, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "addition of INT64_MIN must check the bound without negating it"},
        {sash::sub, minimum, 1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "subtraction below INT64_MIN must fault"},
        {sash::sub, maximum, -1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "subtraction above INT64_MAX must fault"},
        {sash::sub, 0, minimum, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "subtraction of INT64_MIN must fault without negating it first"},
        {sash::mul, maximum, 2, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "positive multiplication overflow must fault"},
        {sash::mul, minimum, 2, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "negative multiplication overflow must fault"},
        {sash::mul, minimum, -1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "INT64_MIN times minus one must fault"},
        {sash::mul, -1, minimum, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "minus one times INT64_MIN must fault"},
        {sash::div, minimum, -1, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "INT64_MIN divided by minus one must fault"},
        {sash::div, minimum, 0, sash::ArithmeticFault::DivisionByZero, "division by zero",
         "division by zero must precede any raw division"},
        {sash::mod, minimum, 0, sash::ArithmeticFault::DivisionByZero, "division by zero",
         "modulo by zero must precede any raw remainder"},
        {sash::pow, 2, 63, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "positive exponentiation overflow must fault"},
        {sash::pow, -2, 64, sash::ArithmeticFault::Overflow, "arithmetic overflow",
         "even exponentiation overflow must fault"},
    };
    for (const auto &fault : faults) {
        bool caught = false;
        try {
            (void)fault.operation(fault.left, fault.right);
        } catch (const sash::ArithmeticError &error) {
            caught =
                error.fault() == fault.fault && std::string_view(error.what()) == fault.diagnostic;
        }
        require(caught, fault.message);
    }
    bool caught = false;
    try {
        (void)sash::neg(minimum);
    } catch (const sash::ArithmeticError &error) {
        caught = error.fault() == sash::ArithmeticFault::Overflow;
    }
    require(caught, "negating INT64_MIN must fault");
}

void arithmetic_shifts() {
    using Integer = std::int64_t;
    using Binary = Integer (*)(Integer, Integer);
    constexpr auto minimum = std::numeric_limits<Integer>::min();
    constexpr auto maximum = std::numeric_limits<Integer>::max();
    const struct {
        Binary operation;
        Integer value;
        Integer count;
        Integer expected;
        const char *message;
    } values[] = {
        {sash::shl, minimum, 0, minimum, "zero left shift preserves the sign bit"},
        {sash::shl, 1, 63, minimum, "left shift can set the sign bit without overflow"},
        {sash::shl, -1, 63, minimum, "negative left operand is a bit pattern"},
        {sash::shl, maximum, 1, -2, "left shift discards overflowing value bits"},
        {sash::shl, minimum, 1, 0, "left shift can discard every set bit"},
        {sash::shl, -5, 1, -10, "negative left shift is well-defined"},
        {sash::shl, 8, 64, 0, "left shift by the width does not mask the count"},
        {sash::shl, -5, 200, 0, "wide left shift discards negative value bits"},
        {sash::shl, 8, maximum, 0, "large left shift counts remain unbounded"},
        {sash::shr, minimum, 0, minimum, "zero right shift preserves the value"},
        {sash::shr, -9, 1, -5, "signed right shift floors rather than truncates"},
        {sash::shr, minimum, 63, -1, "right shift fills the sign bit"},
        {sash::shr, maximum, 63, 0, "positive right shift does not add sign bits"},
        {sash::shr, 8, 64, 0, "wide positive right shift returns zero"},
        {sash::shr, -9, 64, -1, "wide negative right shift returns minus one"},
        {sash::shr, -1, maximum, -1, "large right shift counts saturate to the sign"},
        {sash::shr, 0, maximum, 0, "large right shift of zero remains zero"},
    };
    for (const auto &value : values) {
        require(value.operation(value.value, value.count) == value.expected, value.message);
    }
    for (Binary operation : {sash::shl, sash::shr}) {
        for (Integer count : {Integer{-1}, minimum}) {
            bool caught = false;
            try {
                (void)operation(0, count);
            } catch (const sash::ArithmeticError &error) {
                caught = error.fault() == sash::ArithmeticFault::NegativeShiftCount &&
                         std::string_view(error.what()) == "negative shift count";
            }
            require(caught, "even a zero operand must reject a negative shift count");
        }
    }
}

void arithmetic_failures() {
    constexpr auto minimum = std::numeric_limits<std::int64_t>::min();
    constexpr auto maximum = std::numeric_limits<std::int64_t>::max();
    const auto failed = run_child([&] {
        std::int64_t target = 73;
        int ends = 0;
        bool caught_as_command = false;
        bool later = false;
        const int status = sash::run(
            "arithmetic-discard",
            [&] {
                const auto f = [&]() -> std::int64_t {
                    target = sash::add(maximum, 1);
                    return target;
                };
                try {
                    (void)f();
                } catch (const sash::CommandError &) {
                    caught_as_command = true;
                }
                later = true;
            },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 2 &&
                            target == 73 && !caught_as_command && !later,
                        "arithmetic faults preserve the target and cannot become command outcomes");
            });
        require(ends == 1, "arithmetic failure must unwind into owner ERR once");
        return status;
    });
    require(failed.status == 2 && failed.diagnostic == "arithmetic-discard: arithmetic overflow\n",
            "ignoring a function result must not suppress its arithmetic failure");

    const auto divided = run_child([] {
        return sash::run("arithmetic-condition", [] {
            if (sash::div(7, 0) != 0) {
                require(false, "a division fault must not reach the condition body");
            }
        });
    });
    require(divided.status == 2 && divided.diagnostic == "arithmetic-condition: division by zero\n",
            "an arithmetic condition must report its fault instead of yielding false");
    const auto shifted = run_child([] {
        return sash::run("arithmetic-argument", [] {
            const auto f = [](std::int64_t) {
                require(false, "a failed argument must not call f");
            };
            f(sash::shr(0, -1));
        });
    });
    require(shifted.status == 2 &&
                shifted.diagnostic == "arithmetic-argument: negative shift count\n",
            "argument evaluation retains the arithmetic failure boundary");

    bool denied = false;
    try {
        const AllocationFailure fault(1);
        const std::string control(128, 'x');
        require(control.size() == 128, "allocation-fault positive control");
    } catch (const std::bad_alloc &) {
        denied = true;
    }
    require(denied, "arithmetic allocation control must actually reject an allocation");
    bool caught = false;
    {
        const AllocationFailure fault(1);
        try {
            (void)sash::neg(minimum);
        } catch (const sash::ArithmeticError &error) {
            caught = error.fault() == sash::ArithmeticFault::Overflow &&
                     std::string_view(error.what()) == "arithmetic overflow";
        }
    }
    require(caught, "an arithmetic diagnostic payload must not require a C++ allocation");

    const auto exit_fault = run_child([&] {
        bool later = false;
        int errors = 0;
        const int status = sash::run(
            "arithmetic-EXIT", [] {},
            [&](const sash::Shutdown &) {
                (void)sash::mul(maximum, 2);
                later = true;
            },
            [&](const sash::Shutdown &shutdown) {
                ++errors;
                require(!later && shutdown.reason == sash::ShutdownReason::Failure &&
                            shutdown.status == 2,
                        "a first fatal EXIT fault must enter ERR");
            });
        require(errors == 1, "a fatal EXIT fault attempts ERR once");
        return status;
    });
    require(exit_fault.status == 2 &&
                exit_fault.diagnostic == "arithmetic-EXIT: arithmetic overflow\n",
            "EXIT arithmetic faults are fatal rather than ordinary cleanup outcomes");
}

void numeric_parsing() {
    constexpr auto minimum = std::numeric_limits<std::int64_t>::min();
    constexpr auto maximum = std::numeric_limits<std::int64_t>::max();
    const std::pair<std::string_view, std::int64_t> values[] = {
        {"0", 0},
        {"-0", 0},
        {"+0", 0},
        {"08", 8},
        {"010", 10},
        {"+42", 42},
        {"-17", -17},
        {"0xff", 255},
        {"-0XFF", -255},
        {"+0o10", 8},
        {"0O377", 255},
        {"0b1010", 10},
        {"-0B1010", -10},
        {"9223372036854775807", maximum},
        {"-9223372036854775808", minimum},
        {"0x7fffffffffffffff", maximum},
        {"-0x8000000000000000", minimum},
    };
    for (const auto &value : values) {
        require(sash::parse_int(value.first) == value.second && sash::is_int(value.first),
                "strict integer parsing must preserve complete signed decimal/prefixed values");
    }
    const std::string_view invalid[] = {
        {},
        "",
        "+",
        "-",
        " 42",
        "42 ",
        "42\n",
        "42abc",
        "16#ff",
        "--1",
        "+-1",
        "0x",
        "-0o",
        "0b2",
        "0o8",
        "0x+1",
        "1.0",
        "1_000",
        "9223372036854775808",
        "-9223372036854775809",
        "0x8000000000000000",
        "184467440737095516160",
        std::string_view{"42\0tail", 7},
        std::string_view{"\xff", 1},
    };
    for (const auto text : invalid) {
        require(!sash::parse_int(text) && !sash::is_int(text),
                "strict integer parsing must reject partial, malformed and out-of-range input");
    }
    const std::string zeros = std::string(512, '0') + "8";
    require(sash::parse_int(zeros) == 8, "long leading-zero input is still decimal data");
    bool denied = false;
    try {
        const AllocationFailure fault(1);
        const std::string control(128, 'x');
        require(control.size() == 128, "integer parser allocation control");
    } catch (const std::bad_alloc &) {
        denied = true;
    }
    require(denied, "integer parser allocation control must actually deny allocation");
    {
        const AllocationFailure fault(1);
        require(sash::parse_int("-0x8000000000000000") == minimum && sash::is_int(zeros) &&
                    sash::int_or("bad", 7) == 7 &&
                    sash::int_required("0", [] { return "unused"; }) == 0,
                "integer validation and successful/default conversion must not allocate");
    }
}

void program_arguments() {
    char word[] = "two words";
    const char *input[] = {"program", word, "", "08"};
    auto snapshot = sash::argv(4, input);
    const auto slice = sash::argv(4, input, 1);
    require(sash::len(snapshot) == 4 && sash::cell(snapshot, 0) == "program" &&
                sash::len(slice) == 3 && sash::cell(slice, 0) == "two words" &&
                sash::cell(slice, 1).empty() && sash::cell(slice, 2) == "08",
            "argv snapshots include argv0 and slices reindex without dropping empty arguments");
    word[0] = 'T';
    require(sash::cell(snapshot, 1) == "two words" && sash::cell(slice, 0) == "two words" &&
                sash::arg(4, input, 1) == "Two words",
            "argv snapshots must own copies independent of their C input");
    sash::set_cell(snapshot, 0, "changed");
    require(sash::arg(4, input, 0) == "program",
            "changing a snapshot must not mutate the original program arguments");
    require(sash::arg(4, input, 2, "fallback").empty() &&
                sash::arg(4, input, 4, "fallback") == "fallback" &&
                sash::argv(4, input, 4).empty() &&
                sash::argv(4, input, std::numeric_limits<std::int64_t>::max()).empty() &&
                sash::argv(0, nullptr).empty(),
            "argument defaults test presence and oversized slices are empty");
    const auto empty = sash::lookup_arg(4, input, 2);
    require(empty && empty->empty() && !sash::lookup_arg(4, input, 4) &&
                sash::lookup_arg(4, input, 1) == "Two words",
            "source argument lookup distinguishes absence from present empty input");
    bool invalid_index = false;
    try {
        (void)sash::lookup_arg(4, input, -1);
    } catch (const sash::CommandError &error) {
        invalid_index = error.status() == 1;
    }
    require(invalid_index, "a negative source argument index is not lookup absence");
    bool caught = false;
    try {
        (void)sash::arg(4, input, 4);
    } catch (const sash::SetupError &error) {
        caught = error.code() == std::errc::result_out_of_range;
    }
    require(caught, "a missing required argument must not silently yield empty text");
    const std::function<void()> invalid[] = {
        [&] { (void)sash::argv(4, input, -1); },
        [&] { (void)sash::arg(4, input, -1, "fallback"); },
        [] { (void)sash::argv(-1, nullptr); },
        [] { (void)sash::arg(1, nullptr, 0, "fallback"); },
    };
    for (const auto &operation : invalid) {
        caught = false;
        try {
            operation();
        } catch (const sash::SetupError &error) {
            caught = error.code() == std::errc::invalid_argument;
        }
        require(caught, "invalid argument metadata and negative indices must fail explicitly");
    }
    const char *broken[] = {"program", nullptr};
    sash::Array<std::string> target{{9, "kept"}};
    caught = false;
    try {
        target = sash::argv(2, broken);
    } catch (const sash::SetupError &) {
        caught = true;
    }
    require(caught && target == sash::Array<std::string>{{9, "kept"}},
            "a malformed argv snapshot must not publish partial replacement");
    const std::string long_word(256, 'x');
    const char *large[] = {"program", long_word.c_str()};
    caught = false;
    try {
        const AllocationFailure fault(128);
        target = sash::argv(2, large);
    } catch (const std::bad_alloc &) {
        caught = true;
    }
    require(caught && target == sash::Array<std::string>{{9, "kept"}},
            "an argv allocation failure must preserve the destination after partial construction");
}

void collection_slices() {
    const auto maximum = std::numeric_limits<std::int64_t>::max();
    const sash::Array<std::int64_t> input{{4, 10}, {19, 20}, {maximum, 30}};
    require(sash::slice(input, 1, maximum) == sash::Array<std::int64_t>{{0, 20}, {1, 30}} &&
                sash::slice(input, maximum).empty() && sash::slice(input, 0, 0).empty(),
            "slices use present-entry positions and do not overflow wide bounds");
    for (const auto bounds : {std::pair{-1, 2}, std::pair{0, -1}}) {
        bool caught = false;
        try {
            (void)sash::slice(input, bounds.first, bounds.second);
        } catch (const sash::CommandError &error) {
            caught = error.status() == 1;
        }
        require(caught, "negative slice bounds are errors, not empty results");
    }
    const sash::Array<std::string> strings{{2, "first"}, {8, std::string(256, 'x')}};
    sash::Array<std::string> target{{9, "kept"}};
    bool caught = false;
    try {
        const AllocationFailure fault(128);
        target = sash::slice(strings, 0);
    } catch (const std::bad_alloc &) {
        caught = true;
    }
    require(caught && target == sash::Array<std::string>{{9, "kept"}},
            "a slice allocation failure does not publish an incomplete snapshot");
}

void environment_values() {
    const auto child = run_child([] {
        constexpr const char *key = "SASH_CPP_INPUT_TEST";
        require(::unsetenv(key) == 0, "unset input fixture environment");
        require(sash::run("missing-environment",
                          [&] {
                              require(!sash::getenv(key),
                                      "an absent environment name has no value");
                          }) == 0,
                "an absent environment lookup is a result, not an automatic abort");
        require(::setenv(key, "", 1) == 0, "set empty input fixture environment");
        const auto empty = sash::getenv(key);
        const auto source_empty = sash::lookup_env(key);
        require(empty && empty->empty() && source_empty && source_empty->empty(),
                "a present empty environment value is a successful lookup");
        const std::string value = std::string("two words:") + char(0xff);
        require(::setenv(key, value.c_str(), 1) == 0, "set counted input fixture environment");
        const std::string extended_key = std::string(key) + ".unused";
        const auto copy = sash::getenv(std::string_view(extended_key).substr(0, std::strlen(key)));
        const auto source_copy =
            sash::lookup_env(std::string_view(extended_key).substr(0, std::strlen(key)));
        require(copy && *copy == value && source_copy && *source_copy == value,
                "getenv must honor the counted key and copy exact value bytes");
        require(::setenv(key, "changed", 1) == 0 && copy && *copy == value && source_copy &&
                    *source_copy == value,
                "environment values must remain owned after the host environment changes");
        bool caught = false;
        const std::string binary_key = std::string(key) + std::string("\0tail", 5);
        try {
            (void)sash::getenv(binary_key);
        } catch (const sash::SetupError &error) {
            caught = error.code() == std::errc::invalid_argument;
        }
        require(caught, "getenv must reject a NUL key rather than look up its truncated prefix");
        require(!sash::lookup_env(binary_key),
                "counted source lookup must not truncate an embedded NUL to a present key");
        const std::string large(256, 'v');
        require(::setenv(key, large.c_str(), 1) == 0, "set allocating environment value");
        for (const auto lookup : {sash::getenv, sash::lookup_env}) {
            caught = false;
            try {
                const AllocationFailure fault(128);
                (void)lookup(key);
            } catch (const std::bad_alloc &) {
                caught = true;
            }
            require(caught, "an environment allocation failure must not become a missing lookup");
        }
        return 0;
    });
    if (child.status != 0 || !child.diagnostic.empty()) {
        throw std::runtime_error("environment fixture child exited " +
                                 std::to_string(child.status) + ": " + child.diagnostic);
    }
}

void filesystem_queries() {
    RedirectFiles files;
    files.put("first", "a");
    files.put("second", "b");
    const auto first = files.path("first");
    const auto second = files.path("second");
    const timespec first_times[] = {{1600000000, 900}, {1600000000, 200}};
    const timespec second_times[] = {{1600000001, 0}, {1600000000, 100}};
    require(::utimensat(AT_FDCWD, first.c_str(), first_times, 0) == 0 &&
                ::utimensat(AT_FDCWD, second.c_str(), second_times, 0) == 0,
            "set precise file predicate timestamps");
    require(sash::file_newer(first, second) && !sash::file_newer(second, first) &&
                !sash::file_newer(first, first),
            "file comparisons distinguish nanoseconds and equal timestamps");
    require(sash::file_test(sash::FileTest::ModifiedSinceRead, first) &&
                !sash::file_test(sash::FileTest::ModifiedSinceRead, second),
            "modified-since-read uses inclusive whole seconds, unlike newer-than");
    const auto missing = files.path("missing");
    const auto nul = first + std::string("\0ignored", 8);
    require(sash::file_newer(first, missing) && sash::file_newer(first, "") &&
                !sash::file_newer(missing, first) && !sash::file_newer(missing, missing) &&
                !sash::file_newer(first, nul) && !sash::file_newer(nul, missing) &&
                !sash::file_same(first, nul),
            "NUL guards precede missing-file and same-inode decisions");
}

void filesystem_paths() {
    RedirectFiles files;
    const auto root = std::filesystem::canonical(files.path("")).string();
    const auto child = run_child([&] {
        const auto long_path = root + "/" + std::string(180, 'a') + "/" + std::string(180, 'b');
        require(std::filesystem::create_directories(long_path), "create long cwd fixture");
        require(sash::try_chdir(long_path).success() && sash::getcwd() == long_path,
                "getcwd grows beyond its initial buffer");
        const auto found = sash::try_getcwd();
        require(found.result.success() && found.path == long_path,
                "try_getcwd publishes the grown cwd text");
        const auto unchanged = sash::getcwd();
        const auto nul = root + std::string("\0ignored", 8);
        require(!sash::try_chdir(nul).success() && sash::getcwd() == unchanged,
                "a rejected cd does not use a truncated path or change cwd");
        require(std::filesystem::create_directories(root + "/target/deep"),
                "create symlink parent fixture");
        require(::symlink("target/deep", (root + "/alias").c_str()) == 0,
                "create symlink parent spelling");
        const auto mask = ::umask(0);
        const auto directory = sash::try_mkdtemp(root + "/alias/..");
        ::umask(mask);
        struct stat info{};
        require(directory.result.success() && directory.path.find(root + "/alias/../sash.") == 0 &&
                    std::filesystem::canonical(directory.path).parent_path() == root + "/target" &&
                    ::stat(directory.path.c_str(), &info) == 0 && (info.st_mode & 0777) == 0700,
                "mkdtemp preserves kernel symlink resolution and creates owner-only directories");
        const auto failed = sash::try_mkdtemp(nul);
        require(!failed.result.success() && failed.path.empty(),
                "a failed directory creation has no published pathname");
        bool caught = false;
        try {
            const AllocationFailure fault(128);
            (void)sash::try_mkdtemp(long_path);
        } catch (const std::bad_alloc &) {
            caught = true;
        }
        require(caught && std::filesystem::is_empty(long_path),
                "directory path allocation fails before creating a directory");
        require(std::filesystem::remove(long_path), "remove the current directory fixture");
        caught = false;
        try {
            (void)sash::getcwd();
        } catch (const sash::SetupError &error) {
            caught = error.code() == std::errc::no_such_file_or_directory;
        }
        const auto relative = sash::try_mkdtemp(".");
        const auto absolute = sash::try_mkdtemp(root);
        const auto missing = sash::try_getcwd();
        require(missing.path.empty() && missing.result.status == 1 &&
                    missing.result.diagnostic.rfind("getcwd: ", 0) == 0,
                "a removed cwd is a failed lookup with no published text");
        require(caught && !relative.result.success() && relative.path.empty() &&
                    absolute.result.success(),
                "relative creation requires cwd, while an absolute parent does not");
        return 0;
    });
    require(child.status == 0 && child.diagnostic.empty(),
            ("filesystem path fixture: " + child.diagnostic).c_str());
}

void directory_values() {
    RedirectFiles files;
    files.put("b.txt", "");
    files.put("a.txt", "");
    files.put(".hidden", "");
    const auto root = std::filesystem::canonical(files.path("")).string();
    require(std::filesystem::create_directory(root + "/folder.txt"), "create selectable directory");
    const auto glob = sash::try_glob(
        {root + "/*.txt", root + "/a.txt", root + "/.h*", root + "/absent", root + "/."});
    require(glob.result.success() &&
                glob.values == sash::Array<std::string>{{0, root + "/a.txt"},
                                                        {1, root + "/b.txt"},
                                                        {2, root + "/folder.txt"},
                                                        {3, root + "/a.txt"},
                                                        {4, root + "/.hidden"}},
            "glob sorts each batch, retains duplicates, and excludes dot entries");
    const auto regex = sash::try_rglob(root, {"^a", "txt$", "^\\."});
    require(regex.result.success() &&
                regex.values == sash::Array<std::string>{{0, root + "/a.txt"},
                                                         {1, root + "/a.txt"},
                                                         {2, root + "/b.txt"},
                                                         {3, root + "/folder.txt"},
                                                         {4, root + "/.hidden"}},
            "rglob sorts each pattern's batch, retaining overlap and hidden files");
    const auto failed = sash::try_glob({root + "/*.txt", root + "/missing/*"});
    require(!failed.result.success() && failed.values.empty(),
            "a later pattern failure publishes none of the earlier batch");
    for (const auto &pattern :
         {root + "/**", root + "/f*/*.txt", root + std::string("\0ignored", 8)}) {
        const auto invalid = sash::try_glob({pattern});
        require(!invalid.result.success() && invalid.values.empty(),
                "computed glob syntax and NUL errors are not empty success");
    }
    const auto no_globs = sash::try_glob({});
    const auto no_regexes = sash::try_rglob("", {});
    require(no_globs.result.success() && no_globs.values.empty() && no_regexes.result.success() &&
                no_regexes.values.empty(),
            "empty pattern lists perform no directory selection");
    bool invalid_regex = false;
    try {
        (void)sash::try_rglob(root, {"["});
    } catch (const sash::CommandError &error) {
        invalid_regex = error.status() == 2 && std::string_view(error.what()).find("regex: ") == 0;
    }
    require(invalid_regex, "invalid dynamic regexes retain the target engine's failure");
}

void directory_paths() {
    RedirectFiles files;
    files.put("outside", "");
    const auto root = std::filesystem::canonical(files.path("")).string();
    require(std::filesystem::create_directories(root + "/target/deep"),
            "create directory selection symlink fixture");
    files.put("target/only", "");
    require(::symlink("target/deep", (root + "/alias").c_str()) == 0,
            "create directory selection symlink");
    const auto linked = sash::try_glob({root + "/alias/../on*"});
    require(linked.result.success() &&
                linked.values == sash::Array<std::string>{{0, root + "/only"}},
            "open original symlink spelling before lexically normalizing output paths");
    for (const auto &directory : {std::string{}, root + std::string("\0ignored", 8)}) {
        const auto invalid = sash::try_rglob(directory, {"."});
        require(!invalid.result.success() && invalid.values.empty(),
                "empty and NUL directory names cannot name another directory");
    }
    const auto child = run_child([&] {
        require(sash::try_chdir(root).success(), "enter relative selector fixture");
        const auto relative = sash::try_glob({"./target/../out*"});
        require(relative.result.success() &&
                    relative.values == sash::Array<std::string>{{0, root + "/outside"}},
                "relative selector paths use actual cwd and lexical normalization");
        require(sash::try_chdir(root + "/target/deep").success() &&
                    std::filesystem::remove(root + "/target/deep"),
                "remove the current directory for selector failure");
        const auto missing_cwd = sash::try_glob({"*"});
        const auto absolute = sash::try_rglob(root, {"^outside$"});
        require(!missing_cwd.result.success() && missing_cwd.values.empty() &&
                    absolute.result.success() &&
                    absolute.values == sash::Array<std::string>{{0, root + "/outside"}},
                "deleted cwd fails relative selection without blocking absolute paths");
        return 0;
    });
    require(child.status == 0 && child.diagnostic.empty(),
            ("directory path fixture: " + child.diagnostic).c_str());
}

void directory_resources() {
    RedirectFiles files;
    files.put(std::string(200, 'x'), "");
    const auto root = std::filesystem::canonical(files.path("")).string();
    const std::vector<std::string> patterns{root + "/*"};
    const auto child = run_child([&] {
        prepare_fd_limit_fixture();
        const int status = sash::run("./directory-resources", {3, 4, 5, 6, 7, 8, 9}, [&] {
            struct rlimit original{};
            require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get selector fd limit");
            auto limit = original;
            limit.rlim_cur = std::min(limit.rlim_cur, rlim_t{24});
            require(::setrlimit(RLIMIT_NOFILE, &limit) == 0, "limit selector descriptors");
            for (int attempt = 0; attempt < 32; ++attempt) {
                require(sash::try_glob(patterns).values.size() == 1,
                        "successful selection releases its directory");
                bool allocation_failed = false;
                try {
                    const AllocationFailure fault(128);
                    (void)sash::try_glob(patterns);
                } catch (const std::bad_alloc &) {
                    allocation_failed = true;
                }
                require(allocation_failed, "directory collection allocation failure propagates");
                const auto missing = sash::try_glob({root + "/missing/*"});
                require(!missing.result.success() && missing.values.empty(),
                        "recoverable selection failure releases its directory");
                for (int fd = 3; fd <= 9; ++fd) {
                    require(::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                            "selectors do not retain source-reserved descriptors");
                }
            }
            limit.rlim_cur = 0;
            require(::setrlimit(RLIMIT_NOFILE, &limit) == 0, "exhaust selector descriptors");
            bool exhausted = false;
            try {
                (void)sash::try_glob(patterns);
            } catch (const sash::SetupError &error) {
                exhausted = error.code().value() == EMFILE;
            }
            require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore selector descriptors");
            require(exhausted, "directory descriptor exhaustion is not a recoverable empty batch");
        });
        require(status == 0, "selector resource body completes");
        return 0;
    });
    require(child.status == 0 && child.diagnostic.empty(),
            ("directory resource fixture: " + child.diagnostic).c_str());
}

int directory_fault_probe(const std::string &root) {
    return sash::run("./directory-probe", {3, 4, 5, 6, 7, 8, 9}, [&] {
        require(::chdir(root.c_str()) == 0, "enter selector probe directory");
        const char ready[] = "__DIRECTORY_READY__\n";
        require(::write(2, ready, sizeof(ready) - 1) == sizeof(ready) - 1,
                "write directory probe marker");
        const auto selected = sash::try_glob({"first/*", "second/*"});
        if (selected.result.success()) {
            require(selected.values ==
                        sash::Array<std::string>{{0, root + "/first/a"}, {1, root + "/second/b"}},
                    "complete selector probe values");
            require(::write(1, "ok\n", 3) == 3, "write selector success");
        } else {
            require(selected.result.status == 1 && selected.values.empty(),
                    "failed selection publishes no partial batch");
            require(::write(1, "failed\n", 7) == 7, "write selector failure");
        }
        for (int fd = 3; fd <= 9; ++fd) {
            require(::fcntl(fd, F_GETFD) == -1 && errno == EBADF,
                    "selector leaves reserved descriptors closed");
        }
        const char finished[] = "__DIRECTORY_FINISHED__\n";
        require(::write(2, finished, sizeof(finished) - 1) == sizeof(finished) - 1,
                "write directory completion marker");
    });
}

void numeric_dispositions() {
    const std::string partial = "12tail";
    require(sash::default_value(partial, [] { return "unused"; }) == partial &&
                sash::int_or(partial, 9) == 9 && sash::int_or("0", 9) == 0,
            "numeric defaults trigger on invalid text, not nonempty text or valid zero");
    sash::Array<std::string> strings{{0, "08"}, {2, "bad"}, {5, ""}};
    sash::Map<std::string> map{{"zero", "0"}, {"large", "9223372036854775808"}};
    require(sash::int_or(sash::cell(strings, 0), 3) == 8 &&
                sash::int_or(sash::cell(strings, 2), 11) == 11 &&
                sash::int_or(sash::cell(strings, 5), 13) == 13 &&
                sash::int_or(sash::cell(strings, 99), 17) == 17 &&
                sash::int_or(sash::cell(map, "large"), 19) == 19 &&
                sash::int_required(sash::cell(map, "zero"), [] { return "unused"; }) == 0 &&
                sash::len(strings) == 3 && sash::len(map) == 2,
            "scalar and array/map cell conversions must share strict value semantics");
    int messages = 0;
    const auto message = [&] {
        ++messages;
        return "not an integer";
    };
    require(sash::int_required("0", message) == 0 &&
                sash::int_required("-0x8000000000000000", message) ==
                    std::numeric_limits<std::int64_t>::min() &&
                messages == 0,
            "valid required conversions must not evaluate their message");
    for (std::string_view text : {"", "42tail", "9223372036854775808"}) {
        bool caught = false;
        try {
            (void)sash::int_required(text, message);
        } catch (const sash::CommandError &error) {
            caught = error.status() == 2 &&
                     std::string_view(error.what()) == "required value: not an integer";
        }
        require(
            caught,
            "invalid and out-of-range conversion must use the requirement, not ArithmeticError");
    }
    require(messages == 3, "each failed conversion must evaluate its requirement exactly once");
    const auto failed = run_child([] {
        std::int64_t target = 73;
        int ends = 0;
        const int status = sash::run(
            "numeric-input",
            [&] { target = sash::int_required("9223372036854775808", [] { return "bad count"; }); },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                ++ends;
                require(target == 73 && shutdown.reason == sash::ShutdownReason::Failure &&
                            shutdown.status == 2,
                        "failed numeric conversion must preserve assignment and unwind into ERR");
            });
        require(ends == 1, "a conversion requirement must enter owner ERR once");
        return status;
    });
    require(failed.status == 2 && failed.diagnostic == "numeric-input: required value: bad count\n",
            "out-of-range input must report its requested message, not arithmetic overflow");
    bool handled = false;
    require(sash::run(
                "numeric-ERR", [] { sash::fail_program(1); }, nullptr,
                [&](const sash::Shutdown &) {
                    try {
                        (void)sash::int_required("bad", [] { return "explicit"; });
                    } catch (const sash::CommandError &) {
                        handled = true;
                    }
                }) == 1 &&
                handled,
            "ERR can explicitly handle a numeric conversion requirement");
    bool escaped = false;
    try {
        (void)sash::run(
            "invalid-host-numeric-ERR", [] { sash::fail_program(1); }, nullptr,
            [](const sash::Shutdown &) {
                (void)sash::int_required("bad", [] { return "explicit"; });
            });
    } catch (const sash::CommandError &error) {
        escaped = std::string_view(error.what()) == "required value: explicit";
    }
    require(escaped, "invalid unhandled host ERR conversion must not get automatic handling");
}

void byte_substrings() {
    constexpr auto minimum = std::numeric_limits<std::int64_t>::min();
    constexpr auto maximum = std::numeric_limits<std::int64_t>::max();
    struct Slice {
        std::int64_t offset;
        std::optional<std::int64_t> length;
        std::string_view expected;
    };
    const Slice slices[] = {
        {0, std::nullopt, "abcdef"},
        {2, std::nullopt, "cdef"},
        {-2, std::nullopt, "ef"},
        {-99, std::nullopt, "abcdef"},
        {99, std::nullopt, ""},
        {minimum, std::nullopt, "abcdef"},
        {maximum, std::nullopt, ""},
        {2, 2, "cd"},
        {2, 0, ""},
        {2, -1, "cde"},
        {2, -99, ""},
        {-4, -1, "cde"},
        {-4, maximum, "cdef"},
        {0, minimum, ""},
        {minimum, 2, "ab"},
    };
    for (const auto &slice : slices) {
        require(sash::substring("abcdef", slice.offset, slice.length) == slice.expected,
                "byte slices must clamp signed bounds and distinguish omitted from zero length");
    }
    require(sash::strlen({}) == 0 && sash::substring({}, 0).empty() &&
                sash::substring({}, minimum, maximum).empty(),
            "default-empty views must support byte length and slicing");
    const std::string binary("A\0b\xff"
                             "D",
                             5);
    require(sash::strlen(binary) == 5 && sash::substring(binary, 1, 3) == std::string("\0b\xff", 3),
            "byte length and slices must preserve interior NUL and high bytes");
    const std::string utf8("caf\xc3\xa9", 5);
    require(sash::strlen(utf8) == 5 && sash::substring(utf8, 3, 1) == std::string("\xc3", 1),
            "string offsets and lengths count bytes, not Unicode characters");
    std::string source = "prefix:value:suffix";
    const auto copy = sash::substring(std::string_view(source).substr(7, 5), 1, 3);
    source[8] = 'X';
    require(copy == "alu", "a counted partial slice must own its bytes independently");
    source = sash::substring(source, 7, 5);
    require(source == "vXlue", "slice assignment must remain safe when the source is its target");
    sash::Array<std::string> array{{0, "Ab Cd"}};
    sash::Map<std::string> map{{"word", "Ab Cd"}};
    require(sash::strlen(sash::cell(array, 0)) == 5 &&
                sash::substring(sash::cell(map, "word"), 1, 3) == "b C" &&
                sash::substring(sash::cell(array, 99), 0).empty() && sash::len(array) == 1 &&
                sash::len(map) == 1,
            "scalar and missing/present string cells must share non-inserting byte operations");
}

void ascii_text() {
    const std::string mixed("aZ\0mIX\xc3\xa9\xff", 9);
    require(sash::toupper(mixed) == std::string("AZ\0MIX\xc3\xa9\xff", 9) &&
                sash::tolower(mixed) == std::string("az\0mix\xc3\xa9\xff", 9),
            "case conversion must map ASCII only and preserve counted NUL/UTF-8/high bytes");
    require(sash::toupper("@AZ[`az{") == "@AZ[`AZ{" && sash::tolower("@AZ[`az{") == "@az[`az{" &&
                sash::toupper({}).empty() && sash::tolower({}).empty(),
            "ASCII case bounds must leave neighboring punctuation and empty values unchanged");
    std::string source = "MiXeD";
    const auto upper = sash::toupper(source);
    source = sash::tolower(source);
    require(upper == "MIXED" && source == "mixed",
            "case results must own their bytes and permit source-target aliasing");
    sash::Array<std::string> array{{2, "MiXeD"}};
    sash::Map<std::string> map{{"word", "MiXeD"}};
    require(sash::toupper(sash::cell(array, 2)) == "MIXED" &&
                sash::tolower(sash::cell(map, "word")) == "mixed" &&
                sash::toupper(sash::cell(map, "missing")).empty() && sash::len(map) == 1,
            "case conversion must share scalar and non-inserting string-cell semantics");
    const std::string large(256, 'q');
    const std::function<std::string()> operations[] = {
        [&] { return sash::substring(large, 2, 200); },
        [&] { return sash::toupper(large); },
        [&] { return sash::tolower(large); },
    };
    for (const auto &operation : operations) {
        std::string target = "kept";
        bool caught = false;
        try {
            const AllocationFailure fault(128);
            target = operation();
        } catch (const std::bad_alloc &) {
            caught = true;
        }
        require(
            caught && target == "kept",
            "slice/case allocation failure must escape without publishing an empty replacement");
    }
}

void text_predicates() {
    require(sash::is_print("!Hello~") && sash::is_graph("!Hello~") && sash::is_print("two words") &&
                !sash::is_graph("two words") && sash::is_print(" ") && !sash::is_graph(" "),
            "ASCII print includes space while graph excludes it, with inclusive endpoints");
    const std::string_view rejected[] = {
        {}, "", "\t", "\n", "\x1f", "\x7f", "\x80", "\xc3\xa9", std::string_view("ok\0end", 6),
    };
    for (const auto text : rejected) {
        require(!sash::is_print(text) && !sash::is_graph(text),
                "ASCII shape tests require nonempty input and reject controls/NUL/high bytes");
    }
    sash::Array<std::string> array{{0, "two words"}};
    sash::Map<std::string> map{{"word", "Hello"}};
    require(sash::is_print(sash::cell(array, 0)) && !sash::is_graph(sash::cell(array, 0)) &&
                sash::is_graph(sash::cell(map, "word")) &&
                !sash::is_print(sash::cell(map, "missing")) && sash::len(map) == 1,
            "ASCII predicates must share scalar and non-inserting string-cell semantics");
    bool denied = false;
    try {
        const AllocationFailure fault(1);
        const std::string control(128, 'x');
        require(control.size() == 128, "text allocation control");
    } catch (const std::bad_alloc &) {
        denied = true;
    }
    require(denied, "text allocation control must actually deny allocation");
    {
        const AllocationFailure fault(1);
        require(sash::strlen("Hello") == 5 && sash::is_print("Hello world") &&
                    sash::is_graph("Hello") && !sash::is_print(""),
                "byte length and ASCII predicates must not allocate");
    }
}

void regex_values() {
    const auto assignment = sash::compile_regex("[a-z]+=[0-9]+");
    std::string subject = "prefix x=42 suffix";
    require(sash::match(subject, assignment) && !sash::match("unassigned", assignment),
            "regex match must search rather than require the entire subject");
    const auto owned = sash::match_text(subject, assignment);
    subject.assign("changed");
    require(owned == "x=42" && sash::match_text("unassigned", assignment).empty(),
            "whole-match extraction owns its bytes and returns empty on a normal miss");
    const auto empty = sash::compile_regex("");
    require(sash::match({}, empty) && sash::match("abc", empty) &&
                sash::match_text({}, empty).empty(),
            "an empty match is success even though its whole-match value is empty");
    const std::string outside = "x=42 outside";
    const std::string_view prefix(outside.data(), 4);
    require(sash::match_text(prefix, assignment) == "x=42" &&
                !sash::match(prefix, sash::compile_regex("outside")),
            "regex subjects use counted ranges, not trailing bytes of partial views");
    const std::string binary("a\0b\xff", 4);
    const auto through_nul = sash::compile_regex("a(.)b");
    require(sash::match(binary, through_nul) &&
                sash::match_text(binary, through_nul) == std::string("a\0b", 3) &&
                sash::match(binary, sash::compile_regex("b")) &&
                sash::match_text(binary, sash::compile_regex(std::string_view("\xff", 1))) ==
                    std::string("\xff", 1),
            "regex search and extraction must inspect counted NUL and high bytes");
    require(sash::match(binary, sash::compile_regex(R"(a\x00b)")),
            "an escaped NUL pattern must match the counted NUL in its subject");
    sash::Array<std::string> array{{0, "x=42"}};
    sash::Map<std::string> map{{"text", "x=42"}};
    require(sash::match(sash::cell(array, 0), assignment) &&
                sash::match_text(sash::cell(map, "text"), assignment) == "x=42" &&
                !sash::match(sash::cell(map, "missing"), assignment) && sash::len(map) == 1,
            "regex value helpers share scalar and non-inserting string-cell behavior");
}

void regex_captures() {
    const auto assignment = sash::compile_regex("([a-z]+)=([0-9]+)");
    sash::Array<std::string> captures{{99, "stale"}};
    require(sash::match("prefix x=42 suffix", assignment, captures) &&
                captures == sash::Array<std::string>{{0, "x=42"}, {1, "x"}, {2, "42"}},
            "single captures must replace the target with dense whole-plus-group values");
    require(!sash::match("unassigned", assignment, captures) && captures.empty(),
            "a normal single-match miss clears the previous target");
    require(sash::match({}, sash::compile_regex("(a)?(b*)"), captures) &&
                captures == sash::Array<std::string>{{0, ""}, {1, ""}, {2, ""}},
            "unmatched and participating-empty groups occupy their own empty capture cells");
    require(sash::match({}, sash::compile_regex(""), captures) &&
                captures == sash::Array<std::string>{{0, ""}},
            "a group-free empty single match stores one empty whole match");
    const auto many = sash::compile_regex("(.)(.)(.)(.)(.)(.)(.)(.)(.)(.)(.)(.)");
    require(sash::match("abcdefghijkl", many, captures) && sash::len(captures) == 13 &&
                sash::cell(captures, 0) == "abcdefghijkl" && sash::cell(captures, 12) == "l",
            "single extraction must retain every group, including groups beyond nine");
    captures = {{99, "x=42"}};
    const std::string_view borrowed = captures.at(99);
    require(sash::match(borrowed, assignment, captures) &&
                captures == sash::Array<std::string>{{0, "x=42"}, {1, "x"}, {2, "42"}},
            "single extraction must finish reading a target-borrowed subject before replacement");
    std::string binary("a\0b", 3);
    require(sash::match(binary, sash::compile_regex("a(.)b"), captures), "binary capture setup");
    binary[1] = 'X';
    require(sash::cell(captures, 0) == std::string("a\0b", 3) &&
                sash::cell(captures, 1) == std::string("\0", 1),
            "capture cells must own interior NUL independently of the original subject");
}

void regex_repeated() {
    sash::Array<std::string> captures{{99, "stale"}};
    const auto assignments = sash::compile_regex("([a-z]+)=([^;]*)");
    require(
        sash::matchall("a=1;b=;c=3", assignments, captures) &&
            captures ==
                sash::Array<std::string>{{0, "a"}, {1, "1"}, {2, "b"}, {3, ""}, {4, "c"}, {5, "3"}},
        "repeated extraction flattens groups only and retains empty values");
    require(sash::matchall("one two", sash::compile_regex("[a-z]+"), captures) &&
                captures == sash::Array<std::string>{{0, "one"}, {1, "two"}},
            "group-free repeated extraction stores each whole match");
    require(sash::matchall("ab", sash::compile_regex("(a)|(b)"), captures) &&
                captures == sash::Array<std::string>{{0, "a"}, {1, ""}, {2, ""}, {3, "b"}},
            "repeated alternatives retain nonparticipating group positions");
    require(sash::matchall("ab", sash::compile_regex("^"), captures) &&
                captures == sash::Array<std::string>{{0, ""}},
            "standard iteration preserves the original beginning rather than reanchoring suffixes");
    require(
        sash::matchall("a", sash::compile_regex("(|a)"), captures) &&
            captures == sash::Array<std::string>{{0, ""}, {1, "a"}, {2, ""}},
        "standard iteration retries a nonempty match at the same position after an empty match");
    require(sash::matchall("ab", sash::compile_regex(""), captures) &&
                captures == sash::Array<std::string>{{0, ""}, {1, ""}, {2, ""}} &&
                sash::matchall({}, sash::compile_regex(""), captures) &&
                captures == sash::Array<std::string>{{0, ""}},
            "empty-pattern iteration advances and includes the final boundary once");
    require(sash::matchall("ab", sash::compile_regex("$"), captures) &&
                captures == sash::Array<std::string>{{0, ""}},
            "end-anchor iteration terminates after the final empty match");
    require(!sash::matchall("ab", sash::compile_regex("z"), captures) && captures.empty(),
            "a normal repeated-match miss clears the previous target");
    const std::string binary("a\0b", 3);
    require(sash::matchall(binary, sash::compile_regex("."), captures) &&
                captures == sash::Array<std::string>{{0, "a"}, {1, std::string("\0", 1)}, {2, "b"}},
            "standard repeated matching includes and continues past interior NUL");
    captures = {{99, "a=1;b=2"}};
    const std::string_view borrowed = captures.at(99);
    require(sash::matchall(borrowed, assignments, captures) &&
                captures == sash::Array<std::string>{{0, "a"}, {1, "1"}, {2, "b"}, {3, "2"}},
            "repeated extraction owns every value before replacing a borrowed input target");
}

void regex_publication() {
    const std::string_view nul_patterns[] = {
        std::string_view("\0", 1),
        std::string_view("a\0b", 3),
        std::string_view("[\0]", 3),
    };
    for (const auto pattern : nul_patterns) {
        bool rejected = false;
        try {
            (void)sash::compile_regex(pattern);
        } catch (const sash::CommandError &error) {
            rejected = error.status() == 2 && std::string_view(error.what()) ==
                                                  R"(regex: literal NUL in pattern; use \x00)";
        }
        require(rejected,
                "literal NUL patterns must fail explicitly rather than compile incorrectly");
    }
    bool invalid = false;
    try {
        (void)sash::compile_regex("[");
    } catch (const sash::CommandError &error) {
        invalid = error.status() == 2 && std::string_view(error.what()).substr(0, 7) == "regex: ";
    }
    require(invalid, "invalid regex is a catchable status-2 error, not a normal non-match");
    const auto word = sash::compile_regex("([a-z]+)");
    const std::string large(1024, 'x');
    const std::string multiple = "tiny " + large;
    const auto copy_size = large.capacity() + 1;
    {
        const AllocationFailure fault(copy_size, AllocationFailureMode::Exact);
        require(sash::match(large, word),
                "allocation control must permit regex searching before denying owned copies");
        std::size_t count = 0;
        std::size_t bytes = 0;
        const std::regex_iterator<const char *> end;
        for (std::regex_iterator<const char *> it(multiple.data(),
                                                  multiple.data() + multiple.size(), word);
             it != end; ++it) {
            ++count;
            bytes += static_cast<std::size_t>(it->length());
        }
        require(count == 2 && bytes == multiple.size() - 1,
                "allocation control must permit every repeated search before denying owned copies");
    }
    bool copy_failed = false;
    try {
        const AllocationFailure fault(copy_size, AllocationFailureMode::Exact);
        (void)sash::match_text(large, word);
    } catch (const std::bad_alloc &) {
        copy_failed = true;
    }
    require(copy_failed, "owned whole-match allocation must fail visibly under the copy fault");
    const sash::Array<std::string> original{{99, "kept"}};
    sash::Array<std::string> target = original;
    bool single_failed = false;
    try {
        const AllocationFailure fault(copy_size, AllocationFailureMode::Exact);
        (void)sash::match(large, word, target);
    } catch (const std::bad_alloc &) {
        single_failed = true;
    }
    require(single_failed && target == original,
            "single capture allocation failure preserves the previous target");
    bool repeated_failed = false;
    try {
        const AllocationFailure fault(copy_size, AllocationFailureMode::Exact);
        (void)sash::matchall(multiple, word, target);
    } catch (const std::bad_alloc &) {
        repeated_failed = true;
    }
    require(repeated_failed && target == original,
            "later repeated capture allocation failure publishes no partial replacement");
    bool search_failed = false;
    try {
        const AllocationFailure fault(1);
        (void)sash::matchall("tiny", word, target);
    } catch (const std::bad_alloc &) {
        search_failed = true;
    }
    require(search_failed && target == original,
            "regex search allocation failure escapes instead of becoming false or clearing output");
}

void replacement_values() {
    const auto assignment = sash::compile_regex("([a-z])=([0-9])");
    std::string subject = "pre a=1;b=2 end";
    require(
        sash::sub(subject, assignment, "$2:$1") == "pre 1:a;b=2 end" &&
            sash::gsub(subject, assignment, "$2:$1") == "pre 1:a;2:b end",
        "sub replaces only the first match while gsub replaces all and preserves surrounding text");
    const auto unchanged = sash::gsub(subject, sash::compile_regex("NONE"), "unused");
    const auto owned = sash::sub(subject, assignment, "$2:$1");
    subject.assign("changed");
    require(unchanged == "pre a=1;b=2 end" && owned == "pre 1:a;b=2 end",
            "replacement and normal-miss results own bytes independently of the subject");
    require(sash::gsub("a1b2c", sash::compile_regex("[0-9]"), {}) == "abc" &&
                sash::sub({}, assignment, "$1").empty(),
            "empty replacement deletes matches and default-empty subjects remain valid");
    const std::string source = "a=1 outside";
    const std::string format = "$2:$1 outside";
    require(sash::sub(std::string_view(source.data(), 3), assignment,
                      std::string_view(format.data(), 5)) == "1:a",
            "replacement subjects and templates honor counted partial views");
    const std::string binary("a\0b\xff", 4);
    const std::string binary_format("X\0$1Y", 5);
    require(sash::sub(binary, sash::compile_regex("(b)"), binary_format) ==
                    std::string("a\0X\0bY\xff", 7) &&
                sash::gsub(binary, sash::compile_regex("a(.)b"), "$1") == std::string("\0\xff", 2),
            "replacement searches and formats retain counted NUL and high bytes");
    std::string target = "a=1";
    const std::string_view borrowed_subject = target;
    target = sash::sub(borrowed_subject, assignment, "$2:$1");
    require(target == "1:a", "replacement consumes a target-borrowed subject before assignment");
    target = "$&!";
    const std::string_view borrowed_format = target;
    target = sash::gsub("a a", sash::compile_regex("a"), borrowed_format);
    require(target == "a! a!", "replacement consumes a target-borrowed template before assignment");
    const sash::Array<std::string> array{{0, "a=1"}};
    const sash::Map<std::string> map{{"text", "a=1"}};
    require(sash::sub(sash::cell(array, 0), assignment, "$2:$1") == "1:a" &&
                sash::gsub(sash::cell(map, "text"), assignment, "$2:$1") == "1:a" &&
                sash::gsub(sash::cell(map, "missing"), assignment, "$1").empty() &&
                sash::len(map) == 1,
            "replacement helpers share scalar and non-inserting string-cell behavior");
}

void replacement_templates() {
    const auto assignment = sash::compile_regex("([a-z])=([0-9])");
    require(sash::sub("a=1", assignment, R"([$&][$2][$1][$$][\1])") == R"([a=1][1][a][$][\1])",
            "C++ templates expand whole/groups and dollars while backslashes remain literal");
    std::string computed = "$";
    computed += "2:$1";
    require(sash::gsub("a=1 b=2", assignment, computed) == "1:a 2:b",
            "evaluated replacement strings use the same standard template notation");
    require(sash::sub("b", sash::compile_regex("(a)?(b)"), "$1/$2/$9") == "/b/",
            "nonparticipating and absent standard replacement groups contribute empty strings");
    const auto many = sash::compile_regex("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)(l)");
    require(sash::sub("abcdefghijkl", many, "$12/$1") == "l/a",
            "standard two-digit replacement references retain groups beyond nine");
    require(sash::sub("a", sash::compile_regex("a"), R"($$:$x:$:\q)") == R"($:$x:$:\q)",
            "standard literal dollar and backslash text is not rejected by native template rules");
    require(sash::sub("preaafter", sash::compile_regex("a"), "$`<$&>$'") == "prepre<a>afterafter" &&
                sash::gsub("aba", sash::compile_regex("a"), "[$`][$']") == "[][ba]b[b][]",
            "prefix and suffix expansions use the standard per-match context");
    const auto empty = sash::compile_regex("");
    require(sash::sub("ab", empty, "X") == "Xab" && sash::gsub("ab", empty, "X") == "XaXbX" &&
                sash::gsub({}, empty, "X") == "X" && sash::gsub("ab", empty, {}) == "ab",
            "first and global empty replacements retain standard progress and the final boundary");
    require(sash::gsub("ab", sash::compile_regex("^"), "X") == "Xab" &&
                sash::gsub("ab", sash::compile_regex("$"), "X") == "abX",
            "global replacement preserves original anchor context and terminates at the end");
    const auto alternatives = sash::compile_regex("(|a)");
    require(
        sash::sub("a", alternatives, "[$1]") == "[]a" &&
            sash::gsub("a", alternatives, "[$1]") == "[][a][]",
        "global replacement retries a nonempty match after an empty one but sub stops at first");
}

void replacement_failures() {
    const auto literal = sash::compile_regex("x");
    const std::string subject = "lead:" + std::string(1024, 'x');
    const auto first = sash::sub(subject, literal, "y");
    const auto all = sash::gsub(subject, literal, "y");
    require(first == "lead:y" + std::string(1023, 'x') && all == "lead:" + std::string(1024, 'y'),
            "replacement allocation calibration has independently expected first/global results");
    using ReplaceFunction = std::string (*)(std::string_view, const std::regex &, std::string_view);
    const auto output_failure = [&](ReplaceFunction replace, const std::string &completed) {
        const auto size = completed.capacity() + 1;
        {
            const AllocationFailure fault(size, AllocationFailureMode::Exact);
            std::size_t count = 0;
            const std::regex_iterator<const char *> end;
            for (std::regex_iterator<const char *> it(subject.data(),
                                                      subject.data() + subject.size(), literal);
                 it != end; ++it) {
                ++count;
            }
            require(count == 1024,
                    "output fault control must permit the complete replacement search walk");
        }
        std::string target = "kept";
        bool failed = false;
        try {
            const AllocationFailure fault(size, AllocationFailureMode::Exact);
            target = replace(subject, literal, "y");
        } catch (const std::bad_alloc &) {
            failed = true;
        }
        require(failed && target == "kept",
                "replacement output allocation failure preserves the caller assignment");
    };
    output_failure(sash::sub, first);
    output_failure(sash::gsub, all);
    const auto word = sash::compile_regex("([a-z]+)");
    const std::string format(1024, 'R');
    const auto expanded = sash::gsub("tiny", word, format);
    require(expanded == format, "a long counted template produces independently expected output");
    const auto format_size = expanded.capacity() + 1;
    {
        const AllocationFailure fault(format_size, AllocationFailureMode::Exact);
        require(sash::match("tiny", word),
                "template-output fault control must permit the intended regex search");
    }
    std::string target = "kept";
    bool format_failed = false;
    try {
        const AllocationFailure fault(format_size, AllocationFailureMode::Exact);
        target = sash::gsub("tiny", word, format);
    } catch (const std::bad_alloc &) {
        format_failed = true;
    }
    require(format_failed && target == "kept",
            "long-template output allocation failure escapes without an empty replacement");
    bool search_failed = false;
    try {
        const AllocationFailure fault(1);
        target = sash::sub("tiny", word, "R");
    } catch (const std::bad_alloc &) {
        search_failed = true;
    }
    require(search_failed && target == "kept",
            "replacement search allocation failure is not a success-shaped unchanged result");
}

void redirect_values(const std::string &helper) {
    RedirectFiles files;
    files.put("input", std::string_view("Ada\0\0Grace\0", 11));
    files.put("output", "old");
    const auto result = run_child([&] {
        return sash::run("./redirect", [&] {
            sash::Array<std::string> records;
            sash::redirected({sash::Redirect::read(files.path("input"))},
                             [&] { records = sash::read(); });
            require(records == sash::Array<std::string>{{0, "Ada"}, {1, ""}, {2, "Grace"}},
                    "redirected stdin must retain counted NUL records");
            sash::redirected({sash::Redirect::write(files.path("output"))},
                             [] { sash::write(std::string_view("first\0", 6)); });
            sash::redirected({sash::Redirect::append(files.path("output"))},
                             [] { sash::write("last"); });
            require(files.get("output") == std::string("first\0last", 10),
                    "write truncates and append preserves counted existing bytes");
            sash::redirected({sash::Redirect::read(files.path("input")),
                              sash::Redirect::write(files.path("external"))},
                             [&] { sash::execute(helper, {"stdin"}); });
            require(files.get("external") == files.get("input"),
                    "external commands inherit redirected stdin and stdout");
            files.put("rw", "abc");
            sash::redirected({sash::Redirect::read_write(files.path("rw"))}, [] {
                require((::fcntl(0, F_GETFL) & O_ACCMODE) == O_RDWR, "read/write redirect mode");
                sash::write("z", 0);
            });
            require(files.get("rw") == "zbc", "read/write must not truncate existing files");
            const mode_t previous = ::umask(0077);
            sash::redirected({sash::Redirect::write(files.path("private"))}, [] {});
            ::umask(previous);
            struct stat metadata{};
            require(::stat(files.path("private").c_str(), &metadata) == 0 &&
                        (metadata.st_mode & 0777) == 0600,
                    "new redirect files use ordinary 0666 filtered by umask");
        });
    });
    require(result.status == 0 && result.diagnostic.empty(),
            "ordinary file redirects must succeed without diagnostics");
}

void redirect_order() {
    RedirectFiles files;
    const auto result = run_child([&] {
        const int baseline =
            ::open(files.path("baseline").c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
        require(baseline >= 0 && ::dup2(baseline, 1) == 1, "install redirect ordering baseline");
        ::close(baseline);
        return sash::run("./order", [&] {
            sash::redirected(
                {sash::Redirect::write(files.path("merged")), sash::Redirect::duplicate(2, 1)}, [] {
                    sash::write("out");
                    sash::write("err", 2);
                });
            sash::redirected(
                {sash::Redirect::duplicate(2, 1), sash::Redirect::write(files.path("unmerged"))},
                [] {
                    sash::write("out");
                    sash::write("err", 2);
                });
            sash::redirected({sash::Redirect::write(files.path("outer"))}, [&] {
                sash::write("before");
                sash::redirected({sash::Redirect::write(files.path("inner"))},
                                 [] { sash::write("inner"); });
                sash::write("after");
            });
            sash::redirected({sash::Redirect::write(files.path("discarded")),
                              sash::Redirect::write(files.path("last"))},
                             [] { sash::write("last"); });
            sash::write("restored");
        });
    });
    require(result.status == 0 && result.diagnostic.empty(), "redirect order program succeeds");
    require(files.get("merged") == "outerr" && files.get("unmerged") == "out" &&
                files.get("baseline") == "errrestored",
            "left-to-right duplication retains the channel at that exact point");
    require(files.get("outer") == "beforeafter" && files.get("inner") == "inner",
            "nested redirects restore the enclosing destination");
    require(files.get("discarded").empty() && files.get("last") == "last",
            "repeated targets apply every file effect but restore one original snapshot");
}

void redirect_ownership(const std::string &helper) {
    RedirectFiles files;
    const auto result = run_child([&] {
        return sash::run("./owned", {99, 8, 7, 6, 5, 4, 3, 3}, [&] {
            const auto require_reserved_closed = [] {
                for (const int fd : {3, 4, 5, 6, 7, 8, 99}) {
                    errno = 0;
                    require(::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                            "private runtime allocation occupied a source descriptor");
                }
            };
            require_reserved_closed();
            require(sash::capture_stdout([&] {
                        require_reserved_closed();
                        sash::execute(helper, {"fds"});
                        sash::write("capture");
                    }) == "capture",
                    "capture storage and exec channels avoid every reserved descriptor");
            sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &input) {
                require_reserved_closed();
                const auto records = input.read();
                require(!records.empty(), "reserved-fd reader still consumes producer output");
                sash::redirected({sash::Redirect::write(files.path("fd3"), 3)}, [&] {
                    require(::fcntl(3, F_GETFD) == 0, "source output descriptor survives exec");
                    sash::execute(helper, {"fds", "3"});
                    sash::write("source", 3);
                });
                require_reserved_closed();
            });
            require(files.get("fd3") == "source", "named descriptor writes survive private IO");
            int source = ::open(files.path("self").c_str(), O_RDWR | O_CREAT | O_TRUNC, 0600);
            require(source >= 0 && ::dup2(source, 3) == 3, "install inherited source fd");
            if (source != 3) {
                ::close(source);
            }
            require(::fcntl(3, F_SETFD, FD_CLOEXEC) == 0, "set inherited source flags");
            sash::redirected({sash::Redirect::duplicate(3, 3)}, [] {
                require(::fcntl(3, F_GETFD) == FD_CLOEXEC, "self duplication preserves fd flags");
                sash::write("self", 3);
            });
            require(::fcntl(3, F_GETFD) == FD_CLOEXEC, "restore inherited descriptor flags");
            require(::close(3) == 0, "close caller-owned source descriptor");
            require(files.get("self") == "self", "self duplication retains the original open file");
        });
    });
    require(result.status == 0 && result.diagnostic.empty(),
            "source/private descriptor ownership remains separate");
    const auto partial = run_child([&] {
        prepare_fd_limit_fixture();
        for (const int fd : {0, 1, 3, 4}) {
            require(::close(fd) == 0 || errno == EBADF, "clear partial private pipe source slots");
        }
        return sash::run("./partial", [&] {
            struct rlimit original{};
            require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get partial pipe fd limit");
            auto limited = original;
            limited.rlim_cur = 5;
            require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "allow exactly one pipe relocation");
            const auto outcome = sash::try_execute(helper, {"exit", "0"});
            require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore partial pipe fd limit");
            const auto *error = std::get_if<sash::SetupError>(&outcome.outcome);
            require(error != nullptr && error->code() == std::errc::too_many_files_open,
                    "second endpoint relocation must fail after the first succeeds");
            errno = 0;
            require(::fcntl(4, F_GETFD) < 0 && errno == EBADF,
                    "failed pipe construction must release its first relocated endpoint");
        });
    });
    require(partial.status == 0 && partial.diagnostic.empty(),
            "partial private pipe construction leaves no leaked or dangling owner");
    const auto channels = run_child([] {
        prepare_fd_limit_fixture();
        for (const int fd : {3, 4}) {
            require(::close(fd) == 0 || errno == EBADF, "clear partial channel backup slots");
        }
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get partial channel fd limit");
        auto limited = original;
        limited.rlim_cur = 5;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "allow two of three channel backups");
        bool called = false;
        const int status = sash::run("./partial-channels", [&] { called = true; });
        require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore partial channel fd limit");
        require(status == 2 && !called, "partial channel setup must not enter the program");
        for (const int fd : {3, 4}) {
            errno = 0;
            require(::fcntl(fd, F_GETFD) < 0 && errno == EBADF,
                    "partial channel construction must release earlier backups");
        }
        return sash::run("./after-channels", {3, 4}, [] {});
    });
    require(channels.status == 0 &&
                channels.diagnostic ==
                    "./partial-channels: save descriptor: " +
                        std::error_code(EMFILE, std::generic_category()).message() + "\n",
            "channel setup failure leaves no dangling source-fd reservation or private owner");
}

void redirect_failures() {
    RedirectFiles files;
    files.put("prefix", "old");
    const auto result = run_child([&] {
        return sash::run("./failures", {9}, [&] {
            bool called = false;
            bool failed = false;
            try {
                sash::redirected({sash::Redirect::write(files.path("prefix")),
                                  sash::Redirect::read(files.path("missing"))},
                                 [&] { called = true; });
            } catch (const sash::SetupError &error) {
                failed = error.code() == std::errc::no_such_file_or_directory;
            }
            require(failed && !called && files.get("prefix").empty(),
                    "partial setup restores fds without undoing earlier file truncation");
            files.put("prefix", "old");
            failed = false;
            try {
                sash::redirected(
                    {sash::Redirect::write(files.path("prefix")), sash::Redirect::duplicate(2, 9)},
                    [&] { called = true; });
            } catch (const sash::SetupError &error) {
                failed = error.code() == std::errc::bad_file_descriptor;
            }
            require(failed && !called && files.get("prefix").empty(),
                    "private backups cannot turn a closed duplication source into an open one");
            int caught = 0;
            files.put("original-input", std::string("original\0", 9));
            files.put("temporary-input", std::string("temporary\0", 10));
            const auto captured = sash::capture_stdout([&] {
                sash::redirected(
                    {sash::Redirect::read(files.path("original-input")),
                     sash::Redirect::write(files.path("outer-errors"), 2)},
                    [&] {
                        try {
                            sash::redirected({sash::Redirect::read(files.path("temporary-input")),
                                              sash::Redirect::write(files.path("exception")),
                                              sash::Redirect::write(files.path("inner-errors"), 2),
                                              sash::Redirect::write(files.path("extra"), 9)},
                                             [] {
                                                 sash::write("prefix");
                                                 sash::write("hidden", 2);
                                                 sash::write("extra", 9);
                                                 throw 37;
                                             });
                        } catch (int value) {
                            caught = value;
                        }
                        require(sash::read() == sash::Array<std::string>{{0, "original"}},
                                "caught-body unwinding restores the outer input");
                        sash::echo({"stdout restored"});
                        sash::write("stderr restored", 2);
                        errno = 0;
                        require(::fcntl(9, F_GETFD) < 0 && errno == EBADF,
                                "caught-body unwinding closes its temporary source fd");
                    });
            });
            require(
                caught == 37 && captured == "stdout restored\n" &&
                    files.get("exception") == "prefix" && files.get("inner-errors") == "hidden" &&
                    files.get("outer-errors") == "stderr restored" && files.get("extra") == "extra",
                "caught-body unwinding restores every channel before the main boundary");
            bool empty_called = false;
            bool allocated = false;
            {
                const AllocationFailure fault(1);
                sash::redirected({}, [&] { empty_called = true; });
                try {
                    sash::redirected({sash::Redirect::duplicate(1, 2)}, [&] { called = true; });
                } catch (const std::bad_alloc &) {
                    allocated = true;
                }
            }
            require(empty_called && allocated && !called,
                    "snapshot allocation failure precedes descriptor changes and body execution");
            files.put("prefix", "untouched");
            for (const auto &redirect :
                 {sash::Redirect::write(files.path("prefix"), 3),
                  sash::Redirect::write(files.path("prefix") + std::string("\0hidden", 7))}) {
                failed = false;
                try {
                    sash::redirected({redirect}, [&] { called = true; });
                } catch (const sash::SetupError &error) {
                    failed = error.code() == std::errc::invalid_argument;
                }
                require(failed && !called && files.get("prefix") == "untouched",
                        "missing fd metadata and NUL paths fail before any file effect");
            }
        });
    });
    require(result.status == 0 && result.diagnostic.empty(),
            "caught redirect failures and exceptions remain silent");
    const auto allocation = run_child([] {
        bool called = false;
        bool ended = false;
        int status;
        {
            const AllocationFailure fault(1);
            status = sash::run(
                "./metadata", {3}, [&] { called = true; },
                [&](const sash::Shutdown &) { ended = true; });
        }
        require(status == 0 && called && ended,
                "source metadata and invoker channel setup must not allocate");
        return 0;
    });
    require(allocation.status == 0 && allocation.diagnostic.empty(),
            "valid source metadata remains available without heap allocation");
}

void redirect_attempts() {
    RedirectFiles files;
    files.put("input", "line\n");
    const auto result = run_child([&] {
        return sash::run("./attempts", {}, [&] {
            bool called = false;
            const auto failed = sash::try_redirected({sash::Redirect::write(files.path("prefix")),
                                                      sash::Redirect::read(files.path("missing"))},
                                                     [&] { called = true; });
            require(failed && failed->code() == std::errc::no_such_file_or_directory && !called &&
                        files.get("prefix").empty(),
                    "redirect attempts retain setup errors and earlier file effects");
            std::string line = "old";
            bool present = false;
            const auto success = sash::try_redirected({sash::Redirect::read(files.path("input"))},
                                                      [&] { present = sash::readline(line); });
            require(!success && present && line == "line",
                    "redirect attempts preserve independent body results");
            bool escaped = false;
            try {
                (void)sash::try_redirected({sash::Redirect::write(files.path("body"))}, [] {
                    sash::write("before failure");
                    throw sash::SetupError(std::make_error_code(std::errc::permission_denied),
                                           "reader body marker");
                });
            } catch (const sash::SetupError &error) {
                escaped = error.code() == std::errc::permission_denied &&
                          std::string(error.what()).find("reader body marker") != std::string::npos;
            }
            require(escaped && files.get("body") == "before failure",
                    "body failure must escape a handled redirect setup boundary");
            require(sash::capture_stdout([] { sash::write("restored"); }) == "restored",
                    "redirect attempt failure restores stdout before propagation");
        });
    });
    require(result.status == 0 && result.diagnostic.empty(),
            "handled redirect attempts do not print diagnostics");
}

void redirect_channels() {
    RedirectFiles files;
    const auto result = run_child([&] {
        const int baseline = ::open(files.path("end").c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
        require(baseline >= 0 && ::dup2(baseline, 1) == 1, "install ERR baseline");
        ::close(baseline);
        return sash::run(
            "./channels",
            [&] {
                sash::redirected({sash::Redirect::write(files.path("errors"), 2),
                                  sash::Redirect::write(files.path("body"))},
                                 [] {
                                     sash::write("command", 2);
                                     require(
                                         sash::detail::report_error("./channels", "inside", 0) == 0,
                                         "report through invoker stderr while redirected");
                                     sash::write("partial");
                                     (void)sash::div(1, 0);
                                 });
            },
            nullptr,
            [&](const sash::Shutdown &shutdown) {
                require(shutdown.reason == sash::ShutdownReason::Failure && shutdown.status == 2,
                        "ERR sees the original checked failure");
                (void)sash::try_echo({"ERR: restored"});
            });
    });
    require(result.status == 2 &&
                result.diagnostic == "./channels: inside\n./channels: division by zero\n",
            "runtime diagnostics use invoker stderr, including inside an active redirect");
    require(files.get("errors") == "command" && files.get("body") == "partial" &&
                files.get("end") == "ERR: restored\n",
            "running-command output follows redirects while ERR uses restored invoker stdout");
    const auto closed = run_child([&] {
        require(::close(2) == 0, "close invoker stderr");
        return sash::run("./closed", [&] {
            sash::redirected({sash::Redirect::write(files.path("closed"), 2)}, [] {
                sash::write("user", 2);
                require(sash::detail::report_error("./closed", "not command output", 5) == 2,
                        "closed invoker stderr does not fall back to the command channel");
            });
            errno = 0;
            require(::fcntl(2, F_GETFD) < 0 && errno == EBADF, "restore originally closed stderr");
        });
    });
    require(closed.status == 0 && closed.diagnostic.empty() && files.get("closed") == "user",
            "a closed diagnostic baseline never leaks into a temporary stderr file");
}

void redirect_resources() {
    RedirectFiles files;
    const auto result = run_child([&] {
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get redirect fd limit");
        auto limited = original;
        limited.rlim_cur = 32;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit redirect descriptors");
        return sash::run("./resources", {3, 4, 5, 6, 7, 8, 99}, [&] {
            for (int i = 0; i < 100; ++i) {
                sash::redirected({sash::Redirect::write(files.path("loop"))}, [] {
                    sash::write("outer");
                    require(sash::capture_stdout([] { sash::write("inner"); }) == "inner",
                            "capture within a redirect retains its own frame");
                });
            }
            require(files.get("loop") == "outer", "repeated redirects retain the current output");
            require(sash::capture_stdout([&] {
                        struct stat current{};
                        require(::fstat(1, &current) == 0, "inspect live capture");
                        int owned = -1;
                        for (int fd = 3; fd < 32; ++fd) {
                            struct stat candidate{};
                            if (::fstat(fd, &candidate) == 0 &&
                                candidate.st_dev == current.st_dev &&
                                candidate.st_ino == current.st_ino) {
                                owned = fd;
                                break;
                            }
                        }
                        require(owned >= 0, "find existing runtime-owned capture descriptor");
                        bool called = false;
                        const int status = sash::run("./late", {owned}, [&] { called = true; });
                        require(status == 2 && !called,
                                "late metadata cannot reserve an already-owned private descriptor");
                        sash::write("intact");
                    }) == "intact",
                    "rejected late metadata cannot damage enclosing runtime ownership");
        });
    });
    const auto busy = std::error_code(EBUSY, std::generic_category()).message();
    require(result.status == 0 &&
                result.diagnostic ==
                    "./late: source descriptor is already owned by the runtime: " + busy + "\n",
            "repeated resources close and metadata conflicts are explicitly diagnosed");
}

void persistent_redirect_values() {
    RedirectFiles files;
    files.put("input", "record\n");
    const auto result = run_child([&] {
        return sash::run(
            "./persistent", {3, 100},
            [&] {
                sash::redirect_permanently({sash::Redirect::read(files.path("input")),
                                            sash::Redirect::write(files.path("descriptor"), 3)});
                std::string line;
                require(sash::readline(line) && line == "record",
                        "persistent stdin reaches readers");
                sash::write("descriptor", 3);
                require(sash::try_close(3).success() && sash::try_close(3).status == 1 &&
                            sash::try_close(100).status == 1,
                        "close distinguishes success, EBADF and reserved-but-closed descriptors");
                sash::redirect_permanently(
                    {sash::Redirect::write(files.path("output")), sash::Redirect::duplicate(2, 1)});
                sash::write("first");
                sash::write("error", 2);
                sash::redirected({sash::Redirect::write(files.path("temporary"))},
                                 [] { sash::write("temporary"); });
                sash::redirect_permanently({sash::Redirect::append(files.path("output"))});
                sash::write("last");
            },
            [](const sash::Shutdown &) { sash::write("EXIT"); });
    });
    require(result.status == 0 && result.diagnostic.empty() &&
                files.get("descriptor") == "descriptor" &&
                files.get("output") == "firsterrorlastEXIT" &&
                files.get("temporary") == "temporary",
            "persistent descriptors survive calls, temporary frames and EXIT");
}

void persistent_redirect_rollback() {
    RedirectFiles files;
    files.put("prefix", "old");
    const auto result = run_child([&] {
        const int opened = ::open(files.path("original").c_str(), O_WRONLY | O_CREAT, 0600);
        require(opened >= 0 && ::dup2(opened, 6) == 6, "install rollback descriptor");
        if (opened != 6)
            require(::close(opened) == 0, "close rollback fixture duplicate");
        require(::fcntl(6, F_SETFD, FD_CLOEXEC) == 0, "set original descriptor flags");
        require(::fcntl(4, F_GETFD) < 0 && errno == EBADF, "rollback fixture starts closed");
        return sash::run("./rollback", {4, 6}, [&] {
            const auto error =
                sash::try_redirect_permanently({sash::Redirect::write(files.path("prefix"), 6),
                                                sash::Redirect::write(files.path("opened"), 4),
                                                sash::Redirect::read(files.path("missing")),
                                                sash::Redirect::write(files.path("never"))});
            require(error && error->code() == std::errc::no_such_file_or_directory,
                    "persistent setup exposes its actual failure");
            require(::fcntl(6, F_GETFD) == FD_CLOEXEC && ::fcntl(4, F_GETFD) < 0 && errno == EBADF,
                    "a failed list restores descriptor flags and originally closed destinations");
            sash::write("original", 6);
            sash::close(6);
        });
    });
    require(result.status == 0 && result.diagnostic.empty() &&
                files.get("original") == "original" && files.get("prefix").empty() &&
                files.get("opened").empty() && !std::filesystem::exists(files.path("never")),
            "whole-list rollback retains completed file effects but commits no prefix");
}

void persistent_redirect_channels() {
    RedirectFiles files;
    const auto result = run_child([&] {
        return sash::run(
            "./persistent-errors", {100},
            [&] {
                sash::redirect_permanently({sash::Redirect::write(files.path("output")),
                                            sash::Redirect::write(files.path("errors"), 2)});
                sash::close(2);
                sash::redirect_permanently({});
                sash::close(100);
            },
            nullptr,
            [](const sash::Shutdown &shutdown) {
                require(shutdown.status == 1, "failed close has operational status one");
                sash::write("ERR");
                sash::write("restored", 2);
            });
    });
    const auto bad_fd = std::error_code(EBADF, std::generic_category()).message();
    require(result.status == 1 && result.diagnostic.empty() && files.get("output") == "ERR" &&
                files.get("errors") == "./persistent-errors: close: 100: " + bad_fd + "\nrestored",
            "close and an empty exec do not rebind diagnostic or handler channels");
    const auto nested = run_child([&] {
        return sash::run(
            "./nested",
            [&] {
                sash::redirected({sash::Redirect::write(files.path("outer"))}, [&] {
                    sash::redirect_permanently({sash::Redirect::write(files.path("inner"))});
                    sash::write("inner");
                });
            },
            [](const sash::Shutdown &) { sash::write("EXIT"); });
    });
    require(nested.status == 0 && nested.diagnostic.empty() && files.get("outer").empty() &&
                files.get("inner") == "innerEXIT",
            "temporary restoration does not undo invoker rebinding");
    const auto handlers = run_child([&] {
        return sash::run(
            "./handler-rebind", [] {},
            [&](const sash::Shutdown &) {
                sash::redirect_permanently(
                    {sash::Redirect::write(files.path("handler-output")),
                     sash::Redirect::write(files.path("handler-errors"), 2)});
                sash::close(1);
                sash::close(2);
                sash::fail_program(9);
            },
            [](const sash::Shutdown &shutdown) {
                require(shutdown.status == 9, "EXIT failure retains its status");
                sash::write("ERR");
                sash::write("restored", 2);
            });
    });
    require(handlers.status == 9 && handlers.diagnostic.empty() &&
                files.get("handler-output") == "ERR" && files.get("handler-errors") == "restored",
            "rebinding after EXIT entry requires a fresh restoration before ERR");
    const auto completed = run_child([&] {
        const auto status = sash::run(
            "./completed-rebind", [] {},
            [&](const sash::Shutdown &) {
                sash::redirect_permanently(
                    {sash::Redirect::write(files.path("completed-output")),
                     sash::Redirect::write(files.path("completed-errors"), 2)});
                sash::close(1);
                sash::close(2);
            });
        sash::write("after");
        sash::write("restored", 2);
        return status;
    });
    require(completed.status == 0 && completed.diagnostic.empty() &&
                files.get("completed-output") == "after" &&
                files.get("completed-errors") == "restored",
            "run completion restores descriptors rebound by EXIT");
}

void persistent_redirect_steps() {
    RedirectFiles files;
    const auto result = run_child([&] {
        return sash::run(
            "./ordered-persistent", {},
            [&] {
                int turn = 0;
                const auto error = sash::try_redirect_permanently(std::vector<sash::RedirectStep>{
                    {1,
                     [&] {
                         require(turn++ == 0, "evaluate first persistent target once");
                         return sash::Redirect::write(files.path("output"));
                     }},
                    {2,
                     [&] {
                         require(turn++ == 1, "evaluate second persistent target once");
                         sash::write("prefix");
                         return sash::Redirect::duplicate(2, 1);
                     }},
                });
                require(!error && turn == 2, "ordered persistent list commits");
                sash::write("committed", 2);
            },
            [](const sash::Shutdown &) { sash::write("EXIT"); });
    });
    require(result.status == 0 && result.diagnostic.empty() &&
                files.get("output") == "prefixcommittedEXIT",
            "target evaluation sees earlier redirects and commits invoker channels once");
}

void persistent_redirect_step_failures() {
    RedirectFiles files;
    const auto result = run_child([&] {
        const int opened = ::open(files.path("original").c_str(), O_WRONLY | O_CREAT, 0600);
        require(opened >= 0 && ::dup2(opened, 6) == 6, "install ordered rollback descriptor");
        if (opened != 6)
            require(::close(opened) == 0, "close ordered rollback fixture duplicate");
        require(::fcntl(6, F_SETFD, FD_CLOEXEC) == 0, "set ordered rollback flags");
        return sash::run("./ordered-rollback", {4, 6}, [&] {
            int turn = 0;
            const auto error = sash::try_redirect_permanently(std::vector<sash::RedirectStep>{
                {6,
                 [&] {
                     require(turn++ == 0, "first target runs before setup failure");
                     return sash::Redirect::write(files.path("prefix"), 6);
                 }},
                {4,
                 [&] {
                     require(turn++ == 1, "second target follows first application");
                     sash::write("retained", 6);
                     return sash::Redirect::read(files.path("missing"), 4);
                 }},
                {1,
                 [&] {
                     ++turn;
                     return sash::Redirect::write(files.path("never"));
                 }},
            });
            require(error && error->code() == std::errc::no_such_file_or_directory && turn == 2,
                    "setup failure skips later target evaluation");
            require(::fcntl(6, F_GETFD) == FD_CLOEXEC && ::fcntl(4, F_GETFD) < 0 && errno == EBADF,
                    "ordered failure restores flags and closed destinations");
            sash::write("restored", 6);

            bool escaped = false;
            try {
                (void)sash::try_redirect_permanently(std::vector<sash::RedirectStep>{
                    {2, [&] { return sash::Redirect::write(files.path("operand"), 2); }},
                    {4,
                     []() -> sash::Redirect {
                         throw sash::SetupError(std::make_error_code(std::errc::permission_denied),
                                                "target operand");
                     }},
                    {1,
                     [&] {
                         ++turn;
                         return sash::Redirect::write(files.path("never"));
                     }},
                });
            } catch (const sash::SetupError &failure) {
                escaped = failure.code() == std::errc::permission_denied;
            }
            require(escaped && turn == 2,
                    "target SetupError escapes rather than becoming a result");
            sash::write("invoker", 2);
            const auto mismatch = sash::try_redirect_permanently(std::vector<sash::RedirectStep>{
                {4, [&] { return sash::Redirect::write(files.path("wrong"), 6); }},
            });
            require(mismatch && mismatch->code() == std::errc::invalid_argument,
                    "evaluated destination must match its saved descriptor");
            sash::close(6);
        });
    });
    require(result.status == 0 && result.diagnostic == "invoker" &&
                files.get("original") == "restored" && files.get("prefix") == "retained" &&
                files.get("operand").empty() && !std::filesystem::exists(files.path("never")) &&
                !std::filesystem::exists(files.path("wrong")),
            "setup and operand failures roll back descriptors, not completed file effects");
}

void persistent_redirect_resources() {
    RedirectFiles files;
    const auto failed = run_child([&] {
        prepare_fd_limit_fixture();
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get persistent descriptor limit");
        auto limited = original;
        limited.rlim_cur = 9;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit persistent snapshot descriptors");
        return sash::run(
            "./snapshot",
            [&] {
                const auto error =
                    sash::try_redirect_permanently({sash::Redirect::write(files.path("failed"))});
                require(::setrlimit(RLIMIT_NOFILE, &original) == 0, "restore snapshot limit");
                require(error && error->code() == std::errc::too_many_files_open,
                        "replacement channel snapshot can fail after file installation");
            },
            [](const sash::Shutdown &) { sash::write("original EXIT"); });
    });
    require(failed.status == 0 && failed.diagnostic == "original EXIT" &&
                files.get("failed").empty(),
            "failed channel rebinding preserves all previous invoker snapshots");
    const auto repeated = run_child([&] {
        struct rlimit original{};
        require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get repeated descriptor limit");
        auto limited = original;
        limited.rlim_cur = 32;
        require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit repeated persistent descriptors");
        return sash::run("./repeated", {3, 4, 5, 6, 7, 8, 100}, [&] {
            for (int i = 0; i < 100; ++i) {
                sash::redirect_permanently({sash::Redirect::write(files.path("repeated"))});
                sash::write("current");
            }
        });
    });
    require(repeated.status == 0 && repeated.diagnostic.empty() &&
                files.get("repeated") == "current",
            "repeated persistent rebinding releases every retired private descriptor");
}

int redirect_fault_probe(const std::string &directory, bool unwind) {
    const auto finished = [](const sash::Shutdown &) {
        (void)sash::try_write("terminal\n");
        (void)sash::detail::report_error("./redirect-probe", "__REDIRECT_HANDLER__", 0);
    };
    return sash::run(
        "./redirect-probe", {3},
        [&] {
            sash::write("__REDIRECT_READY__\n", 2);
            sash::redirected({sash::Redirect::write(directory + "/output"),
                              sash::Redirect::write(directory + "/errors", 2)},
                             [&] {
                                 sash::write("__REDIRECT_INSTALLED__\n", 2);
                                 sash::write("body");
                                 (void)sash::detail::report_error("./redirect-probe",
                                                                  "__REDIRECT_BODY__", 0);
                                 if (unwind) {
                                     throw sash::CommandError(7, "probe body failed");
                                 }
                             });
            sash::write("__REDIRECT_FINISHED__\n", 2);
        },
        finished, finished);
}

void file_read_values() {
    RedirectFiles files;
    const std::string expected = std::string(16397, 'x') + std::string("\0\xff\r\n\n", 5);
    files.put("bytes", expected);
    files.put("empty", "");
    require(sash::read_file(files.path("bytes")) == expected &&
                sash::read_file(files.path("empty")).empty(),
            "whole-file reads own all bytes, including NUL, high bytes, CR and final LF");
    auto path = files.path("bytes");
    const auto length = path.size();
    path += "ignored";
    require(sash::read_file(std::string_view(path.data(), length)) == expected,
            "a filename view must end at its count, not the backing string's terminator");
    path = files.path("bytes");
    path = sash::read_file(path);
    require(path == expected, "filename storage survives until the read finishes");

    for (const auto &entry : std::vector<std::pair<std::string, std::errc>>{
             {files.path("missing"), std::errc::no_such_file_or_directory},
             {files.path(""), std::errc::is_a_directory},
             {files.path("bytes") + std::string("\0tail", 5), std::errc::invalid_argument}}) {
        std::string target = "unchanged";
        bool failed = false;
        try {
            target = sash::read_file(entry.first);
        } catch (const sash::SetupError &error) {
            failed = error.code() == entry.second && error.status() == 2;
        }
        require(failed && target == "unchanged",
                "failed reads preserve the target and the raw runtime's error status");
    }
}

void file_read_resources() {
    RedirectFiles files;
    files.put("bytes", std::string(32768, 'x'));
    const auto path = files.path("bytes");
    in_child([&] {
        std::array<int, 128> descriptors{};
        for (int fd = 0; fd < static_cast<int>(descriptors.size()); ++fd) {
            descriptors[fd] = ::fcntl(fd, F_GETFD);
            require(descriptors[fd] >= 0 || errno == EBADF, "snapshot file-read descriptors");
        }
        std::string target = "unchanged";
        bool failed = false;
        {
            const AllocationFailure fault(16384);
            try {
                target = sash::read_file(path);
            } catch (const std::bad_alloc &) {
                failed = true;
            }
        }
        require(failed && target == "unchanged",
                "allocation failure after a partial read must not publish bytes");
        for (int i = 0; i < 16; ++i) {
            require(sash::read_file(path) == std::string(32768, 'x'),
                    "repeated reads keep independently owned bytes");
        }
        for (int fd = 0; fd < static_cast<int>(descriptors.size()); ++fd) {
            require(::fcntl(fd, F_GETFD) == descriptors[fd],
                    "successful and unwound file reads release every private descriptor");
        }
    });
    in_child([&] {
        if (::close(3) < 0) {
            require(errno == EBADF, "close reserved source descriptor");
        }
        require(
            sash::run(
                "file-read", {3},
                [&] {
                    struct rlimit original{};
                    require(::getrlimit(RLIMIT_NOFILE, &original) == 0, "get file-read fd limit");
                    auto limited = original;
                    limited.rlim_cur = 4;
                    require(::setrlimit(RLIMIT_NOFILE, &limited) == 0, "limit file-read fds");
                    bool failed = false;
                    try {
                        (void)sash::read_file(path);
                    } catch (const sash::SetupError &error) {
                        failed = error.code().value() == EMFILE;
                    }
                    require(::setrlimit(RLIMIT_NOFILE, &original) == 0,
                            "restore file-read fd limit");
                    require(
                        failed && ::fcntl(3, F_GETFD) < 0 && errno == EBADF,
                        "a read cannot borrow a closed reserved source fd or leak a refused one");
                }) == 0,
            "file-read source reservations remain active inside the driver");
    });
}

void nul_read_values() {
    using Records = sash::Array<std::string>;
    require(sash::read(std::string_view{}).empty(), "empty NUL input produces no records");
    require(sash::read(std::string_view("\0\0", 2)) == Records{{0, ""}, {1, ""}},
            "each NUL terminates a real record, including empty records");
    require(sash::read(std::string_view("a\0", 2)) == Records{{0, "a"}} &&
                sash::read(std::string_view("a\0\0", 3)) == Records{{0, "a"}, {1, ""}} &&
                sash::read("tail") == Records{{0, "tail"}},
            "terminal NUL adds no synthetic record and an unterminated tail survives");
    require(sash::read(std::string_view("\0Ada\0\0Grace\0", 12)) ==
                Records{{0, ""}, {1, "Ada"}, {2, ""}, {3, "Grace"}},
            "leading and interior empty NUL records retain dense zero-based indices");
    std::string bytes("\xff\r\n\0z", 5);
    const auto owned = sash::read(bytes);
    bytes.assign("changed");
    require(owned == Records{{0, "\xff\r\n"}, {1, "z"}} &&
                sash::read(" \t\r\n ") == Records{{0, " \t\r\n "}},
            "NUL reads own high bytes and preserve newline, CR and whitespace");
    const std::string backing("a\0b ignored", 11);
    require(sash::read(std::string_view(backing.data(), 3)) == Records{{0, "a"}, {1, "b"}},
            "NUL splitting respects the counted view, not backing storage or a C-string end");
    Records target{{8, std::string("a\0b", 3)}};
    target = sash::read(std::string_view(target.at(8)));
    require(target == Records{{0, "a"}, {1, "b"}},
            "a target-borrowed cell remains valid until the owned read completes");
    const sash::Map<std::string> cells{{"records", std::string("a\0b", 3)}};
    require(sash::read(sash::cell(cells, "records")) == target &&
                sash::read(sash::cell(cells, "missing")).empty() && cells.size() == 1,
            "scalar and string-cell reads share NUL semantics without inserting a missing cell");
    const auto encoded = sash::gsub("a||b|", sash::compile_regex("[|]"), std::string_view("\0", 1));
    require(sash::read(encoded) == Records{{0, "a"}, {1, ""}, {2, "b"}},
            "upstream counted replacement states the separator before NUL splitting");
    target[27] = "stale";
    target = sash::read("only");
    require(target == Records{{0, "only"}}, "shorter NUL input replaces every old array cell");
    target = sash::read(std::string_view{});
    require(target.empty(), "empty NUL input clears a populated assignment target");
}

void nul_read_streams(const std::string &helper) {
    using Records = sash::Array<std::string>;
    Records target{{9, "old"}};
    sash::read_from(helper, {"args", "", "Ada", "", "Grace", ""}, [&](sash::LineReader &input) {
        target = input.read();
        require(target == Records{{0, ""}, {1, "Ada"}, {2, ""}, {3, "Grace"}, {4, ""}},
                "stream NUL reads retain real empty records, not a final sentinel");
        target = input.read();
        require(target.empty(), "repeated bulk EOF clears the assignment target");
        std::string line = "old";
        require(!input.readline(line) && line.empty(),
                "a bulk read leaves the shared line reader at EOF");
    });
    sash::read_from(helper, {"records", "0"}, [&](sash::LineReader &input) {
        std::string header;
        require(input.readline(header) && header == "alpha", "read the line before bulk input");
        target = input.read();
    });
    require(target == Records{{0, "\nnul"}, {1, "inside\r\nlast"}},
            "bulk read consumes the line reader's prefetched tail before another fd read");
    sash::read_from(helper, {"binary"}, [&](sash::LineReader &input) { target = input.read(); });
    require(target == Records{{0, std::string(256 * 1024, 'x')}, {1, "end\n\n"}},
            "bulk read spans buffers and pipe capacity without treating newlines as separators");
    sash::read_from(helper, {"exit", "0"}, [&](sash::LineReader &input) { target = input.read(); });
    require(target.empty(), "empty producer output is an empty array, not an empty record");
    in_child([&] {
        install_stdin(std::string_view("Ada\0\0Grace\0", 11));
        const int flags = ::fcntl(0, F_GETFD);
        require(flags >= 0, "inspect borrowed stdin");
        require(sash::read() == Records{{0, "Ada"}, {1, ""}, {2, "Grace"}},
                "default NUL read consumes stdin");
        require(::fcntl(0, F_GETFD) == flags && sash::read(0).empty(),
                "explicit fd NUL read preserves the borrowed descriptor and its EOF");
    });
}

void nul_read_failures() {
    using Records = sash::Array<std::string>;
    const std::string long_record(1024, 'x');
    const std::string source = std::string("tiny\0", 5) + long_record + std::string("\0last", 5);
    const auto healthy = sash::read(source);
    require(healthy == Records{{0, "tiny"}, {1, long_record}, {2, "last"}},
            "NUL field-copy allocation calibration has independently expected records");
    const auto size = healthy.at(1).capacity() + 1;
    {
        const AllocationFailure fault(size, AllocationFailureMode::Exact);
        require(sash::read(std::string_view("a\0b", 3)) == Records{{0, "a"}, {1, "b"}},
                "field-copy fault control permits complete small-record splitting");
    }
    Records target{{9, "kept"}};
    bool failed = false;
    try {
        const AllocationFailure fault(size, AllocationFailureMode::Exact);
        target = sash::read(source);
    } catch (const std::bad_alloc &) {
        failed = true;
    }
    require(failed && target == Records{{9, "kept"}},
            "later field allocation failure preserves the caller's entire old array");
    bool invalid = false;
    try {
        target = sash::read(-1);
    } catch (const sash::SetupError &error) {
        invalid = error.code().value() == EBADF &&
                  std::string_view(error.what()).find("read NUL records") != std::string_view::npos;
    }
    require(invalid && target == Records{{9, "kept"}},
            "invalid borrowed fd is a labeled read error, not empty input");
    in_child([&] {
        int channel[2];
        require(::pipe(channel) == 0, "create post-prefix read-error pipe");
        const int flags = ::fcntl(channel[0], F_GETFL);
        require(flags >= 0 && ::fcntl(channel[0], F_SETFL, flags | O_NONBLOCK) == 0,
                "make the test reader nonblocking");
        sash::write(std::string_view("a\0b", 3), channel[1]);
        Records old{{9, "kept"}};
        bool read_failed = false;
        try {
            old = sash::read(channel[0]);
        } catch (const sash::SetupError &error) {
            read_failed =
                error.code().value() == EAGAIN &&
                std::string_view(error.what()).find("read NUL records") != std::string_view::npos;
        }
        require(read_failed && old == Records{{9, "kept"}},
                "I/O failure after a consumed prefix cannot publish partial records");
        char byte;
        require(::read(channel[0], &byte, 1) < 0 && errno == EAGAIN &&
                    ::fcntl(channel[0], F_GETFL) == (flags | O_NONBLOCK),
                "post-prefix error consumed the bytes without closing or reflagging the fd");
        require(::close(channel[1]) == 0, "close post-prefix writer");
        old = sash::read(channel[0]);
        require(old.empty() && ::fcntl(channel[0], F_GETFL) == (flags | O_NONBLOCK),
                "normal EOF after a read error clears the target and still borrows the fd");
        require(::close(channel[0]) == 0, "close post-prefix reader");
    });
}

void nul_read_ownership(const std::string &helper) {
    using Records = sash::Array<std::string>;
    Records target;
    sash::read_pipeline({{helper, {"args", "Ada", "", "Grace"}}, {helper, {"relay"}}},
                        [&](sash::LineReader &input) { target = input.read(); });
    require(target == Records{{0, "Ada"}, {1, ""}, {2, "Grace"}},
            "pipeline bulk reads return owned exact NUL records");
    const auto result = sash::try_read_from(
        helper, {"records", "7"}, [&](sash::LineReader &input) { target = input.read(); });
    const auto *exit = std::get_if<sash::ProcessExit>(&result.outcome);
    const Records expected{{0, "alpha\n\nnul"}, {1, "inside\r\nlast"}};
    require(exit != nullptr && exit->status == 7 && target == expected,
            "producer failure retains its verdict and already-published bulk records");
    bool checked = false;
    try {
        sash::check(result);
    } catch (const sash::CommandError &error) {
        checked = error.status() == 7;
    }
    require(checked && target == expected,
            "checking a failed producer does not roll back completed consumer assignment");
    in_child([&] {
        default_signal(SIGPIPE);
        Records old{{9, "kept"}};
        bool failed = false;
        try {
            (void)sash::try_read_from(helper, {"binary"}, [&](sash::LineReader &input) {
                const AllocationFailure fault(8192);
                old = input.read();
            });
        } catch (const std::bad_alloc &) {
            failed = true;
        }
        require(failed && old == Records{{9, "kept"}},
                "bulk collector allocation failure escapes without a partial assignment");
        int status;
        require(::waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD,
                "bulk collector unwinding closes the pipe before reaping its producer");
    });
}

bool run_test(const char *name, const std::function<void()> &body) {
    try {
        body();
    } catch (const std::exception &error) {
        std::fprintf(stderr, "FAIL %s: %s\n", name, error.what());
        return false;
    }
    std::fprintf(stderr, "ok %s\n", name);
    return true;
}

} // namespace

int main(int argc, char **argv) {
    if (argc == 3) {
        const std::string_view mode(argv[1]);
        const std::string helper(argv[2]);
        if (std::getenv("SASH_CPP_TEST_TRACE") != nullptr) {
            sash::write("__SASH_CPP_TEST_BEGIN__\n", 2);
        }
        if (mode == "--redirect-probe" || mode == "--redirect-unwind-probe") {
            return redirect_fault_probe(helper, mode == "--redirect-unwind-probe");
        }
        if (mode == "--nul-read") {
            return run_test(argv[1],
                            [&] {
                                nul_read_values();
                                nul_read_streams(helper);
                                nul_read_failures();
                                nul_read_ownership(helper);
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--redirects") {
            return run_test(argv[1],
                            [&] {
                                redirect_values(helper);
                                redirect_order();
                                redirect_ownership(helper);
                                redirect_failures();
                                redirect_channels();
                                redirect_resources();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--persistent-descriptors") {
            return run_test(argv[1],
                            [] {
                                persistent_redirect_values();
                                persistent_redirect_rollback();
                                persistent_redirect_channels();
                                persistent_redirect_resources();
                                persistent_redirect_steps();
                                persistent_redirect_step_failures();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--collections") {
            return run_test(argv[1],
                            [&] {
                                collection_cells();
                                collection_traversal();
                                collection_values();
                                collection_publication();
                                collection_dispositions();
                                collection_arguments(helper);
                                collection_allocation();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--arithmetic") {
            return run_test(argv[1],
                            [] {
                                arithmetic_values();
                                arithmetic_shifts();
                                arithmetic_failures();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--numeric") {
            return run_test(argv[1],
                            [] {
                                numeric_parsing();
                                program_arguments();
                                environment_values();
                                numeric_dispositions();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--text") {
            return run_test(argv[1],
                            [] {
                                byte_substrings();
                                ascii_text();
                                text_predicates();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--regex") {
            return run_test(argv[1],
                            [] {
                                ecmascript_regex();
                                regex_values();
                                regex_captures();
                                regex_repeated();
                                regex_publication();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--replacement") {
            return run_test(argv[1],
                            [] {
                                replacement_values();
                                replacement_templates();
                                replacement_failures();
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--directory-probe") {
            return directory_fault_probe(helper);
        }
        if (mode == "--capture-storage") {
            return run_test(argv[1], [&] { capture_storage_contract(helper); }) ? 0 : 1;
        }
        if (mode == "--process-descriptors") {
            return run_test(argv[1], [&] { process_descriptors(helper); }) ? 0 : 1;
        }
        if (mode == "--process-replacement") {
            return run_test(argv[1],
                            [&] {
                                process_replacement_failures(helper);
                                process_replacement_stage_failures(helper);
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--fork-failure") {
            return run_test(argv[1], [&] { fork_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--wait-interrupted") {
            return run_test(argv[1], [&] { interrupted_wait(helper); }) ? 0 : 1;
        }
        if (mode == "--lifecycle") {
            return run_test(argv[1],
                            [&] {
                                lifecycle_completion();
                                lifecycle_failures();
                                lifecycle_scopes(helper);
                                lifecycle_signals();
                                lifecycle_signal_scopes();
                                lifecycle_foreground_signals(helper);
                                lifecycle_main_only();
                                terminal_routing();
                                terminal_exit_failures();
                                terminal_fatal_faults();
                                terminal_signal_guards(helper);
                                terminal_resources(helper);
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--signal-install-failure") {
            return run_test(argv[1], lifecycle_signal_install_failure) ? 0 : 1;
        }
        if (mode == "--signal-ERR-install-failure" || mode == "--signal-ERR-mask-failure") {
            return run_test(
                       argv[1],
                       [&] { lifecycle_signal_err_failure(mode == "--signal-ERR-mask-failure"); })
                       ? 0
                       : 1;
        }
        if (mode == "--signal-restore-failure") {
            return run_test(argv[1], lifecycle_signal_restore_failure) ? 0 : 1;
        }
        if (mode == "--lifecycle-handoff-failure" ||
            mode == "--lifecycle-restore-handoff-failure") {
            return run_test(argv[1], lifecycle_handoff_failure) ? 0 : 1;
        }
        if (mode == "--pipeline-fork-failure") {
            return run_test(argv[1], [&] { pipeline_fork_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--pipeline-wait-failure") {
            return run_test(argv[1], [&] { pipeline_wait_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--generated-stages") {
            return run_test(argv[1],
                            [&] {
                                generated_stage_streaming(helper);
                                generated_stage_outcomes(helper);
                                generated_stage_redirects(helper);
                                generated_stage_scopes(helper);
                                generated_stage_isolation(helper);
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--stage-fork-failure") {
            return run_test(argv[1], [&] { pipeline_fork_failure(helper, true); }) ? 0 : 1;
        }
        if (mode == "--stage-wait-failure") {
            return run_test(argv[1], [&] { pipeline_wait_failure(helper, true); }) ? 0 : 1;
        }
        if (mode == "--stage-exec-failure") {
            return run_test(argv[1], [&] { generated_stage_exec_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-no-memfd" || mode == "--capture-bytes") {
            return run_test(argv[1], [&] { pipeline_capture_bytes(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-outcomes") {
            return run_test(argv[1], [&] { pipeline_capture_outcomes(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-scopes") {
            return run_test(argv[1], [&] { pipeline_capture_scopes(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-resources") {
            return run_test(argv[1], [&] { pipeline_capture_resources(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-read-failure") {
            return run_test(argv[1], [&] { pipeline_capture_read_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--public-wait-outcomes") {
            return run_test(argv[1], [&] { public_wait_outcomes(helper); }) ? 0 : 1;
        }
        if (mode == "--generated-jobs") {
            return run_test(argv[1],
                            [&] {
                                generated_job_lifetime();
                                generated_job_isolation(helper);
                                generated_job_failures(helper);
                            })
                       ? 0
                       : 1;
        }
        if (mode == "--reader-public-waits") {
            return run_test(argv[1], [&] { reader_public_waits(helper); }) ? 0 : 1;
        }
        if (mode == "--public-wait-interrupted") {
            return run_test(argv[1], [&] { public_wait_interrupted(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-read-interrupted") {
            return run_test(argv[1], [&] { pipeline_capture_read_interrupted(helper); }) ? 0 : 1;
        }
        if (mode == "--capture-wait-failure") {
            return run_test(argv[1], [&] { pipeline_capture_wait_failure(helper); }) ? 0 : 1;
        }
        if (mode == "--dup-failure") {
            return run_test(argv[1], [&] { partial_error_pipe(helper); }) ? 0 : 1;
        }
        if (mode == "--exec-failure") {
            return run_test(argv[1], [&] { exec_failures(helper); }) ? 0 : 1;
        }
    }
    if (argc != 2) {
        std::fprintf(stderr, "usage: runtime-tests COMMAND_HELPER\n");
        return 2;
    }
    const std::string helper(argv[1]);
    const std::pair<const char *, std::function<void()>> tests[] = {
        {"command outcomes", command_outcomes},
        {"program boundary", program_boundary},
        {"binary and large capture", binary_and_large_capture},
        {"capture storage contract", [&] { capture_storage_contract(helper); }},
        {"echo empty words", echo_empty_words},
        {"nested capture and unwind", nested_capture_and_unwind},
        {"capture I/O outcomes and body isolation", capture_attempts},
        {"buffer bytes without descriptors", buffer_bytes_and_descriptors},
        {"buffer scopes and unwind", buffer_scopes_and_unwind},
        {"buffer child and parent reader ownership", buffer_children_and_parent_reader},
        {"restored stdout", restored_stdout},
        {"allocation failure and fd lifetime", allocation_failure_and_fd_lifetime},
        {"ECMAScript regex", ecmascript_regex},
        {"process outcomes", [&] { process_outcomes(helper); }},
        {"process program boundary", [&] { process_program_boundary(helper); }},
        {"external output and arguments", [&] { external_output(helper); }},
        {"exec failures", [&] { exec_failures(helper); }},
        {"terminal process replacement", [&] { process_replacement_failures(helper); }},
        {"replacement child provenance", [&] { process_replacement_stage_failures(helper); }},
        {"process descriptors", [&] { process_descriptors(helper); }},
        {"process resources", [&] { process_resources(helper); }},
        {"reader records", [&] { reader_records(helper); }},
        {"standalone reader publication and exact consumption", standalone_reader},
        {"whole-file counted bytes and failures", file_read_values},
        {"whole-file descriptor and allocation ownership", file_read_resources},
        {"reader streaming handshake", [&] { reader_streaming(helper); }},
        {"reader outcomes and early completion", [&] { reader_outcomes(helper); }},
        {"nested reader and capture scopes", [&] { reader_scopes(helper); }},
        {"public child wait outcomes", [&] { public_wait_outcomes(helper); }},
        {"nonblocking jobs and parent completion", generated_job_lifetime},
        {"job descriptor and reader isolation", [&] { generated_job_isolation(helper); }},
        {"job failure boundary", [&] { generated_job_failures(helper); }},
        {"reader retention of public waits", [&] { reader_public_waits(helper); }},
        {"reader resources", [&] { reader_resources(helper); }},
        {"pipeline streaming and handshake", [&] { pipeline_streaming(helper); }},
        {"pipeline stage outcomes", [&] { pipeline_outcomes(helper); }},
        {"pipeline construction failures", [&] { pipeline_construction(helper); }},
        {"pipeline scopes and resources", [&] { pipeline_scopes(helper); }},
        {"generated stage evaluation and direct exec", [&] { generated_stage_streaming(helper); }},
        {"generated stage outcomes and late setup", [&] { generated_stage_outcomes(helper); }},
        {"generated stage redirects and typed setup", [&] { generated_stage_redirects(helper); }},
        {"generated nested captures and early closure", [&] { generated_stage_scopes(helper); }},
        {"generated child ownership and handlers", [&] { generated_stage_isolation(helper); }},
        {"pipeline capture bytes", [&] { pipeline_capture_bytes(helper); }},
        {"pipeline capture outcomes", [&] { pipeline_capture_outcomes(helper); }},
        {"pipeline capture scopes", [&] { pipeline_capture_scopes(helper); }},
        {"pipeline capture resources", [&] { pipeline_capture_resources(helper); }},
        {"lifecycle completion and explicit exit", lifecycle_completion},
        {"checked EXIT and explicit ERR failures", lifecycle_failures},
        {"lifecycle reader and capture unwinding", [&] { lifecycle_scopes(helper); }},
        {"FLAG and EXIT identity", lifecycle_signals},
        {"signal registration lifetime", lifecycle_signal_scopes},
        {"foreground and captured pipeline signals", [&] { lifecycle_foreground_signals(helper); }},
        {"main-only EXIT", lifecycle_main_only},
        {"cause-based full-width terminal routing", terminal_routing},
        {"checked EXIT-to-ERR progression", terminal_exit_failures},
        {"one-shot allocation-free fatal ERR entry", terminal_fatal_faults},
        {"compiler-owned signal protection", [&] { terminal_signal_guards(helper); }},
        {"handler globals, captures and invoker channels", [&] { terminal_resources(helper); }},
        {"collection cells and aliases", collection_cells},
        {"live sorted collection traversal", collection_traversal},
        {"collection joins, snapshots and pairs", collection_values},
        {"present-position collection slices", collection_slices},
        {"complete batch and fresh scratch publication", collection_publication},
        {"lazy collection dispositions", collection_dispositions},
        {"owned collection arguments", [&] { collection_arguments(helper); }},
        {"collection allocation failures", collection_allocation},
        {"checked integer arithmetic", arithmetic_values},
        {"defined integer shifts", arithmetic_shifts},
        {"arithmetic failure boundaries", arithmetic_failures},
        {"strict integer input", numeric_parsing},
        {"owned program arguments", program_arguments},
        {"environment lookup values", environment_values},
        {"filesystem predicate boundaries", filesystem_queries},
        {"cwd and directory creation boundaries", filesystem_paths},
        {"directory selection values and publication", directory_values},
        {"directory selection path boundaries", directory_paths},
        {"directory selection resource ownership", directory_resources},
        {"numeric conversion boundaries", numeric_dispositions},
        {"counted byte substrings", byte_substrings},
        {"owned ASCII case conversion", ascii_text},
        {"nonempty ASCII shape predicates", text_predicates},
        {"owned regex search and whole matches", regex_values},
        {"single regex capture arrays", regex_captures},
        {"standard repeated regex extraction", regex_repeated},
        {"regex failure publication boundaries", regex_publication},
        {"owned first and global replacements", replacement_values},
        {"standard C++ replacement templates", replacement_templates},
        {"replacement allocation boundaries", replacement_failures},
        {"owned counted NUL records", nul_read_values},
        {"buffered and borrowed-fd NUL reads", [&] { nul_read_streams(helper); }},
        {"NUL read failure publication", nul_read_failures},
        {"NUL reader producer ownership", [&] { nul_read_ownership(helper); }},
        {"temporary file redirect values", [&] { redirect_values(helper); }},
        {"ordered nested fd redirects", redirect_order},
        {"source and private fd ownership", [&] { redirect_ownership(helper); }},
        {"redirect failure restoration", redirect_failures},
        {"handled redirect setup and body isolation", redirect_attempts},
        {"invoker diagnostic and ERR channels", redirect_channels},
        {"redirect resource lifetime", redirect_resources},
        {"persistent descriptor values and close", persistent_redirect_values},
        {"persistent whole-list rollback", persistent_redirect_rollback},
        {"persistent invoker channel rebinding", persistent_redirect_channels},
        {"persistent descriptor resources", persistent_redirect_resources},
        {"ordered persistent target evaluation", persistent_redirect_steps},
        {"ordered persistent failure boundaries", persistent_redirect_step_failures},
    };
    for (const auto &test : tests) {
        if (!run_test(test.first, test.second)) {
            return 1;
        }
    }
}
