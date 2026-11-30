#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/kcmp.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

extern char **environ;
#ifndef SASH_SPEC_BRIDGE
#error "SASH_SPEC_BRIDGE must name the per-run shared request directory"
#endif
static int cancel_fd = -1;
static char *job;

static void cancel(int signo)
{
    unsigned char byte = (unsigned char)signo;
    if (cancel_fd >= 0) {
        ssize_t ignored = write(cancel_fd, &byte, 1);
        (void)ignored;
    }
    if (signo == SIGALRM) {
        const char message[] = "sash: spec bridge: request timed out\n";
        ssize_t ignored = write(2, message, sizeof(message) - 1);
        (void)ignored;
    }
    _exit(128 + signo);
}

static void die(const char *what)
{
    int error = errno;
    if (cancel_fd >= 0) {
        ssize_t ignored = write(cancel_fd, "!", 1);
        (void)ignored;
        dprintf(cancel_fd, "%s: %s\n", what, strerror(error));
    }
    dprintf(2, "sash: spec bridge: %s: %s\n", what, strerror(error));
    exit(125);
}

static char *path(const char *name)
{
    char *result;
    if (asprintf(&result, "%s/%s", job, name) < 0)
        die("allocate pathname");
    return result;
}

static int open_job(const char *name, int flags)
{
    char *filename = path(name);
    int fd = open(filename, flags, 0600);
    free(filename);
    if (fd < 0)
        die(name);
    return fd;
}

static void put(int fd, const void *data, size_t size)
{
    const char *bytes = data;
    while (size) {
        ssize_t n = write(fd, bytes, size);
        if (n < 0 && errno == EINTR)
            continue;
        if (n <= 0)
            die("write");
        bytes += n;
        size -= (size_t)n;
    }
}

static void field(int fd, const char *value)
{
    put(fd, value, strlen(value) + 1);
}

static void number(int fd, unsigned long value)
{
    char text[32];
    snprintf(text, sizeof(text), "%lu", value);
    field(fd, text);
}

static void copy(int input, int output)
{
    char bytes[65536];
    for (;;) {
        ssize_t n = read(input, bytes, sizeof(bytes));
        if (n < 0 && errno == EINTR)
            continue;
        if (n < 0)
            die("read");
        if (!n)
            return;
        put(output, bytes, (size_t)n);
    }
}

static void close_checked(int fd)
{
    if (close(fd) != 0)
        die("close");
}

static int reads_stdin(const char *tool, int argc, char **argv)
{
    if (strcmp(tool, "sash-convert") != 0)
        return 0;
    int input = 0;
    for (int i = 1; i < argc; ++i) {
        if (strcmp(argv[i], "-o") == 0) {
            if (++i == argc)
                return 0;
        } else if (strcmp(argv[i], "--annotate") == 0) {
            continue;
        } else if (argv[i][0] == '-') {
            return 0;
        } else {
            input = 1;
        }
    }
    return !input;
}

static int combined_output(void)
{
    struct stat out, err;
    if (fstat(1, &out) || fstat(2, &err))
        die("inspect compiler output descriptors");
    if (out.st_dev != err.st_dev || out.st_ino != err.st_ino)
        return 0;
    if (S_ISFIFO(out.st_mode) || S_ISSOCK(out.st_mode) || S_ISCHR(out.st_mode))
        return 1;
    long comparison = syscall(SYS_kcmp, getpid(), getpid(), KCMP_FILE, 1, 2);
    if (comparison < 0)
        die("compare shared compiler output descriptors");
    return comparison == 0;
}

int main(int argc, char **argv)
{
    int closed = 0;
    for (int fd = 0; fd < 3; ++fd) {
        if (fcntl(fd, F_GETFD) < 0) {
            if (errno != EBADF)
                die("inspect standard descriptors");
            closed = 1;
            if (open("/dev/null", fd ? O_WRONLY : O_RDONLY) != fd)
                die("reserve closed standard descriptor");
        }
    }
    const char *bridge = SASH_SPEC_BRIDGE;
    if (bridge[0] != '/') {
        errno = EINVAL;
        die("request directory is not absolute");
    }
    if (asprintf(&job, "%s/job.XXXXXX", bridge) < 0 || !mkdtemp(job))
        die("create request");
    cancel_fd = open_job("cancel", O_WRONLY | O_CREAT | O_EXCL);
    if (closed) {
        errno = EBADF;
        die("compiler descriptor tests must run on the compiler host");
    }
    struct sigaction action = {.sa_handler = cancel};
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGTERM, &action, NULL) || sigaction(SIGINT, &action, NULL) ||
        sigaction(SIGPIPE, &action, NULL) || sigaction(SIGALRM, &action, NULL))
        die("install cancellation");
    alarm(240);

    char *cwd = getcwd(NULL, 0);
    if (!cwd)
        die("getcwd");
    const char *tool = strrchr(argv[0], '/');
    tool = tool ? tool + 1 : argv[0];
    int request = open_job("pending", O_WRONLY | O_CREAT | O_EXCL);
    field(request, "sash-spec-1");
    field(request, tool);
    field(request, cwd);
    free(cwd);
    mode_t mask = umask(0);
    umask(mask);
    number(request, mask);
    number(request, (unsigned long)combined_output());
    number(request, (unsigned long)(argc - 1));
    for (int i = 1; i < argc; ++i)
        field(request, argv[i]);
    unsigned long envc = 0;
    while (environ[envc])
        ++envc;
    number(request, envc);
    for (unsigned long i = 0; i < envc; ++i)
        field(request, environ[i]);
    close_checked(request);

    int input = open_job("stdin", O_WRONLY | O_CREAT | O_EXCL);
    if (reads_stdin(tool, argc, argv))
        copy(0, input);
    close_checked(input);
    char *pending = path("pending"), *ready = path("request");
    if (rename(pending, ready) != 0)
        die("publish request");
    free(pending);
    free(ready);
    int notify = open(SASH_SPEC_BRIDGE "/ready", O_WRONLY | O_APPEND);
    if (notify < 0)
        die("open notification log");
    field(notify, strrchr(job, '/') + 1);
    close_checked(notify);

    char *result = path("result");
    const struct timespec delay = {.tv_nsec = 1000000};
    while (access(result, F_OK) != 0) {
        if (errno != ENOENT)
            die("wait for result");
        nanosleep(&delay, NULL);
    }
    free(result);
    int output = open_job("stdout", O_RDONLY);
    copy(output, 1);
    close_checked(output);
    output = open_job("stderr", O_RDONLY);
    copy(output, 2);
    close_checked(output);
    output = open_job("result", O_RDONLY);
    /* Three digits, newline, an overlength probe, and the C terminator. */
    char status[6] = {0};
    size_t size = 0;
    while (size < sizeof(status) - 1) {
        ssize_t n = read(output, status + size, sizeof(status) - size - 1);
        if (n < 0 && errno == EINTR)
            continue;
        if (n < 0)
            die("read status");
        if (!n)
            break;
        size += (size_t)n;
    }
    close_checked(output);
    char *end;
    long code = strtol(status, &end, 10);
    if (size < 2 || size > 4 || status[0] < '0' || status[0] > '9' ||
        code < 0 || code > 255 || end != status + size - 1 || *end != '\n') {
        errno = EPROTO;
        die("invalid status");
    }
    int done = open_job("done", O_WRONLY | O_CREAT | O_EXCL);
    close_checked(done);
    alarm(0);
    close_checked(cancel_fd);
    free(job);
    return (int)code;
}
