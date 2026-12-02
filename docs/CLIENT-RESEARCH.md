# Client and provider research

Checked 2026-12-02. These are architecture and feature comparisons, not measured FPS benchmarks.

| Project | Relevant design | What Onclent Plus uses |
|---|---|---|
| [OneClient / PolyPlus](https://polyfrost.org/projects/oneclient) | Java launcher, companion mod, social UI and custom lobby | Preserve the original Java experience and reuse native launcher components. |
| [Prism Launcher](https://prismlauncher.org/) | Java instance management and content-provider choices | Keep edition/provider choices explicit and honor download restrictions; no Prism source copied. |
| [Onix](https://onixclient.com/) | Bedrock client features and its own scripting ecosystem | A launcher/resource pack cannot provide injected HUD/render features; no Onix binary or scripts bundled. |
| [Latite](https://github.com/LatiteClient/Latite) | Native Bedrock client implementation | Native gameplay integration is a separate, version-sensitive project; not claimed as implemented here. |

OneClient is open source, but Java and Bedrock are different engines. PolyPlus's [title-screen mixin](https://github.com/Polyfrost/PolyPlus/blob/main/src/main/java/org/polyfrost/polyplus/mixin/client/MixinTitleScreen.java) targets Java `TitleScreen`. Its Java rendering and party integration cannot execute as a Bedrock resource pack.

## Menu and parties

The bundled optional pack uses an original six-face meadow panorama and an additive legacy JSON UI label. It preserves native Play, Friends, Settings and sign-in controls. [Microsoft's JSON UI reference](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/jsonuireference/examples/jsonuicomponents/ui_screen?view=minecraft-bedrock-stable) and [Mojang's samples](https://github.com/Mojang/bedrock-samples/blob/main/resource_pack/ui/start_screen.json) document that resource-pack route. It is a static theme, not the interactive Java 3D lobby. OreUI/HDR compatibility still needs game testing.

The launcher exposes its existing OneClient party interface. Xbox authentication, invitations, Bedrock world joining and game-side party UI are not implemented. Minecraft's native Friends page remains the supported path for Bedrock multiplayer.

## Bedrock providers

| Provider | Integration | Constraint |
|---|---|---|
| [CurseForge](https://docs.curseforge.com/rest-api/) | Native search/download using the official API | Approved API key required; discover Bedrock dynamically; respect `allowModDistribution`, current file metadata and missing download URLs. |
| [CreativeMode](https://creativemode.net/terms) | Open its website, then import a downloaded file | Terms restrict automated/systematic retrieval without permission; no undocumented scraper. |
| [MCPEDL](https://mcpedl.com/) | Website and local import | No public supported API verified for this build. |
| [ModBay](https://modbay.org/) | Website and local import | No public supported API verified for this build. |
| [Bedrock Buddy](https://bedrockbuddy.com/terms) | Website and local import | Written permission is required for scraping/embedding/hotlinking content. |

Downloads use a separate client with no API key, an HTTPS ForgeCDN host policy, metadata size/SHA-1 checks and archive validation. SHA-1 is used to compare provider file metadata, not as a modern authenticity signature. Local imports follow the same archive checks. No provider credential is embedded in the source.
