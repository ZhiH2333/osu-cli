using Realms;

namespace LazerRealmAudio.Schema;

public partial class Ruleset : IRealmObject
{
    [PrimaryKey]
    public string ShortName { get; set; } = string.Empty;

    [Indexed]
    public int OnlineID { get; set; } = -1;

    public string Name { get; set; } = string.Empty;
    public string InstantiationInfo { get; set; } = string.Empty;
    public int LastAppliedDifficultyVersion { get; set; }
    public bool Available { get; set; }
}

public partial class ModPreset : IRealmObject
{
    [PrimaryKey]
    public Guid ID { get; set; } = Guid.NewGuid();

    public Ruleset? Ruleset { get; set; }
    public string Name { get; set; } = string.Empty;
    public string Description { get; set; } = string.Empty;
    public string Mods { get; set; } = string.Empty;
    public bool DeletePending { get; set; }
}
