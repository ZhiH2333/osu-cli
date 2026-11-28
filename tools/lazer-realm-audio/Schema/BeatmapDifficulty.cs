using Realms;

namespace LazerRealmAudio.Schema;

public partial class BeatmapDifficulty : IEmbeddedObject
{
    public float DrainRate { get; set; }
    public float CircleSize { get; set; }
    public float OverallDifficulty { get; set; }
    public float ApproachRate { get; set; }
    public double SliderMultiplier { get; set; } = 1;
    public double SliderTickRate { get; set; } = 1;
}
