# Third-party notices

## zapret2 (bol-van)

The `winws2` and `nfqws2` engines and the Lua runtime/presets are from
[bol-van/zapret2](https://github.com/bol-van/zapret2), MIT licensed.

## zapret v1 / tpws (bol-van)

The macOS `tpws` engine is built from
[bol-van/zapret](https://github.com/bol-van/zapret), MIT licensed. The macOS
build target (`make mac`) is upstream's own.

## Flowseal strategies

Strategy launchers, Lua presets, domain/IP lists and fake TLS/QUIC/STUN payloads
come from [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube),
MIT licensed. The release bundles `LICENSE.txt` with the upstream notices; the
same terms apply to the files copied into `resources/`.

## WinDivert

Windows builds bundle `WinDivert.dll` and `WinDivert64.sys` from the zapret2
release, which redistributes
[WinDivert](https://github.com/basil00/WinDivert) by Basil S. Hollis and
contributors. WinDivert is dual-licensed under LGPLv3 or GPLv2. It is included
unmodified. Source and license text:
<https://github.com/basil00/WinDivert>.

## tg-ws-proxy-rs

The Telegram bridge target embeds
[valnesfjord/tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs),
MIT licensed, a Rust port of
[Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy) (MIT).

## Go/Node/Rust dependencies

Rust crate licenses are recorded in `Cargo.lock`; frontend licenses in
`package-lock.json`. Tauri, React, Tailwind CSS, Lucide and qrcode.react are
MIT/Apache-2.0/ISC licensed as documented by their respective projects.
