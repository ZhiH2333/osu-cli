# mania-cli

Terminal osu!mania player for local beatmaps. Scans your import library, optional classic `Songs/` folder, and osu!(lazer) hashed storage.

## Requirements

- Rust 1.85+ (edition 2024)
- A terminal that supports raw mode / alternate screen
- Local mania beatmaps with resolvable audio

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

# Play (path, unique query, or interactive select)
mania-cli play
mania-cli play "c.s.q.n"
mania-cli play /path/to/map.osu
mania-cli play --offset 20

# Import an .osz into the app library (guaranteed sibling audio)
mania-cli import ./map.osz

# Config
mania-cli config
mania-cli config --offset 15
mania-cli config --songs ~/osu/Songs
mania-cli config --lazer "$HOME/Library/Application Support/osu"
mania-cli config --include-lazer false
```

Config file: `~/Library/Application Support/mania-cli/config.json` (macOS).

## Controls

| Keys | Mode |
|------|------|
| `w d k p` | 4K |
| `w d space k p` | 5K |
| `s w d k p ;` | 6K |
| `s w d space k p ;` | 7K |
| Esc | Quit play / select |

## How beatmaps are found

1. **App library** — maps from `mania-cli import` (recommended when audio is missing)
2. **Classic Songs** — `--songs` or `config.songs_dir`
3. **osu!(lazer)** — scans `files/` for mania `.osu`, resolves audio via `client.realm` heuristics

If a lazer map shows `audio:missing`, import the `.osz` instead.

## Notes

- This is an offline local player. It does not inject input into the osu! client.
- Scroll uses absolute timing (no full SV visual track).
- Global offset is in milliseconds (`--offset` / config).
