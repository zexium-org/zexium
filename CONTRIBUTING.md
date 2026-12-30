# Environment Setup

## Linux (Arch Linux-based)

This assumes you are building on a modern Arch Linux-based distribution. Use the following command to install the necessary toolchain and libraries:

```sh
sudo pacman -S --needed base-devel git clang rustup luajit ffmpeg cmake pkgconf vulkan-headers
```

```sh
rustup default stable
```

> [!NOTE]
> If you prefer to use the system-provided `rust` package instead of `rustup`, install `rust` in place of the `rustup` command mentioned above.

## Windows

- Install MSYS2.
- Launch MSYS2 CLANG64 and run `pacman -Syu` to update the package database and core system (if the shell closes during this process, simply relaunch CLANG64).
- Run the following command within the CLANG64 environment to install all required dependencies:

```sh
pacman -S --needed git fish mingw-w64-clang-x86_64-luajit mingw-w64-clang-x86_64-clang mingw-w64-clang-x86_64-rust mingw-w64-clang-x86_64-ffmpeg mingw-w64-clang-x86_64-pkgconf mingw-w64-clang-x86_64-make mingw-w64-clang-x86_64-gcc-compat mingw-w64-clang-x86_64-vulkan-headers mingw-w64-clang-x86_64-cmake
```

> [!IMPORTANT]
> Zexium does not support MSVC. You must use the MSYS2 CLANG64 environment. 

> [!TIP]
> Setting the editor's integrated terminal to use `fish` within the MSYS2 CLANG64 environment can improve development efficiency.

## macOS

This has not been verified, as the maintainers do not currently have access to a macOS environment.
We welcome pull requests that verify build procedures for macOS or improve the documentation.

Cloning the Repository

```sh
git clone --recursive "https://codeberg.org/taisho-guy/Zexium.git"
```

> [!NOTE]
> If you cloned the repository without the `--recursive` flag, please run `git submodule update --init --recursive` inside the repository.

# Building

```sh
cargo xtask build --release
```

If the build fails, please open an issue and provide your environment details (OS, compiler version, and error logs).

# Repository Layout

| Path | Contents |
|---|---|
| `crates/api` | Contracts shared by the host and plugins (ABI, schema, traits) |
| `crates/core` | Document model, editing actions, project files and sessions |
| `crates/engine` | Rendering, audio, scripting and plugin loaders |
| `crates/media` | Decoding, encoding, scaling and frame caches |
| `crates/app` | GUI, MCP server, extensions and the audio plugin host |
| `plugins/{effect,object,decoder}` | Bundled plugins, one directory per plugin |
| `tools` | `xtask` and the shader build helpers |

A crate directory is named after its package without the `zexium-` prefix and without the category already expressed by its parent directory.

Keep source files at around 500 lines. Split by responsibility into child modules, and keep unit tests in `tests.rs`.

# Development Rules

## Mark incomplete pull requests as [WIP]

Please prefix the title of any pull request with `[WIP]` until it reaches a quality suitable for merging.

We encourage creating pull requests even for unfinished work, whether to confirm the direction or to receive early feedback.

## Self-Documenting Code and Commenting Policy

- Express the intent of your code through naming and type structures; avoid comments that merely describe what the code is doing.
- In general, comments in code intended for merging are restricted to the following:
  -  Safety Justification (`// SAFETY:`): The rationale for memory safety and lifetimes when using `unsafe` blocks, raw pointer operations, or manual memory management.
  - Technical Rationale ("Why"): Explanations for design choices that are not apparent from the code structure alone—for example, workarounds for hardware- or OS-specific issues.
  - Documentation comments for public APIs (`///`, `//!`).

## Formatting and Static Analysis

Before committing changes or opening a pull request, please run the following commands to ensure consistent formatting and resolve any warnings:

```sh
cargo fmt --all
```

```sh
cargo clippy --all-targets -- -D warnings
```

```sh
cargo test
```

> [!NOTE]
> If you modify C++ code, please also ensure that it is formatted according to `clang-format` and is free of compiler warnings (using `-Wall -Wextra -Wpedantic`).

# Issues, Pull Requests, and Licensing

-  Templates are provided for issues and pull requests; please fill out the required information and follow the template structure.
- By submitting a contribution to this repository, you agree that your contribution will be licensed under the repository's license (see the `LICENSE` file).
