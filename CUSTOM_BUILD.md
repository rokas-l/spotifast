# This custom build

A personal build of [Spotifast](https://github.com/crmne/spotifast) by
[Carmine Paolino](https://github.com/crmne), based on 0.19.0, made for
Windows 11. Everything not listed here is upstream's work. It is not an
official release and is not supported by the upstream project: report problems
with this build here, not there.

`AGENTS.md`, `CONTRIBUTING.md`, `PACKAGING.md` and the files in `.github/` and
`docs/` come from upstream and describe that project.

## What it adds

- **Dynamic** in Settings → Appearance takes its colours from the playing
  cover, blending from one song to the next, with a vibrance slider.
- **Backgrounds** behind the whole window:
  - Still: Plain, Cover gradient, Album cover.
  - Moving: Starry night, Sunset sky, Aurora, Sakura, Sakura dusk, Palm beach,
    Ocean sunset, Misty pines, Above the clouds, Rainy city.
  - Following the mouse: Cursor light, Constellation, Snowy mountains,
    Fireflies.
  - Dimming, frame rate and quality are adjustable. Moving backgrounds run at
    half the rate behind other windows, and stop while Spotifast is minimized
    or covered.
  - The painted scenes are pictures in `assets/backdrops/`, with light movement
    drawn over them. `rainy_city.ps1` and
    `drawn_scenes.ps1` there draw four of them; `scenes.py` made the others in
    Blender, with `add_sun.ps1` painting the sun into two. The app uses and needs neither.
- **Music only** (F8): a quiet view with just the playing song.
- **22 Spotify-style EQ presets** in Settings → Equalizer.
  The ten-band fits target the six Spotify reference frequencies. The response
  between those frequencies may differ.
- **An equalizer for Soloist on Windows.** Upstream offers none there. This
  build plays Soloist on a spare silent output, shapes that sound, and plays
  the result on the output you chose. It needs an output nobody hears, such as
  [VB-Audio Cable](https://vb-audio.com/Cable/) or an unused Voicemeeter
  input. `SPOTIFAST_SOLOIST_SINK` names a different one.
- **Discord Rich Presence** on Windows is off by default. In Settings → App →
  Discord, enable it to show the playing Spotify track and artist. Pause or
  disable it to clear the activity. Local files are excluded. The Discord
  desktop client must be running. The public application ID goes in
  `discord-app-id.txt` beside `settings.json` before startup.
- **A theme or a background, never both**: picking a background pauses the
  theme, picking a theme turns the background off, and turning the background
  off brings the theme back.
- **Fewer redraws**: a mouse passing over the window redraws it 60 times a
  second at most, and a moving background shares the music display's frames.
- **Settings in parts**: Playback, Equalizer, Appearance, Backgrounds, Mini
  player, Account and App. Search still looks through all of them.

The new settings are listed under "This custom build" in
[settings and files](docs/_reference/settings-and-files.md#this-custom-build).

## Build it

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then:

```powershell
cargo build --release --no-default-features --features soloist-native-audio
```

The program is `target\release\spotifast.exe`. MilkDrop is left out of this
set of features.

Fresh settings disable upstream update checks and automatic updates. If you
import settings, check **Settings → App → Update automatically** is off.
Upstream updates would replace this build. Get custom updates from
[GitHub Releases](https://github.com/rokas-l/spotifast/releases).

Close Spotifast before replacing its exe, and do not start an older or official
build on this build's settings: a version that does not know one of the values
in `settings.json` resets the whole file. Keep a copy of that file.

## Updating this repository

Each time the project changes:

1. **Code and tests.** Add a test for changed behaviour.
2. **Settings.** A new or renamed setting goes in the table in
   `docs/_reference/settings-and-files.md`.
3. **Features.** Update the list above, and the short one in `README.md`.
4. **Version.** After taking in a newer upstream version, change the version
   named at the top of this file and in `README.md`.
5. **Check:**

   ```powershell
   cargo test --lib --no-default-features --features soloist-native-audio,demo
   ```

6. **Look for private details** in the changes: names, email addresses, folder
   paths, device ids, keys. This repository is public. Handoff notes and
   prompts stay out of it.
7. **Commit** with a GitHub no-reply address. Put `[skip ci]` in the message:
   the workflows in `.github/` are upstream's and publish its website and
   packages, which this repository has no keys for.
8. **Push to this repository only**, never to `crmne/spotifast`:

   ```powershell
   git push rokas-l HEAD:main
   ```

   Do not push `v*` tags; they start upstream's release workflow.

To publish a Windows download, write `packaging/custom-release-notes/VERSION.md`,
commit it without `[skip ci]` in the message, put another commit with it on
top, push, and then push a tag for the first: `custom-VERSION`, with the version
in `Cargo.toml`. `custom-release.yml` builds and publishes the ZIP.

To take in a newer upstream release, for example 0.20.0 on top of 0.19.0:

```sh
git fetch origin --tags
git diff --binary v0.19.0 v0.20.0 | git apply -3
```

Fix what clashes, run all the tests, and commit it as one change. The version
this build was last based on is in `Cargo.toml`.
