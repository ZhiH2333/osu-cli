using Realms;

namespace LazerRealmAudio.Schema;

public partial class Beatmap : IRealmObject
{
    [PrimaryKey]
    public Guid ID { get; set; } = Guid.NewGuid();

    public string DifficultyName { get; set; } = string.Empty;
    public Ruleset? Ruleset { get; set; }
    public BeatmapDifficulty? Difficulty { get; set; }
    public BeatmapMetadata? Metadata { get; set; }

    [Backlink(nameof(Score.BeatmapInfo))]
    public IQueryable<Score> Scores { get; } = null!;

    public BeatmapUserSettings? UserSettings { get; set; }
    public BeatmapSet? BeatmapSet { get; set; }
    public int Status { get; set; }

    [Indexed]
    public int OnlineID { get; set; } = -1;

    public double Length { get; set; }
    public double BPM { get; set; }
    public string Hash { get; set; } = string.Empty;
    public double StarRating { get; set; } = -1;

    [Indexed]
    public string MD5Hash { get; set; } = string.Empty;

    public string OnlineMD5Hash { get; set; } = string.Empty;
    public DateTimeOffset? LastLocalUpdate { get; set; }
    public DateTimeOffset? LastOnlineUpdate { get; set; }
    public bool Hidden { get; set; }
    public DateTimeOffset? LastPlayed { get; set; }
    public int BeatDivisor { get; set; }
    public double? EditorTimestamp { get; set; }
}
