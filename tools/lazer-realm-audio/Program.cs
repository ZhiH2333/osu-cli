using System.Text.Json;
using LazerRealmAudio.Schema;
using Realms;

/// <summary>
/// Read-only osu!(lazer) realm mapper: beatmap content hash → audio file hash.
/// Usage: lazer-realm-audio &lt;path-to-client.realm-or-copy&gt;
/// Prints one JSON object to stdout.
/// </summary>
const int LazerSchemaVersion = 52;

if (args.Length < 1)
{
    Console.Error.WriteLine("usage: lazer-realm-audio <client.realm>");
    return 2;
}

var realmPath = Path.GetFullPath(args[0]);
if (!File.Exists(realmPath))
{
    Console.Error.WriteLine($"realm not found: {realmPath}");
    return 1;
}

var config = new RealmConfiguration(realmPath)
{
    IsReadOnly = true,
    SchemaVersion = LazerSchemaVersion,
    Schema = new[]
    {
        typeof(Beatmap),
        typeof(BeatmapCollection),
        typeof(BeatmapDifficulty),
        typeof(BeatmapMetadata),
        typeof(BeatmapSet),
        typeof(BeatmapUserSettings),
        typeof(RealmFile),
        typeof(RealmNamedFileUsage),
        typeof(RealmUser),
        typeof(Ruleset),
        typeof(ModPreset),
        typeof(Score),
        typeof(Skin),
    },
};

Dictionary<string, string> map;
try
{
    using var realm = Realm.GetInstance(config);
    map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

    foreach (var beatmap in realm.All<Beatmap>())
    {
        if (beatmap.Hidden)
            continue;

        // mania ruleset short name is "mania"
        var shortName = beatmap.Ruleset?.ShortName;
        if (!string.Equals(shortName, "mania", StringComparison.OrdinalIgnoreCase))
            continue;

        var osuHash = beatmap.Hash;
        if (string.IsNullOrWhiteSpace(osuHash))
            continue;

        var audioName = beatmap.Metadata?.AudioFile;
        if (string.IsNullOrWhiteSpace(audioName))
            continue;
        if (string.Equals(audioName, "virtual", StringComparison.OrdinalIgnoreCase))
            continue;

        var set = beatmap.BeatmapSet;
        if (set is null || set.DeletePending)
            continue;

        string? audioHash = null;
        foreach (var file in set.Files)
        {
            if (file.Filename is null || file.File is null)
                continue;
            if (string.Equals(file.Filename, audioName, StringComparison.OrdinalIgnoreCase))
            {
                audioHash = file.File.Hash;
                break;
            }
        }

        if (string.IsNullOrWhiteSpace(audioHash))
            continue;

        map[osuHash] = audioHash;
    }
}
catch (Exception ex)
{
    Console.Error.WriteLine($"failed to open realm: {ex.Message}");
    return 1;
}

Console.WriteLine(JsonSerializer.Serialize(map));
return 0;
