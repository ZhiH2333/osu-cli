using Realms;

namespace LazerRealmAudio.Schema;

public partial class BeatmapSet : IRealmObject
{
    [PrimaryKey]
    public Guid ID { get; set; } = Guid.NewGuid();

    [Indexed]
    public int OnlineID { get; set; } = -1;

    public DateTimeOffset DateAdded { get; set; }
    public DateTimeOffset? DateSubmitted { get; set; }
    public DateTimeOffset? DateRanked { get; set; }
    public IList<Beatmap> Beatmaps { get; } = null!;
    public IList<RealmNamedFileUsage> Files { get; } = null!;
    public int Status { get; set; } = -3;
    public bool DeletePending { get; set; }
    public string Hash { get; set; } = string.Empty;
    public bool Protected { get; set; }
}
