title: "Tour: show that every function must be called (SB5116)"
status: open
priority: P4
kind: docs
component: [repo]
rc: want
depends: []
gates:
  - "`docs/tour/tour.md` gains a section beside \"Every variable is read\" in which a function nothing calls is refused with SB5116, with the remedy"
  - "`mk -p 1 tour-doc` passes and its render of `docs/tour/README.md` is committed"

# Tour: every function is called

[Journal 730](../journal/730-every-function-is-called.md) added SB5116
(DD86 rule 6). Every function must be reached through a chain of call sites
from the top level, EXIT or ERR. The tour teaches the sibling rule for
variables, SB5050, under "Every variable is read", but says nothing about
functions. Neither `docs/sash.1` nor the GUIDE documents either rule, so the
tour is the one place the gap shows. The tour already compiles clean under
SB5116: journal 730's `mk -p 1 tour-doc` found 75 snippets and no
mismatches.

I filed this during the merge to main rather than widening it (journal 730,
"Merged to main").
