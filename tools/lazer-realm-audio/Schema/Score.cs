using Realms;

namespace LazerRealmAudio.Schema;

public partial class Score : IRealmObject
{
    [PrimaryKey]
    public Guid ID { get; set; }

    public Beatmap? BeatmapInfo { get; set; }
    public string BeatmapHash { get; set; } = string.Empty;
    public IList<RealmNamedFileUsage> Files { get; } = null!;
    public double Accuracy { get; set; }
    public DateTimeOffset Date { get; set; }
    public RealmUser User { get; set; }
    public string Mods { get; set; } = string.Empty;
    public string Statistics { get; set; } = string.Empty;
    public IList<int> Pauses { get; } = null!;
    public int Rank { get; set; }
}
