# Validation

## Shared All grid and Bedrock details (2026-12-06)

Bedrock detection now feeds the same visible-selection list and fixed grid as Java. All contains Java profiles and installed Windows editions together; Bedrock filters that grid instead of replacing it with a separate page. The shared search, loader filters, sorting and grid/list setting apply to Bedrock too. A Java loader filter excludes Bedrock. Selecting an edition preserves it when switching between All and Bedrock, and filtering out a selection picks an available card or clears the details slot.

Bedrock uses the same details frame, artwork placement, typography and bottom Play action as Java. Manage add-ons opens the existing catalog, local import and installed-pack controls in a dialog with Add-ons and Installed tabs. The old nested Play page and promotional panels no longer appear in the Instances flow. Bedrock still uses the default Minecraft menu, and installed editions remain shared Windows installations rather than isolated profiles.

Focused offscreen coverage exercises the production grid/body/sidebar helpers at widths 850 and 1200 in both layouts, selects Preview from All and invokes Manage add-ons without launching a game. Pure selection tests include Java and Bedrock together, category transitions, empty results, search, loader exclusion and name sorting. Additional controls tests cover all five category tabs at widths 320, 480, 640 and 1000, plus add-on management tabs without a duplicate Play tab. Grid and list snapshots were inspected. These checks do not mount the full authenticated app or repeat a live download, game launch or import; the OS cursor and running apps are untouched.

All thirteen focused release tests passed: nine Bedrock UI tests and four Instances selection/UI tests. Only the existing async_zip deprecation and Routable derive warnings remain.

## Bedrock cards, default menu and built-in add-ons (2026-12-05)

Bedrock release and Preview now reuse the Java `VersionCard` and `InstanceRow` components, including bundled offline artwork, selection, grid/list layout and shared typography. The Instances toolbar exposes the same layout switch for Bedrock. Selecting an edition does not launch it; Play remains explicit.

The experimental Meadow pack, generator, artwork and import controls have been removed. On the local machine, its exact UUID was removed from global resources and its three installed pack folders were moved to a backup. Other packs and worlds were preserved. The old theme validation below is historical and superseded: Bedrock now uses its default menu. An actual in-game view of that restored menu has not been captured in this change.

Built-in Add-ons retains CurseForge browsing, details, downloads and validated local `.mcpack` / `.mcaddon` imports. The new Installed tab reads release and Preview resource/behavior libraries, displays pack metadata and offers Refresh and Open folder. Minecraft still owns import completion and activation per world; world-local packs are excluded. Java `.jar` mods cannot run on Bedrock. Live authenticated catalog requests and an end-to-end game import were not repeated; the game and OS cursor were left untouched.

Eleven focused Bedrock core tests pass, including two new inventory tests for valid resource/behavior manifests, duplicates, malformed files and size limits. Ten focused offscreen UI tests pass. Coverage checks illustrated cards in grid/list layouts at narrow and wide widths, Preview selection without launching, installed/empty/error views, provider and import controls, and Instances integration. The rendered 640-pixel grid and 320-pixel list were visually inspected with artwork fully decoded; the image test waits for and asserts decoded bundled bytes. Existing async_zip and Routable warnings remain.

## Optional Java modules (2026-12-05)

All eleven focused release tests passed: six core tests in `java_modules::tests` and five offscreen tests in `view::app::cluster::module_packs::tests`. Core coverage includes supported instance/version constraints, official URL origins, pinned integrity checks, duplicate and conflicting manifests (including recursive nested archives), and staging names/overwrite prevention. UI coverage includes the compact default, layout at widths 320/640/1000, disabled and enabled simulated clicks, failed import receipts and recognition of disabled installed files. The 320- and 640-pixel rendered snapshots were visually inspected. Events remain inside the test renderer; the OS cursor is untouched.

The release test build required exposing the existing `dev` module under `cfg(test)` as well as debug builds because an existing relocation test references it. Ordinary release configuration is unchanged. Both focused test groups report nonzero passing counts. The existing async_zip and Routable warnings remain.

The official Baritone and Meteor artifacts were inspected and their compatibility metadata and hashes pinned. New installs use the existing package store import path with completion receipts and a stopped-instance guard. A complete live download/import transaction and actual in-game Baritone/Meteor behavior have not been exercised. Existing OneClient/bundle-enabled instances remain excluded; the initial supported target is an isolated custom Minecraft 26.3 Fabric instance without bundles. See [Java modules](JAVA-MODULES.md) for sources, setup and limitations.

## Reference-inspired Bedrock menu (2026-12-05)

Meadow v0.3.0 follows the supplied Java menu reference with dark top navigation, Minecraft's own skin preview and a blue native Play panel on the right. Play, Wardrobe, Marketplace, Settings and Friends retain native controls and actions; sign-in, account controls and the new-player flow remain game-owned. The original HDR meadow art is retained. This resource pack does not implement a walkable Java lobby, shared PolyPlus parties, Java account services or music controls.

Independent static review approved the final archive: 29 unique CRC-valid entries matching source, version/UUID checks and SHA-256 `d875990cbcddb2f9f55d24403bee2963ad103f88d2fc2e31d6172a75f4a22607`. Native button and visibility bindings resolve against installed v26.65 definitions. Explicit layout regions fit 320×180, 640×360 and 960×540 logical canvases; a conservative allowance for inherited paper-doll offsets clears the 30-pixel header. Native dynamic Friends/account bounds, translations, actual rendering, controller focus and button interaction remain untested in this version.

With Minecraft confirmed closed, the existing active Meadow installation was backed up and updated to 0.3.0 in the background. All 29 installed files were verified against the reviewed archive. Only the existing Meadow global-resource entry changed from 0.2.1 to 0.3.0; other entries were preserved. No game was launched and no OS cursor, keyboard or focus automation was used. These installation checks do not establish in-game behavior.

## Instances integration (2026-12-05)

The separate Bedrock navigation link is removed. Instances has All, OneClient, Custom, Modpacks and Bedrock categories. All shows detected Windows editions with Play and Manage controls; Manage selects the embedded Bedrock panel with Play, Add-ons and Appearance. Shared search filters installed edition names, alphabetical sorting applies in All, and Java loader filters exclude Bedrock entries. The legacy Bedrock route remains usable and highlights Instances.

The release build passed with `cargo build --release --locked -p oneclient_app --features personal-bedrock` in 2m 35s. Existing async_zip deprecation and Routable derive warnings remain. Read-only code review approved the final changes, including empty Java-instance handling, responsive category layout and installed-game download gating.

All eight focused offscreen tests passed: six in `view::app::bedrock::tests` and two in `view::app::clusters::page::tests`. They cover edition search, Manage selection, add-on search submission, section tabs, category layout and switching at widths 320/480/640/1000, and sidebar predicates. These tests mount controls and helpers rather than the complete application; live provider calls and actual game launch/import were not repeated for this navigation change.

Installed-package discovery found Minecraft for Windows 1.26.6501.0 and Preview 1.27.20.0. This navigation change does not create isolated Bedrock game directories. The separate v0.3.0 theme above follows the supplied Java menu reference. No OS cursor, keyboard, focus or game launch automation is used for this update.

## Windows build

2026-12-02: the combined Windows release build with Meadow v0.2.1 and updated Appearance copy passed with `cargo build --release --locked -p oneclient_app --features personal-bedrock`. The build completed in 2m 34s with existing async_zip deprecation and Routable derive warnings. Public Actions execution is not yet verified.

## Core provider and import checks

2026-12-02: nine offline tests passed against the production Bedrock module through a small external harness. They cover official API envelopes and Bedrock discovery, format/class filtering, distribution rejection, key/CDN URL boundaries, valid pack archives, malformed/traversing archives and rejection of corrupted bundled packs. Live authenticated CurseForge search/download is not verified: an approved Bedrock API key is required.

## Native UI

The Bedrock page uses OneClient's native theme, tabs, buttons and input. All four offscreen Freya tests passed. They check search submission, single-line search controls, section switching and provider toolbar fit at widths 320, 640 and 1000 with real page padding. Events stay inside the test renderer and do not move the OS cursor. The shared TabBar now exposes the tab role and selected state to accessibility. Full provider selection, launcher party navigation and authenticated downloads remain runtime coverage gaps.

## Game and theme

2026-12-02: the current production backend detected release and Preview and launched installed release Minecraft. A first inert `.mcaddon` import produced both resource and behavior manifests. Application activation targets release explicitly, avoiding an ambiguous file association when both editions are installed. Import while Minecraft is running is rejected with instructions to close it; the UI preserves the staged file for retry. Updating an arbitrary add-on with the same UUID remains unverified: Minecraft retained the previous test add-on version.

Meadow v0.2.1 was cold-imported and activated on release v26.65. All 22 installed files match the bundle; all twelve HDR faces independently decode as finite 512×512 Radiance images. A passive 1936×1048 window capture shows the original meadow HDR background, left Play/Settings/Realms/Marketplace controls, one native player with gamertag, Profile/account controls and Dressing Room. The earlier Marketplace/account overlap is resolved. The small brand label fits. PNG-only v0.1 did not change the current game's background; HDR paths fix that limitation.

The exact own global-resource activation entry was updated to 0.2.1 after backup; no other pack entries were changed. Same-UUID import does not guarantee an older active-version reference updates automatically. Native friends/party was not exposed in the observed account state; its game-owned visibility binding remains intact. Actual Play/Settings/profile interaction, keyboard/controller navigation, alternate GUI scales and other versions remain unverified. Minimum 320×180 layout was checked statically, not in a resized game. This pack does not implement the shared Java 3D lobby or connect PolyPlus parties to Bedrock.

No OS cursor or keyboard automation or world-file modifications were used. Test games were closed normally. Automatic approval review blocked removal of the two inert test-pack folders with the reason "blocked by policy"; they remain installed, separate from Meadow.
