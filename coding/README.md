# Coding Experiments

This directory contains small, tracked Z80 programs used to investigate TVC
hardware and emulator behavior. Keep generally useful source experiments here;
game-specific port code belongs in the standalone `tvc-ports` repository.

Write assembled CAS, TOML, BIN, screenshots, and other generated results under
the ignored `target/coding/` directory rather than committing them.

`hwscroll-chunky.asm` is a TVC-native R12/R13 hardware-scroll demo inspired by
Kevin Thacker's CPC examples
([forum thread](https://forum.cpcwiki.eu/t/hardware-scrolling-help/488)). The
CPC `scroll.zip` / `hwscroll_info.zip` downloads unpack under the gitignored
`tmp/hwscroll/` tree; they are reference material, not a drop-in TVC port.
It auto-scrolls as soon as `RUN` finishes; the border flashes each frame.
Click the Screen pane before using O/P/Q/A/Space or the cursors.

[lib/z80macros.inc](lib/z80macros.inc) is a macro library for 16-bit moves,
arithmetic, and unrolled block instructions; pass `-I coding/lib` to
`rtvc-asm` and `INCLUDE "z80macros.inc"`. See
[info/assembler.md](../info/assembler.md#macros).

[lib/tvc3ch_adsr.inc](lib/tvc3ch_adsr.inc) is Béla Szalontai's
three-channel music player with volume decay (MIT, from his 2024 TVC sound
package), ported to rtvc-asm for the
[music editor plan](../.agents/plans/music-editor.md).
[tvc3ch-adsr-demo.asm](tvc3ch-adsr-demo.asm) plays a song until ESC; the
song is `song.inc` from an `-I` directory (songs are not tracked here),
packed by `rtvc-mus3` from the player's row format:

```bash
cargo run --bin rtvc-mus3 -- song.txt -o path/to/songdir/song.inc
cargo run --bin rtvc-asm -- --format cas -I coding/lib -I path/to/songdir coding/tvc3ch-adsr-demo.asm -o target/coding/song.cas
```

[lib/tvcmus0.inc](lib/tvcmus0.inc) is the Tier 0 music and effects player
of the music editor plan: one tone channel driven from the firmware's 50 Hz
interrupt, so it plays beside BASIC or a game for about 3% of the CPU.
[tvcmus0-demo.asm](tvcmus0-demo.asm) plays
[music/tier0-demo.mus](music/tier0-demo.mus) (keys 1-3 effects, M music,
ESC back to BASIC with the music playing, Q stop):

```bash
cargo run --bin rtvc-mus0 -- coding/music/tier0-demo.mus -o target/coding/tier0/song.inc
cargo run --bin rtvc-asm -- --format cas -I coding/lib -I target/coding/tier0 coding/tvcmus0-demo.asm -o target/coding/tier0-demo.cas
```

Compile numbered BASIC sources with `rtvc-basic`, and Z80 helper sources with
`rtvc-asm --format cas`:

```bash
mkdir -p target/coding
cargo run --bin rtvc-basic -- coding/crtc-register-explorer.bas -o target/coding/crtc-register-explorer.cas
```

`rtvc-tocas` compiles the same sources to sibling `.cas` files:

```bash
cargo run --bin rtvc-tocas -- coding/crtc-register-explorer.bas coding/crtc-register-explorer.asm
```
