using Realms;

namespace LazerRealmAudio.Schema;

public partial class BeatmapMetadata : IRealmObject
{
    public string Title { get; set; } = string.Empty;
    public string? TitleUnicode { get; set; }
    public string Artist { get; set; } = string.Empty;
    public string? ArtistUnicode { get; set; }
    public RealmUser Author { get; set; }
    public string Source { get; set; } = string.Empty;
    public string Tags { get; set; } = string.Empty;
    public IList<string> UserTags { get; } = null!;
    public int PreviewTime { get; set; }
    public string AudioFile { get; set; } = string.Empty;
    public string? BackgroundFile { get; set; }
}
