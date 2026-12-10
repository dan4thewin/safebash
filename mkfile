RT=sash-rt
SASH=sash
CONVERT=sash-convert
EXPAND=sash-expand
RTSRC=`ls sash-rt/src/*.rs | tr '\n' ' '`
CSRC=`ls sash-rt/csrc/*.c sash-rt/csrc/*.S sash-rt/csrc/*.h | tr '\n' ' '`

build:V: $RT/target/release/libsash_rt.a $RT/target/trace/release/libsash_rt.a target/release/sash-regex target/release/sash-getopt
	(cd $SASH && cargo build --release) &&
	(cd $CONVERT && cargo build --release) &&
	(cd $EXPAND && cargo build --release)

target/release/sash-regex: sash-rt/csrc/sash-regex.c sash-rt/csrc/regcomp.c sash-rt/csrc/regexec.c sash-rt/csrc/regaux.c
	mkdir -p target/release
	cc -O2 -o target/release/sash-regex sash-rt/csrc/sash-regex.c sash-rt/csrc/regcomp.c sash-rt/csrc/regexec.c sash-rt/csrc/regaux.c -I sash-rt/csrc

target/release/sash-getopt: sash-getopt/sash-getopt.c
	mkdir -p target/release
	cc -O2 -o target/release/sash-getopt sash-getopt/sash-getopt.c

$RT/target/release/libsash_rt.a: $RTSRC $RT/Cargo.toml $RT/build.rs $CSRC
	(cd $RT && cargo clean -p sash-rt 2>/dev/null; cargo build --release)

# Trial DD#138: the debug runtime `sash --trace` links.
$RT/target/trace/release/libsash_rt.a: $RTSRC $RT/Cargo.toml $RT/build.rs $CSRC
	(cd $RT && cargo clean -p sash-rt --target-dir target/trace 2>/dev/null; cargo build --release --features trace --target-dir target/trace)

test:V: build regex-test runtime-abi-test sash-getopt-test spec-gate-test status
	(cd $SASH && cargo test --release) &&
	(cd $CONVERT && cargo test --release) &&
	(cd sash-expand && cargo test --release)

regex-test:V:
	cc -O0 -o /tmp/sash_test_regex sash-rt/csrc/test_regex.c sash-rt/csrc/regcomp.c sash-rt/csrc/regexec.c sash-rt/csrc/regaux.c -I sash-rt/csrc
	/tmp/sash_test_regex

target/release/runtime-abi-test: contrib/runtime-abi-test.c contrib/runtime-abi-test.S $RT/target/trace/release/libsash_rt.a
	mkdir -p target/release &&
	cc -O2 -ffreestanding -fno-stack-protector -fno-pie -c contrib/runtime-abi-test.c -o target/release/runtime-abi-test-c.o &&
	cc -c contrib/runtime-abi-test.S -o target/release/runtime-abi-test-s.o &&
	ld -static --gc-sections -z noexecstack -o target/release/runtime-abi-test target/release/runtime-abi-test-c.o target/release/runtime-abi-test-s.o $RT/target/trace/release/libsash_rt.a

runtime-abi-test:V: target/release/runtime-abi-test
	bash contrib/runtime-abi-test.sh target/release/runtime-abi-test

sash-getopt-test:V: target/release/sash-getopt
	bash contrib/test-getopt.sh

spec-gate-test:V:
	python3 -B contrib/spec-gate-check.py &&
	python3 -B contrib/qemu-spec-check.py --host

spec:V: build
	bash spec/run.sh

# The spec gate (contrib/gate.sh): unit tests, then the static checks, one full
# sweep and the spec.db checks against your predictions. Nonzero on any
# mismatch. Predict first, e.g. `NEW=12 mk gate` for six new dual-mode specs.
# A pass regenerates the status block from the gate's own sweep; keep that
# chained with && so it cannot mask a failing gate (journal 518).
# gate-static runs only the static checks (seconds, no build).
gate:V: test
	bash contrib/gate.sh &&
	bash contrib/status-update.sh

gate-static:V:
	bash contrib/gate.sh --static

# Uses explicitly prepared compiler/runtime/guest artifacts; ordinary mk gate
# remains the separate compiler-host gate and owns its managed status block.
gate-qemu gate-aarch64:V:
	test -n "$SASH_QEMU_CONFIG" &&
	python3 -B contrib/qemu-spec.py "$SASH_QEMU_CONFIG"

qemu-spec-test:V:
	test -n "$SASH_QEMU_CONFIG" &&
	python3 -B contrib/qemu-spec-check.py "$SASH_QEMU_CONFIG"

clean:V:
	(cd $RT && cargo clean)
	(cd $SASH && cargo clean)
	(cd $CONVERT && cargo clean)

fmt:V:
	(cd $SASH && cargo fmt --check)
	(cd $CONVERT && cargo fmt --check)

lint:V:
	(cd $SASH && cargo clippy -- -D warnings)
	(cd $CONVERT && cargo clippy -- -D warnings)

# Coverage. All the fiddly parts (forcing a real instrumented rebuild, the
# canary that proves it, and the SASH_RELEASE_DIR contract with spec/run.sh)
# live in contrib/coverage.sh — the previous recipes set `SASH=`, which
# spec/run.sh does not read, and used `$PWD`, which inside a mkfile is a mk
# variable that expands empty. Both measured the wrong binary silently.
# lcov detail goes to target/coverage/ (survives cov-reset, which only drops
# target/release) so `mk cov-db` can triage by function afterwards. The summary
# table names thin FILES; only the lcov names thin LINES, and it cannot be
# regenerated once cov-reset has dropped the covmap.
cov:V:
	bash contrib/coverage.sh --lcov target/coverage/base.lcov

cov-branch:V:
	bash contrib/coverage.sh --branch --lcov target/coverage/branch.lcov

cov-unit:V:
	bash contrib/coverage.sh --with-unit --lcov target/coverage/unit.lcov

# The 100% target is the UNION of spec-test and unit-test reachability, across
# functions, lines AND branches (DG, 2026-09-19). Unit tests are allowed to
# bypass the layers a spec must go through, which is what makes the
# should-never-run ICE guards measurable at all — no source text reaches them.
# `cov` and `cov-branch` are spec-only and will report those guards cold; read
# this target, not those, when judging progress against the target.
cov-union:V:
	bash contrib/coverage.sh --branch --with-unit --lcov target/coverage/union.lcov

# Rank uncovered lines by function, joining the lcov against the indexnudge
# index. Reads the UNION lcov deliberately: the 100% target is the union of
# spec- and unit-test reachability, so ranking a queue off the spec-only run
# lists ICE guards that no source text can reach as if they were work.
# Run `mk cov-union` first — `mk cov-branch` does not write union.lcov.
cov-db:V:
	python3 contrib/covdb.py target/coverage/union.lcov coverage.db

# Is coverage.db's per-line data still about THIS tree?  Every row is keyed by
# (file, line), so one commit that renumbers a measured file makes the cold-line
# ranking point at the wrong code while the aggregate percentages stay right.
# Run this before ranking; nonzero exit means rebuild.
cov-stale:V:
	python3 contrib/covdb.py --check coverage.db

cov-rpt:V:
	(cd $SASH && cargo llvm-cov report --release)

# Focused remeasure: did THIS snippet flip THAT branch? `mk cov-branch` answers
# "where are we" in ~40 minutes; this answers "does my candidate spec reach the
# arm I aimed it at" in under a second, which is the actual inner loop of
# closing branches one at a time. Run `mk cov-probe-build` once first, and
# `mk cov-reset` when done.
#   bash contrib/cov-probe.sh sash/src/validate.rs:1985 'int x=0; (( x-- ))'
cov-probe-build:V:
	bash contrib/cov-probe.sh --build

# Runtime coverage. sash-rt is a separate workspace and a separate concern
# from `mk cov` (which ignores it); contrib/rt-coverage.sh explains why it
# needs its own driver.
rt-cov:V:
	bash contrib/rt-coverage.sh

rt-cov-branch:V:
	bash contrib/rt-coverage.sh --branch --lcov target/coverage/rt-branch.lcov

# Undo a runtime coverage run: drop the instrumented archive and rebuild.
rt-cov-reset:V:
	rm -rf $RT/target/release target/rt-coverage
	mk build

# Undo a coverage run. `mk build` alone does NOT: cargo-llvm-cov passes
# -Cinstrument-coverage through a RUSTC_WRAPPER, so cargo's fingerprint never
# sees it and the instrumented artifacts look fresh. Leaving them in place
# means a slower sash that drops default_*.profraw wherever it runs.
cov-reset:V:
	rm -rf target/release
	rm -f default_*.profraw target/*.profraw
	mk build

complexity:V:
	sqlite3 .indexnudge-rust.db "SELECT cyclomatic AS cc, name, file||':'||start_line AS where_ FROM symbols WHERE kind IN ('function','method') AND cyclomatic IS NOT NULL AND file LIKE 'sash/src/%' ORDER BY cyclomatic DESC LIMIT 20;"

status:V:
	bash contrib/status-update.sh

install-hooks:V:
	git config core.hooksPath .githooks
	echo "git hooks installed (.githooks/). To uninstall: git config --unset core.hooksPath"

check:V: lint test complexity

tour-helpers:V: build
	mkdir -p target/tour &&
	target/release/sash docs/tour/tour.sb -o target/tour/tour &&
	target/release/sash docs/tour/check.sb -o target/tour/check &&
	target/release/sash docs/tour/sash-snippet.sb -o target/tour/sash-snippet

tour:V: tour-helpers
	target/tour/tour

tour-doc:V: tour-helpers
	target/tour/check --render
