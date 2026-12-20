# safebash

**sash** compiles **safebash**, a deliberately constrained, Bash-derived
language, into static Linux executables. The language combines shell-style
commands and pipelines with static types, explicit input validation and
checked command failures.

safebash is not a drop-in Bash replacement. It omits shell `eval`,
implicit word splitting and other difficult-to-analyze shell behavior.
Strings, integers, typed arrays and maps have explicit rules rather than
Bash's context-dependent coercions.

The compiler is written in Rust and uses Cranelift for native code
generation. Executables link a runtime with no libc dependency;
external commands remain separate dependencies on the target system.

## Take the tour

**[A Tour of safebash](docs/tour/README.md)** introduces the language through
complete programs and recorded output, including deliberate failures.

With presenterm and `mk` installed, `mk -p 1 tour` opens the interactive
version, where each snippet can be compiled and run.

## A small example

Use `.sb` for safebash source files. Save this example as `total.sb`:

```bash
int total=0
while readline line {
    attest line (( amount = line ))
    (( total += amount ))
}
echo Total: $total
```

Input from `readline` starts tainted. `attest` validates each line as a
signed 64-bit integer and binds the converted value to `amount`. Invalid
input aborts before a total is printed.

These checks are not a sandbox or a proof that a validation predicate is
correct. Programs retain their operating-system permissions. Forced reads
(`:!`) and `--no-taint` bypass taint protection; they do not validate data.
Compilation alone does not sign a binary or make it tamper-evident.

## Build and run

**x86-64 and AArch64 Linux** are supported as compiler hosts and native
output targets, in all four same-architecture/cross-compilation combinations.
The language and toolchain are under active development.

Building requires stable Rust, a C development toolchain, and `ld`.
From the repository root, build the separate runtime workspace, then the
compiler and Rust tools:

```bash
(cd sash-rt && cargo build --release) &&
cargo build --workspace --release
```

Alternatively, with Plan 9-style [mk](https://github.com/sgrankin/mk)
installed, use `mk -p 1 build`.

Compile and run the example:

```bash
export PATH="$PWD/target/release:$PATH"
sash total.sb -o total
printf '12\n30\n' | ./total
```

This prints `Total: 42`. By default, linking uses the runtime archive in the
compiler's build checkout; `--runtime-lib=FILE` selects another.
Cross builds select `--target=aarch64` or `--target=x86_64` and require an
explicit matching runtime archive and `--linker=PROGRAM`.
See [sash(1)](docs/sash.1) for the explicit tool contract.

For existing Bash scripts, `sash-convert` assists migration:

```bash
sash-convert --annotate script.bash -o converted.sb
```

Review the generated source and its `MANUAL`/`CHECK` annotations before
compiling it with `sash converted.sb -o converted`.

Run `sash --help` for compiler options. `--manifest` lists external
command dependencies, and `--extract` retrieves embedded source.

## Independent C++ target

The in-tree [C++17 runtime and transpiler](sash-cpp/README.md) provides a
separate target, not a replacement for the native compiler or `--emit-c`.
Its [independent Rust consumer](sash-cpp/transpiler/README.md) reads checked
[JSON IR12](docs/IR.md) and emits source-shaped C++ against that runtime.
The capability manifest defines the supported subset; native-only tracing,
generated signals, ERR recovery attempts, isolated `$(exec f)` captures and
named function parameters are not implied by inclusion.
Component builds and tests have their own targets under `sash-cpp/`.
[Adoption and acceptance](notes/journal/724-cpp-main-adoption.md) are recorded
separately from the remaining language and platform work.

## License

Except where otherwise noted, this project is licensed under the
[GNU GPL version 3 only](LICENSE).
The [sash-rt runtime](sash-rt/LICENSE) additionally carries the
[GCC Runtime Library Exception 3.1](COPYING.RUNTIME), allowing eligible
compiled programs to be distributed under other licenses.
Third-party components retain their own licenses.
The software comes without warranty; see the license for its terms.
