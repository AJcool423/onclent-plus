# Validation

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
