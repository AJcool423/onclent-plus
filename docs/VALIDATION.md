# Validation

## Windows build

2026-12-02: the final combined Windows release build passed with `cargo build --release --locked -p oneclient_app --features personal-bedrock`. The build completed in 3m 05s with existing async_zip deprecation and Routable derive warnings. Public Actions execution is not yet verified.

## Core provider and import checks

2026-12-02: nine offline tests passed against the production Bedrock module through a small external harness. They cover official API envelopes and Bedrock discovery, format/class filtering, distribution rejection, key/CDN URL boundaries, valid pack archives, malformed/traversing archives and rejection of corrupted bundled packs. Live authenticated CurseForge search/download is not verified: an approved Bedrock API key is required.

## Native UI

Two offscreen Freya regression tests passed: search stayed visible at widths 320, 640 and 1000; Enter and button submission both used the current query. They send events only to the test renderer and do not move the OS cursor. Full provider selection, launcher party navigation and authenticated downloads remain runtime coverage gaps.

## Game and theme

Earlier Windows testing launched installed release/Preview editions and confirmed a downloaded add-on's imported behavior/resource manifests. Those checks predate the new official CurseForge adapter. The user closed Minecraft during those tests. They are not evidence of a new provider download or current game-version compatibility.

The Meadow Menu pack's JSON, ZIP CRCs and generated artwork were checked. Import/activation and current Bedrock OreUI/HDR appearance have not been verified in-game. The launcher does not claim the Java 3D lobby or in-game Xbox parties are implemented.

No OS cursor automation or live world modification is required for these offline checks.
