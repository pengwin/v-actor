# v-actor Justfile
# Usage: just <recipe>

set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]
set shell := ["bash", "-c"]

# Set the default recipe
default: lint test

# List available recipes
@list:
    just --list

# Build the project
build:
    cargo build

# Build with release profile
build-release:
    cargo build --release

# Run tests
test:
    cargo nextest run

# Run tests with coverage using cargo-llvm-cov
coverage:
    cargo llvm-cov nextest --all-features --open

# Format code
fmt:
    cargo fmt --all

# Check if code is formatted correctly
fmt-check:
    cargo fmt --all -- --check

# Run tests with valgrind
valgrind:
    cargo valgrind test

# Run lint
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Run all checks in CI
ci: fmt-check lint test

# Generate documentation
docs:
    cargo doc --no-deps --document-private-items

# Open documentation in browser
docs-open:
    cargo doc --no-deps --document-private-items --open

# Watch code and run checks on change (requires cargo-watch)
watch:
    cargo watch -x lint -x test -x "lint --all-targets --all-features"

# Clean build artifacts
clean:
    cargo clean

# Valgrind by test
valgrind-test:
    #!/bin/bash
    set -e
    tests=$(cargo test -- --list --format=terse | grep ': test' | awk '{print $1}' | sed 's/:$//')
    for test in $tests; do
        cargo valgrind test $test -- --show-output
    done

# Examples running
example-axum-server:
    cargo run --bin axum-server --release

example-reqwest-client:
    cargo run --bin reqwest-client --release

example-goose-load-test:
    cargo run --bin goose-load-test --release -- -u 100 -t 2m --report-file ./.artifacts/report.html