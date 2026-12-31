# Zexium task runner.
# Requires: just, cargo.

default:
    @just --list

# cargo check (workspace, all targets/features)
check *args:
    cargo check --workspace --all-targets --all-features {{ args }}

# clippy。CI (`just verify`) と同じ検査。
clippy *args:
    cargo clippy --workspace --all-targets --all-features {{ args }} -- \
        -W clippy::all \
        -W clippy::pedantic \
        -W clippy::nursery \
        -W clippy::cargo \
        -W clippy::unwrap_used \
        -W clippy::expect_used \
        -W clippy::panic \
        -W clippy::todo \
        -W clippy::unimplemented \
        -W clippy::allow_attributes \
        -W clippy::string_slice \
        -W clippy::unreachable \
        -W clippy::indexing_slicing \
        -D warnings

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
