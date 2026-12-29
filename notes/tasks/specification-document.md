title: "The specification document (built from the DDs + spec work)"
status: open
priority: P3
kind: docs
component: [repo]
rc: post
depends: []
gates:
  - "DECIDE: the logical ordering and id scheme (the current DD numbering is chronological, not logical)"
  - "DECIDE: generated/derived vs authored — and what mechanically checks it against the DDs and specs"
  - "Every normative statement traces to a DD and to at least one spec test; the inverse query (clauses with no test) is answerable"
  - "SUBSET.md's failure mode cannot recur: no claim survives in the document that the specs contradict"
  - "The regex dialect write-up is carried in, each claim re-verified against the binary: DG's engine posture, byte-oriented matching, the supported and unsupported surface, and each divergence from Bash with its spelling"

# The specification document

DG (2026-09-07): *"there will ultimately be a specification document, presumably
with a logical ordering and id scheme, built from the DD and spec work."*

Recorded now — not to start it, but so nearby work stops optimising for the
wrong shape. It is the missing consumer that several loose ends point at.

## Why this changes decisions already in flight

- **`spec-db-clause-text`** gates on "nothing reads the `clauses` table, so is
  the text worth writing?" This is the answer: the clause text is an *input*
  to the specification document. But the **keying is provisional** — clause ids
  today mirror spec test ids, which are DD-numbered by *chronology*, not by
  logic. So author text freely; do not build tooling that assumes
  `clause_id == test id` forever, and expect a re-keying step.
- **spec `chk` ids** are a flat global namespace that has already needed a
  de-collision pass (`decollide-spec-chk-ids`). A logical id scheme in the
  document does not have to replace them — a mapping is enough — but the
  document's ids should not inherit the chronological accident.

## The precedent that must not repeat

`SUBSET.md` was exactly this document's ancestor, hand-maintained in parallel
prose. It drifted: it claimed non-colon coercion sash does not do and listed
dropped `:=`/`:+` forms as supported. DG's verdict was **"worse than useless"**,
and it was deleted 2026-08-29, with `notes/decisions/` repointed as the subset
authority (AGENTS.md still says so).

The lesson is not "don't write a spec document" — it is that a normative
document which is not **mechanically tied** to the DDs and the specs will drift,
and a drifted specification is worse than none, because people trust it.

So the load-bearing gate is the second one: whatever the authoring model,
something must fail loudly when the document and the implementation disagree.
The spec suite is already that oracle for behavior (4034 passing across three
backends); the document needs to hang off it rather than beside it.

## Open questions (all DG's)

1. **Ordering.** By language surface (lexical → expansion → commands → control
   flow → functions → types → taint), by DD dependency order, or by the
   existing spec-file split? The DDs are chronological, so some re-ordering is
   unavoidable.
2. **Id scheme.** Hierarchical section ids (`§4.2.1`), stable opaque ids, or
   keep DD-derived ids with a logical index over them? Stability matters most
   if specs cite them.
3. **Generated or authored?** Generated from DD frontmatter + clause text is
   drift-proof but reads like a database dump; authored prose reads better and
   drifts. A middle path — authored prose with generated normative clauses and
   a checked test↔clause table — is likely, but it is a real decision.
4. **What is normative?** The DDs decide behavior; the specs demonstrate it.
   If the document is normative, the DDs become its rationale; if it is
   descriptive, the DDs stay authoritative. This determines what a conflict
   *means*.
5. **Scope.** Language reference only, or also the taint model, error model
   (DD#70) and the runtime/ABI surface?

## Material retained from the former man page

On 2026-11-11 DG approved replacing the mixed `sash(1)` manual with a
compiler-command reference, while preserving its useful language material
for this effort. The complete former page remains in Git at
[`7e8150b5:docs/sash.1`](https://github.com/dan4thewin/safebash/blob/7e8150b5e038c2c969d253cc66b5354aa7e404f1/docs/sash.1).
Retrieve it with:

```sh
git show 7e8150b5e038c2c969d253cc66b5354aa7e404f1:docs/sash.1
```

This is a source-material map, not another specification or a certification
of the old prose. Line ranges refer to that frozen revision, not the current
command manual.

| Former section | Lines | Reuse boundary |
|---|---:|---|
| Redirection | 349-444 | Retain the syntax inventory; reconcile failure handling with current decisions and delivery. |
| Test operators | 445-586 | Retain the operator explanations; check current typing, consumption and regex contracts. |
| String escapes | 587-695 | Useful lexical examples; verify each context rather than importing Bash escape rules. |
| EXIT/ERR handlers | 696-773 | Recent material agrees with shipped DD128 cause-based routing, including `exit N` and `fail 0`. |
| Special values, status and process latches | 774-847 | Separate current behavior from accepted-but-pending capture-entry changes. |
| Functions and tail recursion | 848-888 | Integrate with the current void/status/integer return-kind rules. |
| Regex dialect and quoting | 889-1134 | Required by gate 5; apply the corrections below and the regex write-up section. |

Known exclusions and corrections from the assessment:

- Do not carry forward the `read` flags, `mapfile` or `echo -n` survey
  (220-348), its old BUGS catalogue (1160-1253), or the retired diagnostic
  entries. DD99's shipped interface uses flagless `read`/`readline` and
  `echo`/`write`. DD131's scratch/accumulation policy is now implemented and
  accepted; do not copy the former replacement-fill contract.
- The regex additions preamble wrongly says Bash does not accept counted
  repetition. A Bash control accepts `^a{2}$`; do not reproduce that claim.
- At the assessment, the whole-subject anchor promise contradicted the
  [anchor bug](bug-regex-line-anchors.md), including global-match resumption.
  That repair is delivered in journal 642: use DD39/DD63's corrected
  subject boundaries, not the historical faulty behavior or a new multiline flag.
- The regex interior-NUL restriction (1066-1099) is instead a
  [deliberately documented limitation](limitation-regex-stops-at-interior-nul.md):
  matching stops at the first NUL although scalar storage retains the suffix.
- DD132's runtime-pattern proof and regex text/Boolean model is implemented
  and accepted. DD39's literal-regex precompilation/cache delivery remains
  pending; validation-before-use does not supply compiled-program reuse.

Use safebash for the language, sash for the compiler, and `.sb` for source
examples. Journal 623 records the manual refresh. This preservation does not
select the specification's organization, IDs, authoring model or authority,
and the effort remains deferred.

## The regex dialect write-up

DG, 2026-12-12, asked whether the regex docs had disappeared in a rewrite:
"if gone, it should probably go into the spec doc writeup task". They had.
[docs-regex-dialect-writeup](docs-regex-dialect-writeup.md) delivered them as
the manual's REGULAR EXPRESSIONS section (c1447640, 2026-09-13; DG's
group-repeat addition in 4fe07a28), and the compiler-reference rewrite
(c15d14b3, journal 623) removed it. Gate 5 makes carrying it a requirement of
this document, not just an optional source.

What survives covers use, not the dialect. docs/SPEC-outline.md §15 states the
surface tersely, the tour's regular-expressions chapter teaches use, and
docs/sash.1 LIMITATIONS keeps only the interior-NUL boundary. Only the former
section (7e8150b5:docs/sash.1, lines 889-1134) carries:

- DG's posture (DD39, 2026-09-11): Rob Pike's Plan 9 regexp, chosen on faith
  in its author, with POSIX compliance not a goal; and, as the old text put
  it, a Thompson NFA with no backtracking, so match time is linear in the
  subject;
- byte-oriented matching: `.` consumes one byte, not one character
  (`é =~ ^..$` is true);
- the divergences from Bash, each with its spelling: `\1` and `\b` match the
  literal characters `1` and `b`; POSIX bracket classes are unsupported; there
  is no non-capturing group and no empty alternative (both SB5023);
- the counted-group rejection and its engine reason (SB5023,
  [regex-counted-group](regex-counted-group.md));
- the quoting rules for unquoted patterns.

Rechecked 2026-12-12 at 74505000, the old POSIX-class entry needs correcting.
It says `[[:alpha:]]` "silently fails to match rather than being rejected",
read as a bracket expression followed by the literal `:]`. Quoted, it does
fail silently, in the `match` builtin too, but the literal that follows is
`]`: `'^[[:alpha:]]$'` matches `a]` and not `x`. Unquoted, it now fails to
parse, because DD59's addendum reads a doubled `[[`/`]]` in a word as a test
delimiter, and the diagnostic names the wrong cause
([bug-doubled-bracket-in-word-misdiagnosed](bug-doubled-bracket-in-word-misdiagnosed.md)).
The old Quoting subsection gives a space, `#` and `((` as reasons to quote
([regex-literal-double-paren](regex-literal-double-paren.md)), but not a
doubled bracket. Re-verify every claim against the binary when carrying it,
as the original task's gate required.

## Related

- `spec-db-clause-text` — the requirement text, and the `spec/clauses.sql`
  fragility (231 clause texts exist only inside the binary `spec.db`).
- `decollide-spec-chk-ids` (done) — why the current id namespace is flat.
- `dd70-error-model-contract-spec` — an error-model contract already headed in
  this direction.
- `docs/GUIDE.md` — the public architecture overview; not normative.
- `docs-regex-dialect-writeup` (done) — the regex write-up that gate 5 carries.
- `bug-doubled-bracket-in-word-misdiagnosed` — the unquoted-bracket diagnostic
  the regex write-up has to account for.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: docs/SPEC-outline.md exists (journal 630, published in
ff090665), but journal 630 says it does not close this task. Status `deferred`
becomes open.

FLAG for DG: the DECIDE gates (ordering and id scheme, authoring model,
normativity) have no recorded answer; spec-db-clause-text waits on the id
scheme.
