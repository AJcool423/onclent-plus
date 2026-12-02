# Client and provider research

Checked 2026-12-02. These are architecture and feature comparisons, not measured FPS benchmarks.

| Project | Relevant design | What Onclent Plus uses |
|---|---|---|
| [OneClient / PolyPlus](https://polyfrost.org/projects/oneclient) | Java launcher, companion mod, social UI and custom lobby | Preserve the original Java experience and reuse native launcher components. |
| [Prism Launcher](https://prismlauncher.org/) | Java instance management and content-provider choices | Keep edition/provider choices explicit and honor download restrictions; no Prism source copied. |
| [Onix](https://onixclient.com/FaQ/index) | Movable paperdoll, module search, themes and HUD modules | Use the game's real character renderer for the lobby. Gameplay HUD modules need a separate client layer; no Onix binary or scripts bundled. |
| [Latite](https://github.com/LatiteClient/Latite/blob/master/README.md) | Search/filter, font and accent settings, movable modules | Keep search and typography consistent with OneClient. Latite's injected gameplay modules are not resource-pack features. |
| [Lunar themes](https://www.lunarclient.com/news/patch-notes-23) / [launcher](https://www.lunarclient.com/news/how-to-use-the-new-lunar-client-launcher) | Panorama themes and an accessible friends pane | Separate play controls, the character preview and native social entry, over original biome artwork. No Lunar assets or code copied. |

OneClient is open source, but Java and Bedrock are different engines. PolyPlus's [title-screen mixin](https://github.com/Polyfrost/PolyPlus/blob/main/src/main/java/org/polyfrost/polyplus/mixin/client/MixinTitleScreen.java) targets Java `TitleScreen`. Its Java rendering and party integration cannot execute as a Bedrock resource pack.

## Menu and parties

The optional pack uses original meadow artwork and small JSON UI overrides. Version 0.2 moves the native play controls left and the native player preview right, leaving room for the native friends entry. Both standard PNG and current HDR panorama names are supplied. [Microsoft's JSON UI reference](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/jsonuireference/examples/jsonuicomponents/ui_screen?view=minecraft-bedrock-stable) and [Mojang's samples](https://github.com/Mojang/bedrock-samples/blob/main/resource_pack/ui/start_screen.json) document that resource-pack route. Game-specific appearance checks are recorded in [validation](VALIDATION.md).

The launcher exposes its existing OneClient party interface. Inside Bedrock, the pack preserves the native friends drawer and its game-owned party/member bindings, visibility, sign-in and permissions. This is not a connection to PolyPlus parties. The pack does not add an Xbox service, cross-edition invitations, voice chat or automatic Bedrock world joining. The Java lobby's shared 3D scene and party avatars need a separate Bedrock integration.

## Feature boundaries

| Feature | Current approach |
|---|---|
| Biome lobby and player preview | Original theme artwork plus native player renderer; no replacement skin or hardcoded username. |
| Friends and party status | Native Bedrock social entry when the game enables it; OneClient parties remain in the launcher. |
| Add-on search and imports | Existing CurseForge integration and website providers; creator permissions still apply. |
| Custom FPS/CPS/armor HUD, zoom and module keybinds | Not implemented. These need Bedrock gameplay hooks, current-version maintenance and separate testing. |
| Java optimization mods and PolyPlus voice/world hosting | Remain Java features; Java mod binaries cannot run in Bedrock. |

## Bedrock providers

| Provider | Integration | Constraint |
|---|---|---|
| [CurseForge](https://docs.curseforge.com/rest-api/) | Native search/download using the official API | Approved API key required; discover Bedrock dynamically; respect `allowModDistribution`, current file metadata and missing download URLs. |
| [CreativeMode](https://creativemode.net/terms) | Open its website, then import a downloaded file | Terms restrict automated/systematic retrieval without permission; no undocumented scraper. |
| [MCPEDL](https://mcpedl.com/) | Website and local import | No public supported API verified for this build. |
| [ModBay](https://modbay.org/) | Website and local import | No public supported API verified for this build. |
| [Bedrock Buddy](https://bedrockbuddy.com/terms) | Website and local import | Written permission is required for scraping/embedding/hotlinking content. |

Downloads use a separate client with no API key, an HTTPS ForgeCDN host policy, metadata size/SHA-1 checks and archive validation. SHA-1 is used to compare provider file metadata, not as a modern authenticity signature. Local imports follow the same archive checks. No provider credential is embedded in the source.
