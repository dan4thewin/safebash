#ifndef SASH_CPP_PLATFORM_HPP
#define SASH_CPP_PLATFORM_HPP

#include <cstdint>
#include <functional>
#include <initializer_list>
#include <optional>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

namespace sash {
class SetupError;
struct CommandResult;
struct ProcessResult;
struct PipelineResult;
struct WaitResult;
struct Redirect;
struct RedirectStep;
struct Stage;
namespace detail {
struct StageState;
void discard_output_buffer() noexcept;
std::vector<std::string> command_words(std::string_view executable,
                                       const std::vector<std::string> &arguments);
} // namespace detail
} // namespace sash

namespace sash::platform {

class ForkError final : public std::system_error {
  public:
    using std::system_error::system_error;
};

[[noreturn]] void cleanup_failed(std::string_view operation, std::error_code error) noexcept;
std::error_code write_all(int fd, std::string_view bytes) noexcept;
CommandResult close_source(int fd);
int report_error(std::string_view program, std::string_view diagnostic, int status) noexcept;
WaitResult wait_child(std::optional<std::int64_t> selector) noexcept;
std::int64_t spawn(const Stage &job);
ProcessResult execute(std::vector<std::string> &command);
ProcessResult read_from(std::vector<std::string> &command, const std::function<void(int)> &body);
PipelineResult read_pipeline(std::vector<std::vector<std::string>> &commands,
                             const std::function<void(int)> &body);
PipelineResult run_stages(const std::vector<Stage> &stages,
                          const std::function<void(int)> &body = {});
void redirect_stage(detail::StageState &state, const Redirect &redirect);
[[noreturn]] void exec_process(detail::StageState *state, std::string_view executable,
                               const std::vector<std::string> &arguments, int argument_status);
std::int64_t process_id() noexcept;
std::size_t read_some(int fd, char *buffer, std::size_t capacity,
                      std::string_view operation = "read command output");
void read_all(int fd, std::string &output, std::string_view operation = "read command output");
std::string read_file(std::string_view path);

class FileDescriptor {
  public:
    explicit FileDescriptor(int fd = -1) noexcept;
    ~FileDescriptor() noexcept;
    FileDescriptor(const FileDescriptor &) = delete;
    FileDescriptor &operator=(const FileDescriptor &) = delete;
    FileDescriptor(FileDescriptor &&other) noexcept;
    FileDescriptor &operator=(FileDescriptor &&) = delete;

    [[nodiscard]] int get() const noexcept { return fd_; }
    [[nodiscard]] int release() noexcept;
    [[nodiscard]] static bool owns(int fd) noexcept;
    [[nodiscard]] static std::error_code close_inherited(int preserved) noexcept;
    void close();
    void swap(FileDescriptor &other) noexcept;

  private:
    static FileDescriptor *head_;
    int fd_;
    FileDescriptor *next_;
};

class SourceFds {
  public:
    explicit SourceFds(std::initializer_list<int> fds);
    ~SourceFds() noexcept;
    SourceFds(const SourceFds &) = delete;
    SourceFds &operator=(const SourceFds &) = delete;
    [[nodiscard]] static bool reserved(int fd) noexcept;

  private:
    static SourceFds *active_;
    std::initializer_list<int> fds_;
    SourceFds *previous_;
};

struct SavedDescriptor {
    explicit SavedDescriptor(int fd);
    std::error_code restore() noexcept;
    void swap(SavedDescriptor &other) noexcept;

    int fd;
    int flags;
    FileDescriptor saved;
};

class ProgramChannels {
  public:
    ProgramChannels();
    ~ProgramChannels() noexcept;
    ProgramChannels(const ProgramChannels &) = delete;
    ProgramChannels &operator=(const ProgramChannels &) = delete;
    void restore();
    static void bind();
    [[nodiscard]] static int diagnostic_fd() noexcept;
    [[nodiscard]] static bool active() noexcept;

  private:
    std::error_code restore_all() noexcept;
    static ProgramChannels *active_;
    SavedDescriptor input_;
    SavedDescriptor output_;
    SavedDescriptor error_;
    ProgramChannels *previous_;
    bool restored_ = false;
};

void redirected(std::initializer_list<Redirect> redirects, const std::function<void()> &body);
std::optional<SetupError> try_redirected(std::initializer_list<Redirect> redirects,
                                         const std::function<void()> &body);
std::optional<SetupError> redirect_permanently(std::initializer_list<Redirect> redirects);
std::optional<SetupError> redirect_permanently(const std::vector<RedirectStep> &steps);

struct Pipe {
    FileDescriptor reader;
    FileDescriptor writer;
};

namespace os {
FileDescriptor capture_storage();
Pipe create_pipe(std::string_view operation);
char **environment() noexcept;
} // namespace os

class StdoutCapture {
  public:
    StdoutCapture();
    ~StdoutCapture() noexcept;
    StdoutCapture(const StdoutCapture &) = delete;
    StdoutCapture &operator=(const StdoutCapture &) = delete;

    std::string finish();

  private:
    std::error_code restore() noexcept;

    int original_flags_;
    FileDescriptor storage_;
    FileDescriptor saved_stdout_;
    bool active_ = false;
};

} // namespace sash::platform

#endif
