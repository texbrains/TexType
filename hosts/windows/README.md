# Windows add-ins (C# and C++)

**Owns**

- everything that runs inside Word, PowerPoint and WPS on Windows: Office object-model calls, the ribbon, the OLE object

**Limits**

- no conversion and no format knowledge: equation formats, MathType data and pictures come from the app
- no settings of its own: it asks the app
- Office is called through the typed object model, directly; there is no adapter layer in between
- no library but TexType's own: Office loads every COM add-in into one shared space, where a library is loaded once
  by its name, so a library another add-in also ships would clash (the protocol's JSON is `Shared/Json.cs` and
  `Shared/MessageJson.cs`; the add-in's library loader answers only for TexType's own files)

First version of this code: see `docs/SOURCES.md`.

Folders: `Word` (Word and WPS Writer), `PowerPoint` (PowerPoint and WPS Presentation), `Shared` (what both use), `OleObject` (C++), `tests`.

Each library holds two COM classes over the same code, one per host, each with its own identifier (product.toml):
`Connect` for Word or PowerPoint, `WpsConnect` for WPS Writer or WPS Presentation. WPS reads the same add-in keys as
Word and PowerPoint, so each host finds both classes; a class connects to nothing and adds no ribbon in the other
host. Separate identities keep each host's on/off state and records apart.

## Build and test

The .NET SDK (`dotnet`) and Node are needed; output goes to `target/windows/`. The add-ins target .NET Framework
4.7.2 and are built once per Office bitness.

```powershell
dotnet build hosts/windows -c Release -p:Platform=x64
dotnet build hosts/windows -c Release -p:Platform=x86
target/windows/bin/ProtocolCorpus/x64/Release/net472/ProtocolCorpus.exe testing/corpus/protocol
target/windows/bin/Numbering/x64/Release/net472/Numbering.exe testing/corpus/mathtype/numbers.jsonl
```

`ProtocolCorpus` reads every stored message of `testing/corpus/protocol` through the add-ins' message types and JSON
code and writes it back to the same JSON (System.Text.Json, in the test only, compares them), and checks that
malformed messages are refused. `Numbering` compares the add-ins' equation numbers with MathType's own. The
product identifiers the add-ins need are generated from `product.toml` at build time (`tools/product-csharp.mjs`).

For a development run, register the built Word add-in (its Word and WPS Writer classes) for the current user with `tests/dev-register.ps1`
(`-Platform x86` for 32-bit Office or WPS, `-Unregister` to remove it), with Word and WPS closed, and start the app
(`target/package/TexType/TexType.exe` after `npm run package`): the add-in opens the formula panel through the app. WPS lists a newly
registered add-in without connecting it: tick "TexType (WPS)" once in WPS's COM add-ins dialog.

The tests in real Word and WPS Writer are in `tests/Office` (`node hosts/windows/tests/Office/e2e.mjs word full`).
