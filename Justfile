set positional-arguments

default:
    @just --list

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

build package="":
    #!/usr/bin/env bash
    set -euo pipefail
    selection=(--workspace)
    if [[ -n "$1" ]]; then selection=(-p "$1"); fi
    rtk cargo build "${selection[@]}" --release

lint package="":
    #!/usr/bin/env bash
    set -euo pipefail
    selection=(--workspace)
    if [[ -n "$1" ]]; then selection=(-p "$1"); fi
    rtk cargo clippy "${selection[@]}" --all-features --all-targets
    if [[ -z "$1" ]]; then
        just lint-arch
    fi

# Dylint layout and test-style lints (rust_dylints repository); see AGENTS.md.
lint-arch *args:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v cargo-dylint >/dev/null || { echo 'Install: cargo install cargo-dylint dylint-link --locked' >&2; exit 1; }
    major="$(cargo dylint --version | awk '{print $2}' | cut -d. -f1)"
    (( major >= 6 )) || { echo 'cargo-dylint >= 6 is required: cargo install cargo-dylint dylint-link --locked' >&2; exit 1; }
    # Dylint lints warn by default; -D warnings makes a violation fail the recipe.
    RUSTFLAGS="${RUSTFLAGS:-} -D warnings" cargo dylint --all --workspace -- --all-targets --all-features "$@"

test package="":
    #!/usr/bin/env bash
    set -euo pipefail
    selection=(--workspace)
    if [[ -n "$1" ]]; then selection=(-p "$1"); fi
    rtk cargo nextest run "${selection[@]}" --release --no-tests warn

# Model checking with loom: the tests behind `cfg(loom)`, in their own target directory
# because the flag rebuilds every dependency.
test-loom package="v-core":
    #!/usr/bin/env bash
    set -euo pipefail
    RUSTFLAGS="${RUSTFLAGS:-} --cfg loom" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}/loom" \
        rtk cargo nextest run -p "$1" --release -E 'test(loom_)'

# nextest does not execute documentation tests.
test-doc package="":
    #!/usr/bin/env bash
    set -euo pipefail
    selection=(--workspace)
    if [[ -n "$1" ]]; then selection=(-p "$1"); fi
    rtk cargo test "${selection[@]}" --doc --release

# Benchmarks (criterion): actor activation and message throughput. Arguments go to criterion,
# for example a filter: `just bench throughput`.
bench *args:
    cargo bench -p v-actor --bench runtime -- "$@"

run package="axum-server" *args:
    #!/usr/bin/env bash
    set -euo pipefail
    package="$1"
    shift
    rtk cargo run -p "$package" --release -- "$@"

# Coverage report through cargo-llvm-cov.
coverage:
    cargo llvm-cov nextest --all-features --open

# API documentation, private items included.
docs *args:
    cargo doc --no-deps --document-private-items "$@"

# Check the Lean 4 proofs of the verified crates.
verify:
    cd verification && lake build

# Regenerates `verification/<Crate>.lean` of a verified crate with Charon and Aeneas, from the
# binaries in `AENEAS_DIR` (default `../.aeneas`) and the nightly they need (`CHARON_TOOLCHAIN`).
# `v-verified-cluster` takes the directory entry of `v-verified-core` into its own output, so
# cluster proofs build without `VVerifiedCore`.
extract crate:
    #!/usr/bin/env bash
    set -euo pipefail
    aeneas_dir="$(realpath "${AENEAS_DIR:-../.aeneas}")"
    toolchain="${CHARON_TOOLCHAIN:-nightly-2026-11-25}"
    include=()
    if [[ "$1" == "v-verified-cluster" ]]; then include=(--include 'v_verified_core::directory::_'); fi
    out="$PWD/target/aeneas"
    mkdir -p "$out"
    llbc="$out/${1//-/_}.llbc"
    RUSTUP_TOOLCHAIN="$toolchain" PATH="$aeneas_dir:$PATH" CARGO_TARGET_DIR="$out" \
        "$aeneas_dir/charon" cargo --preset=aeneas "${include[@]}" --dest-file "$llbc" -- -p "$1"
    "$aeneas_dir/aeneas" -backend lean -dest verification "$llbc"

example-axum-server:
    just run axum-server

example-reqwest-client:
    just run reqwest-client

example-goose-load-test:
    just run goose-load-test -u 20 -t 10s --report-file ./.artifacts/report.html
