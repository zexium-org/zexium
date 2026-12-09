set positional-arguments

lua := "luajit tools/main.lua"

default:
    @just --list

prepare:
    {{ lua }} prepare

build mode="Release" version="0.0.0" codename="Unstable":
    {{ lua }} build {{ quote(mode) }} {{ quote(version) }} {{ quote(codename) }}

run *args:
    {{ lua }} run "$@"

check *args:
    {{ lua }} check "$@"

clean scope="build":
    {{ lua }} clean {{ quote(scope) }}

fmt:
    {{ lua }} fmt

export *args:
    {{ lua }} export "$@"
