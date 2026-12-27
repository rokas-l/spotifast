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
- **Appearance in pictures**: every theme is a card with the app drawn small in
  its colours, grouped into built in, dark and light. The tab is split into
  Theme, Colour, Player bar visualizer and Layout, and the visualizer and the
  side the cover gradient comes from are picked from pictures too.
- **An accent colour of your own**: ten ready ones or one you mix, over any
  theme but Dynamic, which keeps the song's. Text on it stays readable.
- **Backgrounds** behind the whole window:
  - Still: Plain, Cover gradient, Album cover.
  - Moving: Starry night, Sunset sky, Aurora, Sakura, Sakura dusk, Palm beach,
    Ocean sunset, Misty pines, Above the clouds, Rainy city.
  - Following the mouse: Cursor light, Constellation, Snowy mountains,
    Fireflies.
  - Movement speed, amount (of petals, snow, rain, stars and so on), mouse
    movement, a tint in the song's colour, dimming, frame rate and quality are
    adjustable, each shown where it does something, with a button that resets
    them all.
  - **Top colour**: the colour at the top of each page comes from the song, the
    same over every moving background, from the picture, or not at all.
  - The pictures are toned as they are read, so that text can be read on them
    with their colours kept.
  - Moving backgrounds run at half the rate behind other windows, and stop
    while Spotifast is minimized or covered. The frame rate does not change how
    fast things move, and at a speed of 0% nothing is drawn again.
  - The painted scenes are pictures in `assets/backdrops/`, with light movement
    drawn over them. `draw.ps1` there draws all twelve from code alone, with the
    shapes, light and water in `draw/`. The app itself does not need it.
  - The player bar visualizer takes the background's colours, bar shape and
    glow. Over Cover gradient, Album cover and Cursor light it takes the song's
    colours, and with the background off the theme's.
- **Music only** (F8): a quiet view with just the playing song. Dialogs, the
  device picker and messages show over it. Esc closes those first, then the
  view.
- **36 EQ presets** in Settings → Equalizer, one for each purpose or genre. Most
  are ten-band fits to Spotify's own presets at its six frequencies; between
  those they may differ. Winamp's stronger ones are under **More presets**.
- **An equalizer for Soloist on Windows.** Upstream offers none there. This
  build plays Soloist on a spare silent output, shapes that sound, and plays
  the result on the output you chose. It needs an output nobody hears, such as
  [VB-Audio Cable](https://vb-audio.com/Cable/) or an unused Voicemeeter
  input. `SPOTIFAST_SOLOIST_SINK` names a different one, and `off` uses none.
  Without one, Soloist itself plays on the output you chose, unequalized.
  Either way Spotifast sets Soloist's output in the Windows volume mixer, and
  gives it back the default one when Soloist stops.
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

This build does not look for updates, download them or install them by itself,
whatever the imported settings say. **Settings → App → Check for updates on
GitHub** opens the [newest release](https://github.com/rokas-l/spotifast/releases/latest).
The updater is still in the code. `SIGNED_RELEASES` in `src/updates.rs` turns
it on, and says what the releases need first.

Close Spotifast before replacing its exe, and do not start an older or official
build on this build's settings: a version that does not know one of the values
in `settings.json` resets the whole file. Keep a copy of that file. When this
build cannot read the file, it copies it to `settings.json.bad` beside it
before it starts from the defaults. It keeps three such copies at most.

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
in `Cargo.toml`. `custom-release.yml` builds the ZIP in one job and publishes it
in another. Only the second may write to the repository, and it runs no code of
the project.

To take in a newer upstream release, for example 0.20.0 on top of 0.19.0:

```sh
git fetch origin --tags
git diff --binary v0.19.0 v0.20.0 | git apply -3
```

Fix what clashes, run all the tests, and commit it as one change. The version
this build was last based on is in `Cargo.toml`.

## Following upstream on its own

Once a day, `.github/workflows/follow-upstream.yml` looks for a new stable
release of Spotifast. Alphas, betas and release candidates are ignored. When
there is one, it takes the changes between the version in `Cargo.toml` and the
new one, puts them under this build's own, and runs all tests on Windows.

- **Everything passed:** it opens a pull request with what is new. Merging it
  is your decision. Squash it, and keep `[skip ci]` in the message. Closing it
  skips that version.
- **Something clashes or a test fails:** it opens one issue that names the
  files or the tests. It says nothing more until this repository or upstream
  changes.

It never changes `main`, publishes a download or installs anything. After
merging, publish a download as described above, and install it when you like.

Upstream's changes to `.github/` are never taken in. They decide what may write
to this repository. The note lists them, so you can look at them yourself.

The tests cannot check everything. Try these before you rely on a new version:

- how the equalizer sounds, with Soloist and without
- how the backgrounds look and move
- signing in and playing music, since Spotify can change its side at any time

To allow the pull requests, turn on **Settings → Actions → General → Allow
GitHub Actions to create and approve pull requests** in this repository. With
it off, you get an issue with a link that opens the pull request. GitHub stops
the daily run after 60 days without activity in the repository. The Actions
tab says so and turns it on again. **Run workflow** there tries at once.

The script also runs here. In a clean checkout, `take` changes the files and
leaves the rest to you:

```sh
bash .github/scripts/follow-upstream.sh find
bash .github/scripts/follow-upstream.sh take
bash .github/scripts/test-follow-upstream.sh
```
