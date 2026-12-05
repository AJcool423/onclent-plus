# Experimental Bedrock biome menu

Version 0.3.0 adapts the supplied OneClient-style reference to Bedrock: a full original meadow background, compact dark top navigation, Minecraft's real player preview, its native Friends entry beneath the top-right navigation, and a blue Play panel at the bottom right. Top navigation opens Play, Wardrobe, Marketplace and Settings. Native profile, sign-in, achievements and inbox controls remain available when Minecraft exposes them.

The player preview uses Minecraft's existing paper-doll renderer and signed-in skin. Friends opens Minecraft's actual Friends drawer. Play opens the native Worlds / Friends / Servers screen; the caption describes that destination, not a selected server. This resource pack cannot provide the Java client's shared 3D lobby, PolyPlus parties, music controls or account system. It adds no imitation server list, fabricated account, disabled Stats/News tab or nonfunctional party control.

**The new 0.3.0 layout has static validation only; it has not been checked inside the running game.** Earlier 0.2.1 HDR artwork and the native character preview were visually checked on Bedrock v26.65. That observation does not verify the new placement, focus order or actions.

## Build and import

1. Run `py -3 generate_art.py` from this directory. Python's standard library generates all artwork and builds `dist/onclent-plus-meadow.mcpack`.
2. Close Minecraft. In Onclent Plus, use **Instances > Bedrock > Appearance > Import theme** (or **Add-ons > Import file** for a custom `.mcpack`).
3. Wait for Minecraft to report successful import.
4. Open **Minecraft Settings > Global Resources > My Packs**; select **Onclent Plus — Meadow Menu (Experimental)** and activate it. Importing alone does not activate the pack. For an update, deactivate the older active version before activating the newly imported one; Minecraft may retain an older version reference.
5. Restart Minecraft to check the title screen. Disable this pack in Global Resources to restore the previous appearance.

The launcher imports the pack; activation belongs to Minecraft. This pack does not change ownership, sign-in, game binaries or the Microsoft Store installation.

## Implementation and compatibility

- Two original panels append to `start.start_screen_content`. The original central title/button stack is hidden for the normal signed-in menu, and retained for Minecraft's new-player flow. The original normal-menu Quit row and controller helper captions are not reproduced; Windows window controls remain available. The new buttons inherit Minecraft controls and retain their existing actions: native Play target, `button.to_profile_screen`, `button.menu_store` and `button.menu_settings`.
- The existing `start.skin_panel` is repositioned rather than replaced: its paper-doll renderer, loading states, skin/profile controls and bindings remain native. The existing Friends panel retains its visibility binding, live content and `button.friends_drawer` action. Its top-right placement keeps it away from the native bottom-left online/sign-in/gathering controls. The original sign-in/online stack and copyright/version footer remain present.
- The layout uses small navigation text and percentage-based player/Play regions. Static bounds target a 320 x 180 UI canvas and larger; a 28-pixel height allowance keeps the inherited player-renderer offsets below the navigation at that minimum size. This is not a guarantee of compatibility with all GUI scales, long translations, account states or controller focus transitions. Wardrobe is a descriptive English label for the native Dressing Room action; other native text remains localized.
- Six original PNG panorama faces and twelve original Radiance RGBE faces cover `panorama_0.png` through `panorama_5.png`, `panoramahdr_0.hdr` through `panoramahdr_5.hdr`, and `panoramahdr_alternate_0.hdr` through `panoramahdr_alternate_5.hdr`. The current v26.65 renderer uses the HDR resources; PNG-only overrides did not change its background. Seven small original textures style the panels and native button states. The generator validates JSON, version and the 29-file ZIP.
- JSON UI and Ore UI coexist. This pack changes only the existing JSON UI start screen; it does not patch Ore UI, replace `_ui_defs.json` or inject code. A future game update can change these native hook names or replace the screen entirely.
- Other global UI packs may override the same controls/textures. Test with this pack alone before restoring a preferred pack order. The manifest's minimum engine version is a loading floor, not a claim that all later versions have been tested.
- Original static meadow artwork approximates a biome. It does not reproduce the reference's snowy village or run the Java world renderer.

Before calling 0.3.0 fully supported, verify import, activation, restart, layout at different window sizes and GUI scales, Play, Wardrobe, Marketplace, Friends, profile/sign-in, Settings, keyboard/controller navigation and disabling the pack. See [validation](../docs/VALIDATION.md) for the broader project record.

## Sources and licensing

Artwork, generator and overrides here are original and MIT licensed under `LICENSE`. No Mojang or PolyPlus art or complete native UI definitions are bundled. Implementation references the installed Bedrock v26.65 native `start`, `common_buttons` and `friendsbutton` namespaces in `vanilla/__brarchive/ui.brarchive`.

- [Microsoft JSON UI screen documentation](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/jsonuireference/examples/jsonuicomponents/ui_screen?view=minecraft-bedrock-stable)
- [Mojang start-screen sample definitions](https://github.com/Mojang/bedrock-samples/blob/main/resource_pack/ui/start_screen.json)
- [Mojang panorama texture paths](https://github.com/Mojang/bedrock-samples/tree/main/resource_pack/textures/ui)
- [PolyPlus Java title-screen mixin](https://github.com/Polyfrost/PolyPlus/blob/main/src/main/java/org/polyfrost/polyplus/mixin/client/MixinTitleScreen.java)

Mojang's samples have their own [license/EULA](https://github.com/Mojang/bedrock-samples/blob/main/LICENSE.md). This pack references native controls and texture paths without redistributing vanilla resources.
