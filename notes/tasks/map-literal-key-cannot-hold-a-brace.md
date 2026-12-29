title: "A map's literal key cannot contain `}` or `{`, but a runtime key can"
status: open
priority: P3
kind: bug
component: [sash]
rc: known

# A map's literal key cannot contain `}` or `{`, but a runtime key can

Found 2026-10-04 while fixing the arithmetic braced-body scanner
(`scan_arith_braced_var`). Not that bug — a separate, narrower one in the
same family, filed rather than fixed so the fix stayed surgical.

## The divergence

A map key is just a string. One built at runtime may contain a brace, and
reads back correctly:

```sh
map m=([k]=v); str k2="a}b"; echo ${m[$k2]}     # compiles
```

A key *written as a literal* may not — neither in the declaration nor in the
read:

```sh
map m=(["a}b"]=v)        # SB4031: must use the [key]=value form
map m=([a}b]=v)          # SB4014: expected expression
echo ${m["a}b"]}         # SB4057: unterminated `"` string
echo ${m["a{b"]}         # SB4057: unterminated `${`
```

`${m["a]b"]}` **does** work, because `balanced_subscript_close` skips quoted
spans — so the subscript scanner is already quote-aware. The failure is one
level out: whatever finds the end of the outer `${ … }` body in the main
lexer counts braces without tracking quotes.

## Why it is low priority

The two halves are consistently broken, so no program can observe an
inconsistency *today*: a brace-bearing key cannot be declared, so there is
nothing for the read to fail to find. It becomes observable the moment the
declaration side is fixed, or if `keys`/`read` ever lands such a key in a map
that source then wants to name literally.

## Shape of the fix

Same as the arithmetic one: route the outer `${ … }` body scan through
`crate::parse::expr::balanced_close`, which is quote-aware and generic over
`[] {} ()`. Check the declaration parser's key scan in the same pass — fixing
only the read would turn a consistent restriction into a real divergence.

Needs specs on both sides, and a check of what bash does with
`m["a}b"]` before committing to accepting it at all; "reject it loudly in
both places" is also a coherent answer and may be the better one, since a
brace in a key is unreadable whatever the parser thinks.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the premise has drifted, and this is now a defect
against an implemented rule. Under DD80's operand-word keys (DG 2026-11-24),
`m["a}b"]=w` stores and `"$m["a}b"]"` reads back w, and `${m["a]b"]}` works.
But `${m["a}b"]}`, quoted or unquoted, fails with SB4057 "unterminated `"`
string", although DD80 R3 desugars `$a[K]` to `${a[K]}` and R1/R3 share one
key grammar; the text also wrongly says the string is "never closed". `map
m=([a}b]=v)` gives SB4014.

The "Why it is low priority" section is now false: a brace-bearing key can be
written (by element assignment or a runtime key) and read with `$m[...]`, so
the braced-read failure is observable. Quoted keys in map literals (`map
m=(["ab"]=v)`) get a misleading SB4031; that belongs to
bug-map-literal-drops-elements.

FLAG for DG: DD80 (lines 45-48) leaves the `[KEY]=VALUE` literal-entry grammar
unchanged. May literal-entry keys hold braces (accept, or reject loudly)? The
braced-read side is no longer a choice under DD80 R1/R3.
