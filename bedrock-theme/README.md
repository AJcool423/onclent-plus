# Experimental Bedrock meadow menu

An original Onclent Plus resource pack with a stylized meadow panorama, play controls on the left and Minecraft's real player preview on the right. **The HDR panorama and native character preview render on Bedrock v26.65.** This is a cosmetic lobby, not OneClient's interactive Java world.

This is an optional cosmetic pack. It preserves Minecraft's native Play, Friends, Settings, sign-in and profile controls. It does not implement PolyPlus parties, voice, Java/Bedrock crossplay, a shared 3D lobby, or live biome selection inside Minecraft. No nonfunctional party buttons are added.

## Build and import

1. Run `py -3 generate_art.py` from this directory. Python's standard library generates all artwork and builds `dist/onclent-plus-meadow.mcpack`.
2. Close Minecraft. In Onclent Plus, use **Instances → Bedrock → Appearance → Import theme** (or **Add-ons → Import file** for a custom `.mcpack`).
3. Wait for Minecraft to report successful import.
4. Open Minecraft Settings → Global Resources → My Packs; select **Onclent Plus — Meadow Menu (Experimental)** and activate it. Importing alone does not activate a resource pack. When updating an active older version, deactivate it first, then activate the newly imported version; Minecraft may retain the old active-version reference.
5. Restart Minecraft to check the title screen. Disable this pack in Global Resources to restore the previous appearance.

The launcher may offer a shortcut to import the pack, but global activation belongs to Minecraft. Installing this resource pack does not change game ownership, sign-in or the Microsoft Store installation.

## Compatibility and limitations

- The label appends one control to the existing `start.start_screen_content` JSON UI panel. Small property overrides position the native play stack, rows, player preview and friends entry. The pack does not copy the complete vanilla screen, replace button bindings or replace `_ui_defs.json`.
- Six original PNG faces and twelve Radiance RGBE faces cover `panorama_0.png`–`panorama_5.png`, `panoramahdr_0.hdr`–`panoramahdr_5.hdr` and `panoramahdr_alternate_0.hdr`–`panoramahdr_alternate_5.hdr`. The current v26.65 renderer uses the HDR resources; PNG-only overrides did not change its background.
- JSON UI and Ore UI coexist. This pack does not patch Ore UI, disable it, inject native code or change Microsoft game binaries. Screens implemented using Ore UI may remain unchanged. A supported JSON UI override is not a guarantee that a particular current client uses that screen.
- Resource-pack priority matters. Other global UI packs may override the same controls or textures. Test with this pack alone first, then restore your preferred pack order.
- The minimum engine version in the manifest is a loading floor, not a statement that every version from that point onward is verified.
- Static panorama artwork approximates a biome scene; it does not run the Java PolyPlus world renderer.

Before calling a game build fully supported, verify import, activation, restart, appearance, Play, Friends, profile/sign-in, Settings, controller/keyboard navigation, window resizing, GUI scaling, and disabling the pack. The generator checks JSON and ZIP integrity. Independent validation decoded all twelve HDR faces and checked installed asset hashes. Visual checks do not establish that every native interaction works; see [validation](../docs/VALIDATION.md).

## Sources and licensing

Artwork, generator and override definitions here are original and MIT licensed under `LICENSE`. No Mojang or PolyPlus art is bundled.

- [Microsoft JSON UI screen documentation](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/jsonuireference/examples/jsonuicomponents/ui_screen?view=minecraft-bedrock-stable)
- [Mojang's current start-screen definitions](https://github.com/Mojang/bedrock-samples/blob/main/resource_pack/ui/start_screen.json)
- [Mojang's panorama texture paths](https://github.com/Mojang/bedrock-samples/tree/main/resource_pack/textures/ui)
- [PolyPlus Java title-screen mixin](https://github.com/Polyfrost/PolyPlus/blob/main/src/main/java/org/polyfrost/polyplus/mixin/client/MixinTitleScreen.java)

Mojang's sample files are subject to its own [license/EULA](https://github.com/Mojang/bedrock-samples/blob/main/LICENSE.md). This pack references native control names and texture paths without redistributing the vanilla pack.
