#!/usr/bin/env bash
# Linux engineering checks on disposable stores. Does not sign off a release.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${ANYSEEK_SRC:?Set ANYSEEK_SRC to the pinned AnySeek checkout}"
pin=8b535a7e8d305b1b6c3fbe81070b7c4589690eba
if [[ $(git -C "$ANYSEEK_SRC" rev-parse HEAD) != "$pin" ]] || ! git -C "$ANYSEEK_SRC" diff --quiet HEAD; then
    echo "Expected an unmodified pinned AnySeek checkout" >&2
    exit 1
fi
if [[ -n $(git status --porcelain) ]]; then
    echo "Record the intended Origence changes in a clean checkout before comparing builds" >&2
    exit 1
fi
git rev-parse HEAD
unset ORIGENCE_TEST_ANYSEEK_URL ORIGENCE_TEST_ANYSEEK_API_KEY PYTHONOPTIMIZE
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
peer_target="${PEER_TARGET:-$PWD/target/pilot-anyseek}"
cargo +1.99.1 build --locked --manifest-path "$ANYSEEK_SRC/Cargo.toml" --target-dir "$peer_target" \
    --no-default-features --bin anyseek_server -j 2
peer=$(realpath "$peer_target/debug/anyseek_server")
python3 -m unittest discover -s evals/pilot
node --disable-warning=ExperimentalWarning --test tools/daily_evidence.test.mjs tools/plugin-hook.test.mjs
cargo test --locked -j 2 --all-targets --no-fail-fast
# Repeat the tests that use a native archive with an isolated standalone peer.
# One test database at a time per peer, like --cargo-tests. Individual tests
# still race writers. daily_check also races two hosts against the same peer.
for case in "local automatic_preference_in_mixed_evidence" "memory-consolidation preferences::" "skill-workflow cli_pinned_asset"; do
    read -r target filter <<< "$case"
    RUST_TEST_THREADS=1 python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run \
        cargo test --locked -j 2 --test "$target" "$filter"
done
cargo build --locked --release --bin origence -j 3
bin=$(realpath "${CARGO_TARGET_DIR:-target}/release/origence")
sha256sum "$bin" "$peer"

python3 tools/anyseek_smoke.py --embedded --binary "$bin"
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --binary "$bin"
python3 tools/knowledge_review_smoke.py --binary "$bin"
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run python3 tools/knowledge_review_smoke.py --binary "$bin"
python3 tools/private_archive_smoke.py --binary "$bin"
python3 tools/private_archive_smoke.py --binary "$bin" --anyseek-binary "$peer"
python3 tools/private_archive_smoke.py --binary "$bin" --paired-backup
python3 tools/private_archive_smoke.py --binary "$bin" --anyseek-binary "$peer" --paired-backup
# Keep both cold-start results, including a failed first attempt.
status=0
python3 evals/pilot/daily_check.py --binary "$bin" --backend embedded || status=1
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run \
    python3 evals/pilot/daily_check.py --binary "$bin" --backend external || status=1
exit "$status"
