title: "Converted `cd`, `exit` and `exec` redirections inside a command substitution act on the whole program"
status: open
priority: P2
kind: bug
component: [sash-convert]
rc: want
depends: []
gates:
  - "`cd1` and `cd3` keep the caller's working directory in both backends, or the compiler rejects their converted text"
  - "`ex2` and `ex3` print `[a]` and `after`, or the compiler rejects their converted text"
  - "`fd1` keeps stderr after the substitution, or the compiler rejects its converted text"
  - "`sub1`, `um1`, `tr1`, `sh1`, `xp2` and `pl3` stay loud"
  - "no conversion that is loud on the base becomes silent"
  - "round-trip specs (convert, compile, run, compare with bash) fail before the repair and under its reversion"

# Converted `cd`, `exit` and `exec` redirections inside a command substitution act on the whole program

Found while filing journal 698's follow-ups. Silent, with the same converted
text and output on `89213fc5` and after journal 698, for both converters and
compilers, in both backends (`--no-taint`).

The sibling [capture-writes task](bug-convert-capture-writes-persist.md) has
the same cause for variable writes. `cd3` is the common script-directory
idiom, so this is probably the most widely reachable of the silent
converter faults measured so far.

## Measured

| Id | Bash | Bash output | Converted |
|---|---|---|---|
| `cd3` | the script-directory idiom, then `echo hi > out.txt`, run from `work/` | writes `work/out.txt` | **writes `bin/out.txt`** |
| `cd1` | `d=$(cd / && pwd)`, then `pwd` | `/`, then the original directory | **`/` twice** |
| `ex3` | `x=$(echo a; exit 0)`, then two `echo`s | `[a]`, `after` | **nothing; exit 0** |
| `ex2` | `ex3` with `exit 3` | `[a]`, `after` | **nothing; exit 3, no diagnostic** |
| `fd1` | `x=$(exec 2>/dev/null; echo a)`, then a failing `ls` and `echo after` | `[a]`, ls's error, `after` | **`[a]`; exit 2, no diagnostic** |

In `fd1` the converted program's own abort message also goes to
`/dev/null`.

```sh
# cd3: bin/c3.sh, run as `bash ../bin/c3.sh` from a sibling directory work/
here=$(cd "$(dirname "$0")" && pwd)
echo hi > out.txt

# cd1
d=$(cd / && pwd)
echo "$d"
pwd

# ex3 (ex2 is the same with exit 3)
x=$(echo a; exit 0)
echo "[$x]"
echo after

# fd1
x=$(exec 2>/dev/null; echo a)
echo "[$x]"
ls /nonexistent-zz
echo after
```

`cd3` converts to:

```sh
arg0=$(- arg 0); attest arg0 [[ -n $arg0 ]]  # MANUAL: tighten this predicate — sash-convert cannot know what $0 must look like
here=$(cd "$(dirname "$arg0")" && pwd)
attest here [[ $here =~ ^[\w./\-]+$ ]]  # auto: directory component
echo hi > out.txt
```

The converter recognises the idiom to choose that attest, but not its
working-directory effect. The other rows convert unchanged apart from
`# ATTEST:` comments.

Other process state in a substitution is already loud with both converters
and must stay so:

```sh
(cd / && pwd)                       # sub1: MANUAL marker, SB4014
x=$(umask 077; echo a)              # um1: SB5011
x=$(trap "echo bye" EXIT; echo a)   # tr1: MANUAL marker, SB4043
f() {                               # sh1: SB5011
  y=$(shift; echo "$1")
  echo "$y $1"
}
f a b
x=$(export ZQ=1; echo a)            # xp2: MANUAL marker, SB5011
echo a | cd /                       # pl3: SB4022
```

## Cause

Bash runs a command substitution in a subshell, so `cd`, `exit` and
`exec` redirections inside it end with it. Sash's semantics are deliberate
and different. `cd` is legal in a capture body (DD86, journal 444). A
capture runs in the same process with no rollback, and `exit` stays terminal
(DD88). An `exec` that only redirects does not replace the process, so its
descriptors persist.

DD38's coercion table already names the treatment for bash's directory
isolation: save and restore the working directory around the body. DD57
moved bash conversion into the converter. The converter applies neither
that coercion nor a rejection to `$( )` bodies; it does reject `( … )`.

## Repair options

To decide when the task is worked:

- **`cd`.**
  - (a) DD38's save and restore around the body. Sash has no
    descriptor-based way to save the working directory. A `pwd` text save
    is a tainted capture and fails if the directory is renamed or removed.
    This may need a language or runtime facility, which is DG's decision.
  - (b) Loud: a `# MANUAL:` marker plus a form the compiler rejects, as
    `( … )` already gets.
  - (c) For the script-directory idiom only, a cwd-neutral equivalent. It
    must keep `pwd`'s logical path; a `realpath`-style rewrite resolves
    symlinks, as `pwd -P` does.
  - Lean: (b), plus (c) if an exact equivalent exists.
- **`exit`.** Bash ends only the substitution; sash ends the program.
  Dropping a trailing `exit 0` is faithful. No other status has a faithful
  spelling, because a capture body cannot return a status (DD86,
  2026-11-06). Lean: loud, with the `exit 0` drop optional.
- **`exec` redirections.** Moving the redirection onto the body's remaining
  commands is faithful. Lean: loud first.

A `# MANUAL:` marker alone is a comment and compiles, so it is not enough.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c. Silent: cd1 prints "/" twice; cd3's binary writes
bin/out.txt where bash writes work/out.txt; ex3 prints nothing with rc 0; ex2
exits rc 3; fd1 prints "[a]" with rc 2 and no diagnostic. Loud as recorded:
sub1 MANUAL+SB4014, um1 SB5011, tr1 MANUAL+SB4043/SB5011, sh1 SB5011, xp2
MANUAL+SB5011, pl3 SB4022.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 has refused
all five silent rows' converted text since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed in journal 716. `cd1` and `cd3` keep an `&&` list in the capture
and draw SB5113 "not a `&&` list", at 1:5 and 2:8. `ex2`, `ex3` and `fd1`
keep a `;` list and draw "not a statement list" at 1:3. Each is the only
diagnostic, with and without taint. That meets each gate's "or the
compiler rejects" branch.
[convert-capture-hoisting](convert-capture-hoisting.md) then owns
faithfulness through `$(exec f)`: the child's `cd`, `exit` and `exec`
redirections end with it, as in bash's subshell
([journal 714](../journal/714-captures-hold-one-producer.md)). For
captures, that makes repair option (a)'s working-directory facility
unnecessary.

An in-process hoist would stay silent. At 755ab7be under `--no-taint`,
`fn f { cd / && pwd }` with `str d=$(f)` prints `/` twice, and
`fn f { echo a; exit 0 }` with `str x=$(f)` prints nothing and exits 0, in
native and C. An `exec 2>/dev/null` in a function that `$(f)` calls
persists too.

`ex2` also needs status handling. `$(exec f)` is implicitly checked, so the
child's `exit 3` would fail the parent's check where bash ignores it. A
faithful hoist emits `$(- exec f)`. Today `$(- f)` on that void `f` draws
SB4076 ("returns nothing, so `-` has nothing to discard"). DD139 and
[capture-exec-fork](capture-exec-fork.md) now say that `$(- exec f)` must
not. Since journal 725 it does not: with that `f`, `x=$(- exec f)` gives
`[a]` through `${x:!}`, leaves 3 in `$?`, and the program goes on to print
`after`, in native and C. The plain `$(- f)` still draws SB4076.

DD139 leaves no capture bodies. That supersedes the Cause's "`cd` is legal
in a capture body (DD86, journal 444)" and the repair options' "a capture
body cannot return a status". `cd` in a function that `$(f)` calls
persists (DD139 rule 5).

The loud rows stay loud:
- `um1`, `tr1`, `sh1` and `xp2` are lists, which rule 2 refuses.
- Their commands stay rejected inside a function. Hoisted, at 755ab7be,
  `umask`, `export` and `shift` draw SB5011 and `trap` SB4043.
- `sub1` and `pl3` are not captures.
