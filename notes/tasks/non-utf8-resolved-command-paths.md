title: "A command first found at a path that is not UTF-8 is refused"
status: done
outcome: decided
priority: P3
kind: compiler
component: [sash, sash-trace, sash-cpp, spec]
depends: []
gates:
  - "DG chooses how the IR and the manifest carry a path that is not UTF-8 (the FLAG below)"
  - "such a command compiles and runs in both backends, and `--emit-ir`, `--manifest` and the embedded manifest carry its path without loss, or DG keeps SB5011's refusal"
  - "sash-trace accepts the IR form; the C++ consumer's branch records the change"
  - "cli.116 becomes the positive case, red on journal 738's binary"

# A command first found at a path that is not UTF-8 is refused

## Decided, journal 739: SB5011's refusal stays

DG ruled on the paths a program runs: *"I think strictness is justified:
only UTF-8 and no newlines."* DD#23 rules 8 and 9 make that the contract,
so neither the IR nor the manifest needs a form for a path that is not
UTF-8, and cli.116 stays the refusal case. A first match whose path is not
UTF-8, is illegible, or passes through `..` is SB5011, and no later match
is taken. Its message now gives the reason, and the advice names a
directory with a plain path. The analysis below is kept as found.

## As found

DG, 2026-12-25: "if the OS treats a path as legal, I see no reason to
demure". Journal 738 applies that to every path argument and to PATH
itself, which `sash` now reads as bytes: a PATH directory whose name is not
UTF-8 no longer hides the rest of PATH (cli.115). One consequence is left.
When the first match for a command lies under such a directory, `sash`
refuses it with SB5011, naming the path and advising a UTF-8 directory
earlier in PATH (cli.116). Taking a later match instead would run a
different program from the one the shell finds. The same holds under
`--sysroot` when the path inside the image is not UTF-8; a sysroot whose
own name is not UTF-8 works (cli.117).

The refusal exists because the resolved head is text from resolution on:
`PathSearch::Found` holds a `String`, which replaces the command's word in
the checked program and reaches every artifact.
- The native binary and `--emit-c` could carry the bytes without loss; C
  literals already escape bytes.
- `--emit-ir` writes it as a command's `name`, an exec target's `path` and
  an entry of `external_dependencies`, in "one UTF-8 JSON document"
  (`docs/IR.md`, DD#104). sash-trace and the C++ consumer read that.
- `--manifest` and the embedded `.sash_manifest` write it as text, and
  DD#109 rule 3 makes non-UTF-8 data in an embedded section an extraction
  error.

FLAG for DG: carrying the bytes changes the IR contract and DD#109 rule 3,
so the representation is a consequential fork:

1. **Keep the refusal.** Nothing changes. It needs a command whose first
   match lies under such a directory, and the diagnostic names the remedy,
   but it still demurs on a path the OS accepts.
2. **A tagged byte form in the IR (recommended).** A path stays a JSON
   string when it is UTF-8; otherwise it becomes `{"bytes": "<hex>"}` in
   its place, under a new IR version. A consumer that does not know the
   form fails on its type rather than using a lossy name. The checked
   program carries the head as bytes. The manifest carries them as
   [the newline bug](bug-manifest-splits-newline-path.md)'s ruling has it,
   and DD#109 rule 3 admits them.
3. **Every path as bytes.** Each path-valued IR field is always hex or a
   byte array. Uniform, but no path in the IR stays readable.
