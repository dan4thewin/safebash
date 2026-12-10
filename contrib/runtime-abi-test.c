#include <setjmp.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/auxv.h>

typedef int (*save_fn)(jmp_buf);
typedef void (*jump_fn)(jmp_buf, int);
extern void __longjmp_chk(jmp_buf, int);
extern int exercise_jump(jmp_buf, int, save_fn, jump_fn);

extern int64_t sash_argc;
extern int64_t sash_trace_begin(void), sash_trace_end(void);
extern int64_t sash_trace_part(int64_t, const void *, int64_t);
extern char **sash_argv, **sash_envp;
extern int64_t sash_write(int64_t, const void *, int64_t);
extern int64_t sash_is_regex(const void *, int64_t);
extern void *sash_alloc(size_t);
extern void _start(void);
const size_t sash_heap_size = 1024 * 1024;

static int initialized;
static unsigned char *initial_allocation;
static int equal(const char *, const char *);

__attribute__((constructor(101))) static void startup_first(void)
{
    initialized = initialized == 0 ? 1 : -1;
}

__attribute__((constructor(102))) static void startup_second(void)
{
    if (initialized != 1 || getauxval(AT_ENTRY) != (uintptr_t)_start ||
        getauxval(AT_EXECFN) == 0 ||
        !equal((const char *)getauxval(AT_EXECFN), sash_argv[0]) ||
        getauxval(AT_PAGESZ) == 0 ||
        getauxval(AT_HWCAP) == 0 || getauxval(AT_NULL) != 0 ||
        getauxval((unsigned long)-1) != 0) {
        initialized = -1;
        return;
    }
    initial_allocation = sash_alloc(16);
    *initial_allocation = 42;
    initialized = 2;
}

static int equal(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

int64_t main(void)
{
    static const char ok[] = "runtime-abi: ok\n";
    static const char exhausted[] = "runtime-abi: regex allocation follows\n";
    save_fn saves[] = {setjmp, _setjmp};
    jump_fn jumps[] = {longjmp, __longjmp_chk};
    int values[] = {0, 7, -9};
    jmp_buf env;

    if (sash_argc != 2 || !sash_argv || !sash_argv[0] || !sash_envp)
        return 2;
    if (initialized != 2 || !initial_allocation || *initial_allocation != 42)
        return 9;
    if (equal(sash_argv[1], "oom")) {
        sash_alloc(sash_heap_size + 1);
        return 3;
    }
    if (equal(sash_argv[1], "regex-oom")) {
        sash_alloc(sash_heap_size - 512);
        if (sash_write(2, exhausted, sizeof exhausted - 1) != sizeof exhausted - 1)
            return 4;
        sash_is_regex("a", 1);
        return 3;
    }
    if (!equal(sash_argv[1], "0") && !equal(sash_argv[1], "1"))
        return 2;
    /* Trial DD#138: linked against the trace runtime, whose startup step
       selects fd 99; the runner checks the record arrived. */
    if (equal(sash_argv[1], "1")) {
        sash_trace_begin();
        sash_trace_part(-1, "abi", 3);
        sash_trace_end();
    }
    for (size_t s = 0; s < sizeof saves / sizeof saves[0]; s++)
        for (size_t j = 0; j < sizeof jumps / sizeof jumps[0]; j++)
            for (size_t v = 0; v < sizeof values / sizeof values[0]; v++)
                if (exercise_jump(env, values[v], saves[s], jumps[j]))
                    return 6;

    /* Reuse the live engine after jumps; a leaked program exhausts this heap. */
    for (int n = 0; n < 4096; n++)
        if (sash_is_regex("(", 1) != 0 || sash_is_regex("^a+$", 4) != 1)
            return 8;
    return sash_write(1, ok, sizeof ok - 1) == sizeof ok - 1 ? 0 : 7;
}
