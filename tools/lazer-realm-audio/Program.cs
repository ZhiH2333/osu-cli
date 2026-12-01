using System.Text.Json;
using System.Text.RegularExpressions;
using LazerRealmAudio.Schema;
using Realms;

/// <summary>
/// Read-only osu!(lazer) realm helper.
///
///   lazer-realm-audio &lt;client.realm&gt;
///       → JSON map: beatmap content hash → audio file hash (mania + osu/standard)
///
///   lazer-realm-audio export-sets &lt;client.realm&gt;
///       → JSON array of mania/standard beatmap sets with file hash + filename pairs
/// </summary>
const int LazerSchemaVersion = 52;

static bool IsExportableRuleset(string? shortName) =>
    string.Equals(shortName, "mania", StringComparison.OrdinalIgnoreCase)
    || string.Equals(shortName, "osu", StringComparison.OrdinalIgnoreCase);

if (args.Length < 1)
{
    Console.Error.WriteLine("usage:");
    Console.Error.WriteLine("  lazer-realm-audio <client.realm>");
    Console.Error.WriteLine("  lazer-realm-audio export-sets <client.realm>");
    return 2;
}

var mode = args[0] == "export-sets" ? "export-sets" : "audio-map";
var realmArg = mode == "export-sets"
    ? (args.Length >= 2 ? args[1] : null)
    : args[0];

if (string.IsNullOrWhiteSpace(realmArg))
{
    Console.Error.WriteLine("usage: lazer-realm-audio export-sets <client.realm>");
    return 2;
}

var realmPath = Path.GetFullPath(realmArg);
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

try
{
    using var realm = Realm.GetInstance(config);
    if (mode == "export-sets")
        return ExportSets(realm);
    return ExportAudioMap(realm);
}
catch (Exception ex)
{
    Console.Error.WriteLine($"failed to open realm: {ex.Message}");
    return 1;
}

static int ExportAudioMap(Realm realm)
{
    var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

    foreach (var beatmap in realm.All<Beatmap>())
    {
        if (beatmap.Hidden)
            continue;

        if (!IsExportableRuleset(beatmap.Ruleset?.ShortName))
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

    Console.WriteLine(JsonSerializer.Serialize(map));
    return 0;
}

static int ExportSets(Realm realm)
{
    var usedFolders = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
    var sets = new List<object>();

    foreach (var set in realm.All<BeatmapSet>())
    {
        if (set.DeletePending)
            continue;

        var hasExportable = false;
        foreach (var b in set.Beatmaps)
        {
            if (IsExportableRuleset(b.Ruleset?.ShortName))
            {
                hasExportable = true;
                break;
            }
        }
        if (!hasExportable)
            continue;

        var files = new List<object>();
        foreach (var usage in set.Files)
        {
            var hash = usage.File?.Hash;
            var filename = SanitizeFileName(usage.Filename);
            if (string.IsNullOrWhiteSpace(hash) || string.IsNullOrWhiteSpace(filename))
                continue;
            files.Add(new { hash, filename });
        }
        if (files.Count == 0)
            continue;

        var folder = UniqueFolder(SetFolderName(set), usedFolders);
        sets.Add(new { folder, files });
    }

    Console.WriteLine(JsonSerializer.Serialize(sets));
    return 0;
}

static string SetFolderName(BeatmapSet set)
{
    BeatmapMetadata? md = null;
    foreach (var b in set.Beatmaps)
    {
        if (b.Metadata is not null)
        {
            md = b.Metadata;
            break;
        }
    }

    var artist = FirstNonEmpty(md?.Artist, md?.ArtistUnicode) ?? "Unknown Artist";
    var title = FirstNonEmpty(md?.Title, md?.TitleUnicode) ?? "Unknown Title";
    var prefix = set.OnlineID > 0 ? $"{set.OnlineID} " : "";
    var name = SanitizeName($"{prefix}{artist} - {title}");
    if (!string.IsNullOrWhiteSpace(name))
        return name;
    return $"lazer-{set.ID.ToString("N")[..8]}";
}

static string UniqueFolder(string baseName, HashSet<string> used)
{
    if (used.Add(baseName))
        return baseName;
    for (var i = 2; i < 10_000; i++)
    {
        var candidate = $"{baseName} ({i})";
        if (used.Add(candidate))
            return candidate;
    }
    var fallback = $"{baseName}-{Guid.NewGuid():N}"[..100];
    used.Add(fallback);
    return fallback;
}

static string? FirstNonEmpty(params string?[] values)
{
    foreach (var v in values)
    {
        if (!string.IsNullOrWhiteSpace(v))
            return v;
    }
    return null;
}

static string SanitizeName(string name)
{
    var s = Regex.Replace(name, @"\s+", " ");
    s = Regex.Replace(s, @"[<>:""/\\|?*\u0000-\u001f\u007f]", "_");
    s = s.Trim(' ', '.');
    if (s.Length > 100)
        s = s[..100];
    return s;
}

static string SanitizeFileName(string? name)
{
    if (string.IsNullOrWhiteSpace(name))
        return string.Empty;
    var baseName = name.Replace('\\', '/').Split('/').LastOrDefault() ?? "file";
    var s = SanitizeName(baseName);
    return string.IsNullOrWhiteSpace(s) ? "file" : s;
}
