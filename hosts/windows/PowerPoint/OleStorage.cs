using System;
using System.Collections.Generic;
using System.Linq;

namespace TexType.PowerPoint;

/// <summary>
/// An OLE object's storage (a compound file) compared by its content. WPS Presentation stamps the root entry's
/// modification time each time it saves an object it has loaded, so two saved copies of an unchanged object differ
/// there; the comparison leaves out every directory entry's creation and modification time.
/// </summary>
internal static class OleStorage
{
    private const int EntrySize = 128;
    private const int TimesOffset = 100;
    private const int TimesLength = 16;
    private const uint EndOfChain = 0xFFFFFFFE;

    /// <summary>Whether two storages hold the same streams and entries (their times aside).</summary>
    public static bool SameContent(byte[] first, byte[] second) =>
        first.Length == second.Length && WithoutTimes(first).SequenceEqual(WithoutTimes(second));

    // A copy with the times of the directory entries zeroed; a storage that cannot be read as a compound file is
    // compared as it is.
    private static byte[] WithoutTimes(byte[] storage)
    {
        var copy = (byte[])storage.Clone();
        try
        {
            foreach (var sector in DirectorySectors(storage))
            {
                for (var entry = sector.Offset; entry + EntrySize <= sector.Offset + sector.Size && entry + EntrySize <= copy.Length; entry += EntrySize)
                    Array.Clear(copy, entry + TimesOffset, TimesLength);
            }
            return copy;
        }
        catch (ArgumentException)
        {
            return storage;
        }
        catch (Exception error) when (error is IndexOutOfRangeException or OverflowException)
        {
            return storage;
        }
    }

    // The directory's sectors (offset, size), followed through the file allocation table.
    private static IEnumerable<(int Offset, int Size)> DirectorySectors(byte[] file)
    {
        if (file.Length < 512 || BitConverter.ToUInt64(file, 0) != 0xE11AB1A1E011CFD0) yield break;
        var size = 1 << BitConverter.ToUInt16(file, 30);
        var fatSectors = BitConverter.ToInt32(file, 44);
        var directory = BitConverter.ToUInt32(file, 48);
        var difat = BitConverter.ToUInt32(file, 68);
        // the sectors of the allocation table: the first 109 in the header, the rest in the DIFAT chain
        var tables = new List<uint>();
        for (var i = 0; i < 109 && tables.Count < fatSectors; i++) tables.Add(BitConverter.ToUInt32(file, 76 + i * 4));
        for (var guard = 0; difat < EndOfChain && tables.Count < fatSectors && guard < 1 << 16; guard++)
        {
            var at = Offset(difat, size);
            for (var i = 0; i < size / 4 - 1 && tables.Count < fatSectors; i++) tables.Add(BitConverter.ToUInt32(file, at + i * 4));
            difat = BitConverter.ToUInt32(file, at + size - 4);
        }
        var seen = new HashSet<uint>();
        for (var sector = directory; sector < EndOfChain && seen.Add(sector);)
        {
            yield return (Offset(sector, size), size);
            var perTable = size / 4;
            var table = (int)(sector / perTable);
            if (table >= tables.Count) yield break;
            sector = BitConverter.ToUInt32(file, Offset(tables[table], size) + (int)(sector % perTable) * 4);
        }
    }

    private static int Offset(uint sector, int size) => checked((int)((sector + 1) * size));
}
