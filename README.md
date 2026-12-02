# mania-cli

Terminal osu!mania player for local beatmaps, plus **osu!standard** (circles + sliders). Scans your import library, optional classic `Songs/` folder, and osu!(lazer) hashed storage.

## Requirements

- Rust 1.85+ (edition 2024)
- A terminal that supports raw mode / alternate screen
- Local mania or standard beatmaps with resolvable audio
- For precise lazer audio: [.NET SDK 8+](https://dotnet.microsoft.com/download) and a built `lazer-realm-audio` tool (see below)

## Modes

Main menu splits play into:

- **osu!mania** (`M`) — lane charts (`[4K]` …)
- **osu!standard** (`S`) — circles + sliders (`[std]`)

### osu!standard

- Hit circles and sliders with approach rings (CS / AR / OD); star rating via rosu-pp
- Aim with the mouse; click/hold with **Z**, **X**, or **left mouse** (hold to follow sliders)
- Autoplay (`--autoplay` or `A` in song select) — scores not saved
- Spinners are still skipped

## Install / run

```bash
cargo run --release -- <command>
```

## Commands

```bash
# List mania maps (library + lazer by default)
mania-cli list
mania-cli list "freedom"
mania-cli list --no-lazer
mania-cli list --songs ~/osu/Songs

# Play — opens main menu (or direct path / unique query)
mania-cli play
mania-cli play "c.s.q.n"
mania-cli play /path/to/map.osu
mania-cli play --offset 20

# Import an .osz into the app library (guaranteed sibling audio)
mania-cli import ./map.osz

# Copy mania/standard sets from osu!(lazer) → library/Lazer/ (hardlink; needs realm tool)
mania-cli import-lazer
mania-cli import-lazer --copy
mania-cli import-lazer --lazer "$HOME/Library/Application Support/osu"

# Config
mania-cli config
mania-cli config --offset 15
mania-cli config --songs ~/osu/Songs
mania-cli config --lazer "$HOME/Library/Application Support/osu"
mania-cli config --include-lazer false
```

Config file: `~/Library/Application Support/mania-cli/config.json` (macOS).

## Main menu (`mania-cli play`)

Keyboard-first hub (mouse still works as secondary):

| Key | Action |
|-----|--------|
| `↑` / `↓` · Enter | Move / confirm |
| `P` | Solo → song select |
| `L` | Copy Lazer → `library/Lazer/` |
| `O` | Settings |
| Esc | Quit (asks to confirm) |

### Song select

| Key | Action |
|-----|--------|
| `↑` / `↓` · PgUp/Dn · Home/End | Navigate list |
| Enter | Expand set / play |
| `/` · `Ctrl+F` | Search (Esc exits search) |
| `A` | Toggle autoplay (scores not saved) |
| `S` · `Tab` | Cycle sort |
| `G` | Toggle group |
| `R` | Random map |
| `O` | Settings |
| Esc | Exit search → clear query → back |

CLI: `mania-cli play --autoplay` (or `A` in song select).

### Settings

| Key | Action |
|-----|--------|
| `1`–`4` | Category (General / Input / Gameplay / Audio) |
| `↑` / `↓` | Move focus |
| `←` / `→` · `[` / `]` | Adjust slider (or switch category) |
| Space / Enter | Toggle / rebind / cycle shape |
| Esc | Save & close |

## Controls (gameplay)

| Keys | Mode |
|------|------|
| `w d k p` (configurable) | 4K |
| `w d space k p` | 5K |
| `s w d k p ;` | 6K |
| `s w d space k p ;` | 7K |
| Esc | Pause |
| `` ` `` | Retry |
| `3` / `4` | Scroll speed − / + |

## Lazer audio (precise)

Audio is resolved by reading `BeatmapSet.Files` + `AudioFile` from a copied `client.realm` via the C# helper:

```bash
# install SDK if needed (user-local example)
curl -fsSL https://dot.net/v1/dotnet-install.sh | bash -s -- --channel 8.0 --install-dir "$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

cd tools/lazer-realm-audio
dotnet build -c Release
```

Optional: `export MANIA_LAZER_REALM_TOOL=.../bin/Release/net8.0/LazerRealmAudio`

If the tool is missing, mania-cli falls back to duration heuristics. See [tools/lazer-realm-audio/README.md](tools/lazer-realm-audio/README.md).

## How beatmaps are found

1. **App library** — maps from `mania-cli import` / `import-lazer` (recommended; sibling audio)
2. **Classic Songs** — `--songs` or `config.songs_dir`
3. **osu!(lazer)** — scans `files/` for mania `.osu`, resolves audio via realm file map (preferred) or heuristics

`import-lazer` / main-menu **Copy Lazer** materialises mania **and** standard sets as classic folders under `library/Lazer/` (hardlink from hashed `files/`). Re-runs skip existing folders. Requires the built `lazer-realm-audio` tool (`export-sets` mode).

If a lazer map shows `audio:missing`, use **Copy Lazer** or import the `.osz` instead.

## Notes

- This is an offline local player. It does not inject input into the osu! client.
- Scroll uses absolute timing (no full SV visual track).
- Global offset is in milliseconds (`--offset` / Settings / config).
