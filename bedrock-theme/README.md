# Experimental Bedrock meadow menu

An original Onclent Plus resource pack with a stylized meadow panorama and a small title-screen label. **On Bedrock v26.65, import and the label are verified; the game's native 3D scene remains instead of the legacy panorama.** It does not reproduce OneClient's Java lobby.

This is an optional cosmetic pack. It preserves Minecraft's native Play, Friends, Settings, sign-in and profile controls. It does not implement PolyPlus parties, voice, Java/Bedrock crossplay, a shared 3D lobby, or live biome selection inside Minecraft. No nonfunctional party buttons are added.

## Build and import

1. Run `py -3 generate_art.py` from this directory. Python's standard library generates all artwork and builds `dist/onclent-plus-meadow.mcpack`.
2. Close Minecraft. In Onclent Plus, use **Bedrock → Appearance → Import theme** (or **Add-ons → Import file** for a custom `.mcpack`).
3. Wait for Minecraft to report successful import.
4. Open Minecraft Settings → Global Resources → My Packs; select **Onclent Plus — Meadow Menu (Experimental)** and activate it. Importing alone does not activate a resource pack.
5. Restart Minecraft to check the title screen. Disable this pack in Global Resources to restore the previous appearance.

The launcher may offer a shortcut to import the pack, but global activation belongs to Minecraft. Installing this resource pack does not change game ownership, sign-in or the Microsoft Store installation.

## Compatibility and limitations

- The label appends one control to the existing `start.start_screen_content` JSON UI panel. It does not copy or replace the complete vanilla screen, button bindings or `_ui_defs.json` list.
- The six PNG files replace the conventional `textures/ui/panorama_0.png` through `panorama_5.png` cubemap. Current clients may select alternate/HDR panorama resources; those paths are deliberately not overridden. The game may therefore show its original background.
- JSON UI and Ore UI coexist. This pack does not patch Ore UI, disable it, inject native code or change Microsoft game binaries. Screens implemented using Ore UI may remain unchanged. A supported JSON UI override is not a guarantee that a particular current client uses that screen.
- Resource-pack priority matters. Other global UI packs may override the same controls or textures. Test with this pack alone first, then restore your preferred pack order.
- The minimum engine version in the manifest is a loading floor, not a statement that every version from that point onward is verified.
- Static panorama artwork approximates a biome scene; it does not run the Java PolyPlus world renderer.

Before calling a game build supported, verify import, activation, restart, appearance, Play, Friends, profile/sign-in, Settings, controller/keyboard navigation, window resizing, GUI scaling, and disabling the pack. The automated generator checks JSON, PNG generation and ZIP integrity only.

## Sources and licensing

Artwork, generator and override definitions here are original and MIT licensed under `LICENSE`. No Mojang or PolyPlus art is bundled.

- [Microsoft JSON UI screen documentation](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/jsonuireference/examples/jsonuicomponents/ui_screen?view=minecraft-bedrock-stable)
- [Mojang's current start-screen definitions](https://github.com/Mojang/bedrock-samples/blob/main/resource_pack/ui/start_screen.json)
- [Mojang's panorama texture paths](https://github.com/Mojang/bedrock-samples/tree/main/resource_pack/textures/ui)
- [PolyPlus Java title-screen mixin](https://github.com/Polyfrost/PolyPlus/blob/main/src/main/java/org/polyfrost/polyplus/mixin/client/MixinTitleScreen.java)

Mojang's sample files are subject to its own [license/EULA](https://github.com/Mojang/bedrock-samples/blob/main/LICENSE.md). This pack references native control names and texture paths without redistributing the vanilla pack.
