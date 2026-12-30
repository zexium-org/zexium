# Zexium task runner.
# Requires: just, cargo.

default:
    @just --list

# cargo check (workspace, all targets/features)
check *args:
    cargo check --workspace --all-targets --all-features {{ args }}

# clippy with -D warnings
clippy *args:
    cargo clippy --workspace --all-targets --all-features {{ args }} -- -D warnings

# format
fmt:
    cargo fmt --all

# format check (CI)
fmt-check:
    cargo fmt --all -- --check

# workspace tests
test *args:
    cargo test --workspace --all-features {{ args }}

# fmt-check + clippy + test
verify: fmt-check clippy test

# debug build via xtask (plugins, slang, dxc staging included)
build:
    cargo xtask build

# release build via xtask
build-release:
    cargo xtask build --release

# build and run
run:
    cargo xtask run

# xtask lint
lint:
    cargo xtask lint
