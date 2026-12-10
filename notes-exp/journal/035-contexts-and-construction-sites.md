# Source contexts and exact scratch construction sites

**2026-12-01.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained contextual source facts on `cpp-current-main-integration`,
after direct source correspondence in `9a7e7d78`. This changes neither
source behavior nor the still-Janet schema-5 artifact.

## Context is not binding ownership

The existing lexical resolver now records a context for every identified
body, statement, declaration target, expression, arithmetic node and test.
It preserves real body metadata through the canonical structural-child
interface; inline wrapper/pipeline lists do not gain invented body nodes.
The function-definition statement belongs to its enclosing context, while
its body has the function's private owner.

An occurrence's context does not imply that every name it mentions belongs
there. A global read inside a capture still refers to global storage.
Likewise, private lexical ownership and function inputs are different facts:
each named function owns its `args`/A-E context, while nested captures and
predicate binders inherit that context. Main, EXIT and ERR have no named
function inputs. These facts follow actual call setup and capture lowering;
they are not a new capture-transport or private-lifetime inference.

Scratch construction records now retain the actual source node alongside
the existing diagnostic span. Multiple declarators in one statement link
to distinct target IDs; assignments, loop binders and command targets link
to their constructing statement. Source spellings still determine scratch
classification: an ordinary private name's qualified underscore prefix
does not make it scratch. Duplicate-construction diagnostic locations stay
unchanged.

## Focused proof

Two new cross-pass tests join actual source nodes, resolver records and
checked bindings. They distinguish two named input contexts, nested and
sibling captures, temporary predicate owners, seven scratch constructions,
and ordinary private names. The existing source-correspondence test also
compares the complete canonical node census against recorded contexts.

Five independent mutations compiled and failed the intended assertions:

| Mutation | Detected loss |
|---|---|
| Omit arithmetic occurrence recording | Incomplete context census |
| Give captures fresh input contexts | Lost enclosing function inputs |
| Give predicates fresh input contexts | Lost inputs independently of captures |
| Use the statement ID for every declaration target | Collapsed construction identities |
| Drop command-bound scratch IDs | Missing read-target construction link |

Every mutation was restored. The final source, ordinary compiler, runtime
archive and both locks match the seven frozen positive identities. The old
compiler has no retained-fact API; an API compilation failure against it is
not counted as behavioral negative evidence.

The exact two test fixtures also run through the real before/current CLI,
in native and C modes. All eight executions have independently expected
stdout, status zero and empty compiler/runtime stderr. Janet and emitted-C
bytes are identical on the same source paths. The initial scratch fixture
mistakenly used `read three _parts`, which the old compiler correctly rejects
as SB5057. The final fixture uses `str input=three; read "$input" _parts`;
only that legal fixture contributes to the preservation result.

## Gate and boundary

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13678 SKIPS=13` gate passes:
rows `7923752-7937429`, 6968 native and 6710 C checks, 13665 passing and
thirteen existing skips. The sweep took 373 seconds. Exact comparison with
baseline rows `7910074-7923751` finds no changed, added or retired identities
or statuses. The ordinary Rust runs pass 252/27/20 tests.
The resolver's structural descent was extracted into a small canonical-child
helper to meet the unchanged complexity rubric, rather than bypass it.
Publication uses ordinary commit/push hooks.

Evidence is retained in the session's
`files/cpp-contextual-source-facts-20261201/`, including final fixture
outputs, five compiled loss controls, frozen positive identities and the
exact gate comparison. The inventory now separates inherited named inputs
from fresh private ownership instead of describing positional context as
uniformly reset.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open:
explicit ordinary/contextual binding references, occurrence types,
mutability, actual private-entry initialization/lifetimes, call mappings,
roles/channels and provenance are not all retained yet. Neither this
increment nor the earlier runtime prerequisites constitute JSON,
independent-consumer or generated-code completion. Native main and the
original experiment/reference checkouts remain preserved.
