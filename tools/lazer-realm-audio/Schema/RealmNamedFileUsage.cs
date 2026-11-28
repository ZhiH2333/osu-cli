using Realms;

namespace LazerRealmAudio.Schema;

public partial class RealmNamedFileUsage : IEmbeddedObject
{
    public RealmFile? File { get; set; }
    public string Filename { get; set; } = string.Empty;
}
