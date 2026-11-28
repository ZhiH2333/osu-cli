# lazer-realm-audio

Read-only helper that opens an osu!(lazer) `client.realm` and prints a JSON map:

```json
{ "<beatmapContentSha256>": "<audioFileSha256>", ... }
```

Only mania beatmaps are included. Schema version currently targets lazer **52**.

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
```

Environment override used by mania-cli: `MANIA_LAZER_REALM_TOOL` pointing at the built executable.
