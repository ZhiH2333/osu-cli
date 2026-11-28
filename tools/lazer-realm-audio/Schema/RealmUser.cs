using Realms;

namespace LazerRealmAudio.Schema;

public partial class RealmUser : IEmbeddedObject
{
    public int OnlineID { get; set; } = 1;
    public string Username { get; set; } = string.Empty;
    public string? CountryCode { get; set; }
}
