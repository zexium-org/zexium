<h1 align="center">Zexium</h1>

<p align="center"><a href="https://zexium.org"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-solid/globe.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-solid/globe.svg?color=%231f2328"><img alt="Official Sites" src="https://api.iconify.design/fa7-solid/globe.svg?color=%231f2328"></picture></a> · <a href="https://github.com/zexium-org/zexium"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-brands/github.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-brands/github.svg?color=%231f2328"><img alt="Repo" src="https://api.iconify.design/fa7-brands/github.svg?color=%231f2328"></picture></a> · <a href="https://github.com/zexium-org/zexium-sdk"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-solid/code.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-solid/code.svg?color=%231f2328"><img alt="SDKs" src="https://api.iconify.design/fa7-solid/code.svg?color=%231f2328"></picture></a> · <a href="https://github.com/zexium-org/zexium-locales"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-solid/language.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-solid/language.svg?color=%231f2328"><img alt="Translations" src="https://api.iconify.design/fa7-solid/language.svg?color=%231f2328"></picture></a> · <a href="https://github.com/zexium-org/zexium-branding"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-solid/palette.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-solid/palette.svg?color=%231f2328"><img alt="Branding" src="https://api.iconify.design/fa7-solid/palette.svg?color=%231f2328"></picture></a> · <a href="https://taisho-guy.zulipchat.com/join/lz2ljlwmnz2xridgihuprspg/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.iconify.design/fa7-brands/zulip.svg?color=%23e6edf3"><source media="(prefers-color-scheme: light)" srcset="https://api.iconify.design/fa7-brands/zulip.svg?color=%231f2328"><img alt="Zulip" src="https://api.iconify.design/fa7-brands/zulip.svg?color=%231f2328"></picture></a></p>

<p align="center">A cross-platform video editing software focused on performance and expressive power.</p>

## Roadmap

We are currently in the process of organizing dependencies.

## How to Download

Please visit the [official website](https://zexium.org).

## SDK

For information regarding plugin ABIs, GPU resources, callbacks, and build/deployment procedures, please refer to the [SDK documentation](sdk/README.md).

## How to Build

Please refer to [CONTRIBUTING.md](CONTRIBUTING.md).

## Technologies Used

Zexium is implemented in the Rust programming language.

| Component | Crate Used |
|---|---|
| GUI | [contixion](https://github.com/zexium-org/contixion) |
| Compositing | [ngpu](https://github.com/zexium-org/ngpu) |
| Shaders | [Slang](https://shader-slang.org/) |
| ECS | [Shipyard](https://github.com/leudz/shipyard) |
| Asynchronous Processing | [tokio](https://tokio.rs/) |
| Decoding/Encoding | [FFmpeg](https://ffmpeg.org/) |

## Derivation

| Project | Developer | Location | Engine | Status |
| --- | --- | --- | --- | --- |
| Zexium | [taisho-guy](https://github.com/taisho-guy) | [GitHub](https://github.com/zexium-org/zexium) | [ngpu](https://github.com/zexium-org/ngpu) | ✅️ Fork of NeoUtl |
| NeoUtl | [taisho-guy](https://codeberg.org/taisho-guy) | [Codeberg](https://codeberg.org/TeamNeoUtl/NeoUtl) | wgpu | ❌️ Development ended |
| AviQtl | [taisho-guy](https://codeberg.org/taisho-guy) / [GT-610](https://codeberg.org/GT610) | [Codeberg](https://codeberg.org/TeamNeoUtl/NeoUtl/src/branch/aviqtl) | Qt Quick | ❌️ Development ended |
| Freya-NLE | [GT-610](https://github.com/GT-610) | [GitHub](https://github.com/GT-610/AviQtl-Plus) | wgpu | ✅️ Fork of AviQtl |
| MacUtl | [Ren9618](https://github.com/Ren9618) | [GitHub](https://github.com/Ren9618/MacUtl) | wgpu | ⚠️ Fork of NeoUtl |

## How to Contribute

For pull requests, please refer to [Getting Started with Contributing](https://codeberg.org/taisho-guy/Zexium/issues/53).

For bug reports, suggestions, discussions, etc., please create an [issue](https://codeberg.org/taisho-guy/Zexium/issues).

Please follow the provided templates for both pull requests and issues. Please use Japanese.

## Special Thanks

| Project Name | License | Reference/Inspiration |
| --- | --- | --- |
| [AviUtl](https://spring-fragrance.mints.ne.jp/aviutl/) | Proprietary | GUI and conceptual structure |
| [NiVE3](https://www.nive.jp/) | GPLv3 | Implementation design |

> No source code or other materials have been taken from these projects.

## License

This program is free software: you can redistribute it and/or modify it under the terms of the GNU Affero General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU Affero General Public License for more details.

You should have received a copy of the GNU Affero General Public License along with this program. If not, see <https://www.gnu.org/licenses/agpl.html>.
