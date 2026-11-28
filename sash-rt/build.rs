fn main() {
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo target architecture");
    let os = std::env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
    let width = std::env::var("CARGO_CFG_TARGET_POINTER_WIDTH").expect("Cargo pointer width");
    let endian = std::env::var("CARGO_CFG_TARGET_ENDIAN").expect("Cargo target endianness");
    let (jump_source, jump_abi) =
        match (arch.as_str(), os.as_str(), width.as_str(), endian.as_str()) {
            ("x86_64", "linux", "64", "little") => ("csrc/setjmp.S", "SASH_JUMP_X86_64"),
            ("aarch64", "linux", "64", "little") => ("csrc/setjmp-aarch64.S", "SASH_JUMP_AARCH64"),
            _ => panic!("unsupported runtime target: {arch}/{os}/{width}/{endian}"),
        };
    // Recompile the vendored Plan 9 engine when any C source *or header*
    // changes. The `cc` crate emits rerun-if-changed for the .c files it
    // compiles, but not for #included headers (e.g. regexp9.h, which
    // defines Reprog). Without this, editing a header silently links a
    // stale object (DD#63: the Reprog.nsub field was missed this way).
    for f in [
        "csrc/regcomp.c",
        "csrc/regexec.c",
        "csrc/regaux.c",
        "csrc/heap4.c",
        jump_source,
        "csrc/regcomp.h",
        "csrc/regexp9.h",
        "csrc/lib9.h",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    cc::Build::new()
        .file("csrc/regcomp.c")
        .file("csrc/regexec.c")
        .file("csrc/regaux.c")
        .file("csrc/heap4.c")
        .file(jump_source)
        .define(jump_abi, None)
        .include("csrc")
        .flag("-Wno-sign-compare")
        .flag("-Wno-unused-parameter")
        .flag("-fno-stack-protector")
        .flag("-ffunction-sections")
        .flag("-fdata-sections")
        .compile("plan9regexp");
}
