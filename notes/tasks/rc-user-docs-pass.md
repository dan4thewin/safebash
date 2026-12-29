title: "Bring the user-facing documentation to the release candidate"
status: open
priority: P3
kind: docs
component: [repo]
rc: want
depends: []
gates:
  - "The tour, README and sash.1 describe the language as the language-changing `rc: blocker` tasks leave it; `mk -p 1 tour-doc` passes and its render of `docs/tour/README.md` is committed"
  - "sash.1 points a reader to the tour for the language, beside the README and GUIDE"
  - "The release candidate carries release notes that list its known issues, the open `rc: known` tasks"

# Bring the user-facing documentation to the release candidate

[Journal 748](../journal/748-what-the-release-candidate-needs.md) tiered the
backlog for the first release candidate and found no task that owns its user
documentation.

The [tour](../../docs/tour/README.md) is the only user-facing description of
the language. `docs/sash.1` says it "describes the compiler command, not the
full language", and its SEE ALSO names the README and GUIDE but not the tour.
The GUIDE describes the architecture, the
[specification outline](../../docs/SPEC-outline.md) is a draft, the
[specification document](specification-document.md) is `rc: post`, and the
DDs are the authority.

Thirteen blockers change the language or its semantics, among them the
retirement of command groups and the refusals of consumed compound
statements, pointless statements and `exec` inside a capture. Do this pass
after they land. `mk -p 1 tour-doc` compiles every tour snippet, so a
snippet that uses a retired form fails mechanically; prose that describes
one does not.

No release notes or changelog exist. Journal 748's query lists the
`rc: known` tasks.

[tour-every-function-is-called](tour-every-function-is-called.md) owns the
tour's SB5116 section.
