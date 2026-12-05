# Optional Java module packs

The Java instance **Mods** screen provides optional Baritone and Meteor downloads. They are Java Fabric mods; they do not run on Bedrock. Their features are configured in the installed mods, not by launcher switches.

The initial supported target is Minecraft **26.3**, Fabric **0.19.5 or newer**, in an isolated custom instance without OneClient bundles. Use **New instance → Start from scratch**, choose 26.3 and Fabric, then name and create it. This flow automatically creates a dedicated instance folder. Then open its **Mods → Show modules**. Existing OneClient profiles and bundle-enabled custom instances are excluded. The installer does not remove Poly+ or change another instance's bundles.

## Official sources

- [Baritone](https://github.com/cabaletta/baritone): pathfinding and automation; LGPL-3.0. The supported 26.3 release is [v1.20.0](https://github.com/cabaletta/baritone/releases/tag/v1.20.0). Only its Fabric API variant is installed; this includes the normal `#` commands and avoids installing two Baritone variants.
- [Meteor](https://meteorclient.com/): a configurable Java utility client; [GPL-3.0](https://github.com/MeteorDevelopment/meteor-client/blob/master/LICENSE). The supported build is 26.3-46. Its [installation instructions](https://meteorclient.com/faq/installation) describe Fabric and warn about nonstandard client compatibility.

Meteor's current source includes [AutoClicker](https://github.com/MeteorDevelopment/meteor-client/blob/e55811569069a1d00ec55532e5c9fdf9d10f23f8/src/main/java/meteordevelopment/meteorclient/systems/modules/player/AutoClicker.java), with separate left/right click modes and delays. The inspected 26.3-46 build also includes Reach, adjustable Velocity, Sprint and SafeWalk. These are examples of configurable assistance features; they are not enabled by this launcher. Velocity's defaults remove knockback, so the defaults should not be described as subtle. Current source and the inspected build do not include AimAssist or TriggerBot. “Ghost” is not an undetectability guarantee.

Downloads come from official HTTPS endpoints and must match pinned SHA-256 values. Baritone publishes an asset digest through GitHub; Meteor's pinned digest was calculated from its official HTTPS download. This is integrity checking against a reviewed artifact, not an independent publisher signature. If a mutable upstream URL changes, installation fails rather than accepting a new executable silently.

Installed files use the launcher's existing Mods management for enabling, disabling and removal. Close the selected game before installing. Meteor's menu opens with **Right Shift by default**, as defined by its [key mapping](https://github.com/MeteorDevelopment/meteor-client/blob/e55811569069a1d00ec55532e5c9fdf9d10f23f8/src/main/java/meteordevelopment/meteorclient/utils/misc/input/KeyBinds.java#L13-L14). The launcher does not automatically launch the game or enable individual gameplay modules. In-game compatibility and behavior require a separate runtime test.
