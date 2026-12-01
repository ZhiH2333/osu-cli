# lazer-realm-audio

Read-only helper that opens an osu!(lazer) `client.realm`. Schema version targets lazer **52**.

## Modes

### Audio map (default)

```bash
lazer-realm-audio <client.realm>
```

Prints:

```json
{ "<beatmapContentSha256>": "<audioFileSha256>", ... }
```

Mania and osu!standard beatmaps only (taiko/catch skipped).

### Export sets

```bash
lazer-realm-audio export-sets <client.realm>
```

Prints a JSON array of mania/standard beatmap sets for materialising into classic folders:

```json
[
  {
    "folder": "1377628 Artist - Title",
    "files": [
      { "hash": "<sha256>", "filename": "audio.mp3" },
      { "hash": "<sha256>", "filename": "diff.osu" }
    ]
  }
]
```

## Build

Requires [.NET SDK 8+](https://dotnet.microsoft.com/download).

```bash
export PATH="$HOME/.dotnet:$PATH"   # if installed via dotnet-install.sh
cd tools/lazer-realm-audio
dotnet build -c Release
```

Binary: `bin/Release/net8.0/LazerRealmAudio` (or `LazerRealmAudio.dll` via `dotnet`).

## Run

Prefer a **copy** of `client.realm` if osu!(lazer) is running:

```bash
cp "$HOME/Library/Application Support/osu/client.realm" /tmp/client.realm.copy
dotnet run -c Release -- /tmp/client.realm.copy
dotnet run -c Release -- export-sets /tmp/client.realm.copy
```

Environment override used by mania-cli: `MANIA_LAZER_REALM_TOOL` pointing at the built executable.
