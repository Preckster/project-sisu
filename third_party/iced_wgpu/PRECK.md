<!--
Copyright (c) Preck.Dev

This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
-->

# `iced_wgpu` 0.14.0, with a change of ours

The crate as published on crates.io (MIT licence, [LICENSE](LICENSE), taken from Iced's tag 0.14.0), without its `Cargo.lock`. The workspace takes it in place of the published one (`[patch.crates-io]` in the root `Cargo.toml`).

## The change (issue #1221)

The published crate notices no lost graphics device (a driver that is updated or fails, a card that is taken away): the window stops being drawn. Here the compositor notes what `wgpu` says of its device, answers `present` with `SurfaceError::Lost`, takes a new adapter and device when Iced asks for the new surface, and makes the renderer again.

- `src/window/compositor.rs`: the change itself, and `loss`, with which `preck-shell --lose-card` destroys the device to try it.
- `src/window.rs`: `Surface` is the compositor's own, which knows its device.
- `src/engine.rs`, `src/lib.rs`: the number of the device, and no picture is copied to a lost one (the renderer is replaced only at the next `present`).
- An error that `wgpu` reports for a lost device is let pass; any other still ends the program.

Iced asks for the new surface with the old one still there, so it is configured at the next `present`: a window can have only one swap chain.

The commit that added the folder holds the crate unchanged; compare with it.
