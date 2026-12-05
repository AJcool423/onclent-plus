# Onclent Plus

A community fork of [Polyfrost OneClient](https://github.com/Polyfrost/OneLauncher), combining Java and Windows Bedrock in Instances. This project is independent of Polyfrost, Mojang, Microsoft and the content providers.

## In this build

- One native Instances area for existing OneClient Java profiles and installed Minecraft for Windows / Preview. Find installed editions under **All** or **Bedrock**, with Play, Add-ons and Appearance controls. Bedrock entries represent installed Windows editions, not isolated Java-style profiles.
- Bedrock add-on search and downloads through the official CurseForge API, using your approved API key in **Settings → APIs**. Only importable `.mcpack` / `.mcaddon` files are shown; author distribution restrictions are respected.
- Local `.mcpack` / `.mcaddon` import. Files are bounded and archive-checked, then handed directly to installed release Minecraft (or Preview when release is absent). Close Minecraft before importing; a saved pack can be retried without downloading again. Minecraft performs the actual import; enable packs in the appropriate world settings.
- Links to CreativeMode, MCPEDL, ModBay and Bedrock Buddy, followed by local file import. These sites are website providers, not integrated search APIs.
- An optional original **Meadow Menu v0.3.0** resource pack under **Instances → Bedrock → Appearance**, with an HDR biome panorama, native player preview, top navigation and a blue Play panel inspired by OneClient's Java menu. Activate it in Minecraft **Settings → Global Resources**; deactivate and reactivate older versions after importing. The earlier panorama/player rendering was visually verified on Bedrock v26.65; this new layout and its native interactions still need in-game testing.
- A shortcut to OneClient's existing party/friends interface in the launcher. It requires a OneClient account. It does not connect Xbox parties, automatically join Bedrock friends or recreate PolyPlus's Java 3D lobby inside Bedrock. Use Minecraft's Play/Friends controls for Bedrock sessions.
- Optional [Baritone and Meteor module packs](docs/JAVA-MODULES.md) in Java instance Mods, with pinned official downloads and compatibility checks for custom Minecraft 26.3 Fabric instances without OneClient bundles. Configure gameplay modules through the installed mod's in-game interface.

Minecraft for Windows must be installed and licensed. This launcher does not supply the game or bypass ownership. Bedrock launch/import support is Windows-only; the existing Java launcher remains available on its supported platforms.

## Run or build

Portable Windows builds contain `oneclient_app.exe` and its Microsoft runtime DLLs. Extract the whole folder and run the executable. The executable is unsigned. Keep the supplied `LICENSE` and source link with redistributed builds.

To build from source, install Rust **1.97 or newer**, Python 3 and Microsoft's C++ Build Tools with a Windows SDK. Follow the upstream platform prerequisites in [the original README](docs/UPSTREAM-README.md), then run:

```powershell
cargo build --release --locked -p oneclient_app
```

The combined fork is enabled by default. `personal-bedrock` is the legacy feature name retained for compatibility with previous local scripts. Use the manual **Onclent Plus Windows build** Actions workflow to produce a portable artifact. Upstream publishing workflows are archived under `docs/upstream-workflows/` so this fork cannot publish into Polyfrost's distribution channels.

Official OneClient self-updates are disabled in this fork to prevent replacement of the custom app. Update Onclent Plus manually. This fork currently shares OneClient account/settings data and the single-instance mechanism: close another OneClient instance first. API keys use OneClient's existing plaintext local settings storage; they are masked on screen. Do not commit that data or share logs containing secrets.

## Status and design

See [validation](docs/VALIDATION.md) for checks and unverified behavior, and [client research](docs/CLIENT-RESEARCH.md) for the Bedrock/Java comparison and platform limits. An API key issued for another CurseForge product may lack Bedrock permissions. The app reports permission errors; it cannot activate a key.

## License and attribution

The launcher remains **GPL-3.0-only**; see [LICENSE](LICENSE). Original OneClient authors and notices are preserved. This fork starts from upstream commit `cd33515034eeebb1dbe2546012ab568e99583864` (2.12.1). New theme artwork/source has its own MIT license in [bedrock-theme](bedrock-theme/). No other client's binary, artwork or injected client code is bundled.
