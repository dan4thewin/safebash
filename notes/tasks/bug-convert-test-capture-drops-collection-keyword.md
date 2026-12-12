title: "bug: sash-convert drops a capture's collection keyword when it rewrites the enclosing test"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash-convert]
depends: []
gates:
  - "ad2, ad3, ad4, ad8, ad9 and ad10 keep `array a;` inside the capture"
  - "converted ad2, ad3, ad4, ad9 and ad10 compile and print what bash prints, in both backends"
  - "ad1, ad5, ad7 and ad11, which no test rewrite touches, are unchanged"
  - "spec/convert.sh pins one `[ … ]` row and one `[[ … ]]` operator-fix row, each red under a reversion"

## What

Fixed on `sash-convert-713`, journal
[713.03](../journal/713.03-test-operands-and-inner-patches.md). Initial
collection patches are included in every enclosing subtree render, not
left to be discarded behind its whole-node replacement. `cv713.23`-`.28`
pin rewritten and unrewritten captures, regex/operator composition and the
retained loud numeric boundary. Converted executable rows pass both
backends and both annotation settings; the grouped source reversion turns
the targeted cases red. Full gate: 14464 identities, 18 new, zero failures.

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
[ "$(a[0]=1; echo ${a[0]})" = 1 ] && echo y
```

(ad2) converts to `[[ "$(a[0]=1; echo ${a[0]})" == 1 ]] && echo y` with no
`array a;`, which fails SB5068 at 4:7 and 4:20. Every whole-node rewrite of a
test does the same:

- ad3: `if [ -z "$(a[0]=1; echo ${a[0]})" ]; then echo empty; else echo set; fi`
- ad4: `while [ -z "$(a[0]=1; echo ${a[0]})" ]; do echo loop; done; echo out`
- ad8: `[ "$(a[0]=1; echo ${a[0]})" -eq 1 ] && echo y`
- ad9: `[[ "$(a[0]=1; echo ${a[0]})" = 1 ]] && echo y`, the DD#118 `=` to `==` rewrite
- ad10: `[[ "$(a[0]=1; echo ${a[0]})" =~ [-1] ]] && echo y`, the regex-dash rewrite

## Controls (e2471a1c)

- ad1, `x=$(a[0]=1; echo ${a[0]})`, converts to
  `x=$(array a; a[0]=1; echo ${a[0]})` and prints `1`.
- ad5 (`[[ "$(…)" == 1 ]]`), ad7 (`test "$(…)" = 1`) and ad11
  (`[[ "$(…)" -eq 1 ]]`) are not rewritten and keep the keyword.
- With `array a;` inserted by hand, ad2 prints `y`, ad3 `set`, ad4 `out`, and
  ad9 and ad10 `y`, in both backends.

## Cause

`convert_test_command` (sash-convert/src/convert.rs:1385-1479) renders the
test with `render_children` and replaces the whole node on each rewrite path:
numeric (1411), `[ ]` to `[[ ]]` (1439), regex dash (1456) and the DD#118
operators (1468). `CollectionPass::finish` inserts the keyword inside the
capture as a separate patch (`Patch::insert_at(at, "array a; ")`, 3408). The
function's own doc (1380-1384) says a whole-node replacement and a patch
inside that node cannot both be applied, and here the inner insertion is lost.

ad8 and ad11 also leave `-eq` inside `[[ ]]`, which is SB5019, without a
`# MANUAL:` marker. That half is owned by bug-convert-output-fails-to-compile;
its row nb1 shares `try_numeric_comparison`'s whitespace split
(convert.rs:1586-1609).

Journal 701:7-11 said this fault would be filed with
bug-convert-prefix-line-misplaced, which now references this task; it never
was. It escapes gate 2 of the done bug-convert-no-collection-keyword.
