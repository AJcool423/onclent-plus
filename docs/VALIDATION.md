# Validation

## Windows build

2026-12-02: the final combined Windows release build passed with `cargo build --release --locked -p oneclient_app --features personal-bedrock`. The build completed in 3m 03s with existing async_zip deprecation and Routable derive warnings. Public Actions execution is not yet verified.

## Core provider and import checks

2026-12-02: nine offline tests passed against the production Bedrock module through a small external harness. They cover official API envelopes and Bedrock discovery, format/class filtering, distribution rejection, key/CDN URL boundaries, valid pack archives, malformed/traversing archives and rejection of corrupted bundled packs. Live authenticated CurseForge search/download is not verified: an approved Bedrock API key is required.

## Native UI

The Bedrock page uses OneClient's native theme, tabs, buttons and input. All four offscreen Freya tests passed. They check search submission, single-line search controls, section switching and provider toolbar fit at widths 320, 640 and 1000 with real page padding. Events stay inside the test renderer and do not move the OS cursor. The shared TabBar now exposes the tab role and selected state to accessibility. Full provider selection, launcher party navigation and authenticated downloads remain runtime coverage gaps.

## Game and theme

2026-12-02: the current production backend detected release and Preview and launched installed release Minecraft. A first inert `.mcaddon` import produced both resource and behavior manifests. All ten installed Meadow pack assets match the bundle byte-for-byte. Application activation targets release explicitly, avoiding an ambiguous file association when both editions are installed. Import while Minecraft is running is rejected with instructions to close it; the UI preserves the staged file for retry. Updating the test add-on with the same UUID remains unverified: Minecraft retained its previous version.

Meadow activation was tested on release v26.65 with a passive window capture: the small top-left Onclent Plus label appears and the game's original controls remain. The native 3D background ignores the legacy panorama textures, so the full Meadow background is not supported by that game version. The launcher does not claim the Java 3D lobby or in-game Xbox parties are implemented.

No OS cursor or keyboard automation or world-file modifications were used. Test games were closed normally. Automatic approval review blocked removal of the two inert test-pack folders with the reason "blocked by policy"; they remain installed, separate from Meadow.
