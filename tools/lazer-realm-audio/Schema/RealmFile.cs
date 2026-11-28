using Realms;

namespace LazerRealmAudio.Schema;

// Adapted from osu!lazer / BeatmapExporter (MIT).
[MapTo("File")]
public partial class RealmFile : IRealmObject
{
    [PrimaryKey]
    public string Hash { get; set; } = string.Empty;
}
