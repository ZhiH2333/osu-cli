using Realms;

namespace LazerRealmAudio.Schema;

public partial class Skin : IRealmObject
{
    [PrimaryKey]
    public Guid ID { get; set; }

    public string Name { get; set; } = string.Empty;
    public string Creator { get; set; } = string.Empty;
    public string InstantiationInfo { get; set; } = string.Empty;
    public string Hash { get; set; } = string.Empty;
    public bool Protected { get; set; }
    public IList<RealmNamedFileUsage> Files { get; } = null!;
    public bool DeletePending { get; set; }
}
