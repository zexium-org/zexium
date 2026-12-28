# Zexium task runner. Recipes delegate to scripts/build.lua (ngpu方式).
# Requires: just, lua (or luajit), cargo. Set LUA=luajit to override.

lua := env_var_or_default("LUA", "lua")

default:
    @just --list

# cargo check (workspace, all targets/features)
check *args:
    {{ lua }} scripts/build.lua check {{ args }}

# clippy with -D warnings
clippy *args:
    {{ lua }} scripts/build.lua clippy {{ args }}

# format
fmt:
    {{ lua }} scripts/build.lua fmt

# format check (CI)
fmt-check:
    {{ lua }} scripts/build.lua fmt-check

# workspace tests
test *args:
    {{ lua }} scripts/build.lua test {{ args }}

# fmt-check + clippy + test
verify: fmt-check clippy test

# debug build via xtask (plugins, slang, dxc staging included)
build:
    {{ lua }} scripts/build.lua build

# release build via xtask
build-release:
    {{ lua }} scripts/build.lua build-release

# build and run
run:
    {{ lua }} scripts/build.lua run

# xtask lint
lint:
    {{ lua }} scripts/build.lua lint
