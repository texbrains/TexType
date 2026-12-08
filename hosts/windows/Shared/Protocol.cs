using System;

namespace TexType.Shared;

/// <summary>The protocol's version, size limit and JSON form, as core/protocol defines them.</summary>
public static class Protocol
{
    public const uint Version = 3;

    /// <summary>The largest message either side accepts.</summary>
    public const int MaxMessageBytes = 16 * 1024 * 1024;

    public static byte[] Encode(Request request) => MessageJson.Write(request);

    /// <summary>Reads a response strictly: valid UTF-8, valid JSON and a known message with every field it has.</summary>
    public static Response DecodeResponse(byte[] bytes) =>
        Read(() => MessageJson.ReadResponse(Json.Parse(bytes)));

    /// <summary>The app's side, for tests/ProtocolCorpus: a request read strictly, a response written.</summary>
    public static Request DecodeRequest(byte[] bytes) => Read(() => MessageJson.ReadRequest(Json.Parse(bytes)));

    /// <inheritdoc cref="DecodeRequest"/>
    public static byte[] Encode(Response response) => MessageJson.Write(response);

    private static T Read<T>(Func<T> read)
    {
        try
        {
            return read();
        }
        catch (FormatException error)
        {
            throw new ProtocolException($"the app sent a message this add-in does not know: {error.Message}");
        }
    }
}
