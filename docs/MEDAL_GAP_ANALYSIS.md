# Medal feature audit for CLIPIT

Research date: 2026-11-28
CLIPIT is a desktop derivative of HasteClip; upstream ownership and GPL terms are documented in `UPSTREAM.md`.

## What Medal does on Windows

Medal combines a game-aware recorder with a library, editor, and optional social/cloud service. Its official support pages describe these recorder fundamentals:

- **Automatic game detection:** supported games start capture when launched; Medal shows the detected game and stops game capture when it closes. Unsupported games can be added manually. It also offers manual switching and desktop capture. [Supported games and detection](https://support.medal.tv/support/solutions/articles/48000971430/) · [Game + desktop capture](https://support.medal.tv/support/solutions/articles/48001263799-how-to-screen-record)
- **Replay capture and session recording:** configurable clip lengths, multiple hotkeys for different durations, full-session recording, bookmarks, screenshots, and per-game Clip / Session / Off modes. [Recording settings](https://support.medal.tv/support/solutions/articles/48001271487-getting-to-know-medal-s-settings) · [Recording overview](https://support.medal.tv/support/solutions/articles/48001157618/)
- **Monitor and game switching:** desktop capture can target a chosen monitor, and Medal can switch from desktop capture to game capture when a game starts. [Screen recording settings](https://support.medal.tv/support/solutions/articles/48001263799-how-to-screen-record)
- **Hands-free and automatic clips:** voice clipping listens for “Medal, clip that”; Auto Clipping saves events for supported games such as kills, wins, and other game events. [Voice clipping](https://support.medal.tv/support/solutions/articles/48001265552-voice-clipping-and-system-language-compatibility) · [Auto Clipping](https://support.medal.tv/support/solutions/articles/48001167701-how-to-use-icymi)
- **Video and audio sources:** GPU/CPU encoder choice, resolution/FPS/bitrate settings, desktop or selected-app audio, per-source levels, microphone selection, noise suppression and push-to-talk. Video overlays include webcam, keyboard/mouse, and supported controller overlays. [Recording settings](https://support.medal.tv/support/solutions/articles/48001271487-getting-to-know-medal-s-settings) · [Video overlays](https://support.medal.tv/support/solutions/articles/48001274781/)
- **Library and editing:** searchable/filterable clips by game, tags, people, date and type; albums; multi-clip montages; a multitrack editor with detachable audio, captions, transitions, speed, zoom, freeze-frame, chroma key, filters, effects, GIFs and music. [Library](https://support.medal.tv/support/solutions/articles/48001164598-how-to-manage-clips-on-medal) · [Editor](https://medal.tv/editor) · [Editor upgrade](https://medal.tv/blog/posts/the-new-and-improved-medal-video-editor)
- **Sharing/community:** accounts, uploads, cloud sync, public/unlisted/private visibility, links, profiles, friends, reactions/comments, mobile access, and social discovery. [Medal Cloud](https://support.medal.tv/support/solutions/articles/48001258314-medal-cloud-faq) · [Windows overview](https://support.medal.tv/support/solutions/articles/48000959661/)

Medal's official support docs say voice clipping uses Windows voice detection and may depend on the Windows system language. This differs from HasteClip's bundled local keyword detector.

## What CLIPIT inherits from its Rust base

CLIPIT is a native Rust/egui desktop app, not a TypeScript/WebView app. The capture path and UI run without an embedded browser, which is a good fit for the low-overhead goal. The HasteClip base already provides:

- A replay buffer configurable from 5 seconds to 1 hour, with hotkey and voice-triggered save.
- Hardware encoding, game-window capture, whole-screen capture, and a selectable display source. The desktop currently exposes multiple displays, including different resolutions/arrangements.
- A local clip library, clip/session recording, bookmarks/markers, screenshots, search, collections, a player, and a non-destructive timeline editor with trim/split, multiple audio lanes, crop and export controls.
- Per-app audio sources, microphone and desktop audio, separate tracks, per-source meters/faders, microphone noise handling, webcam, compositing layers/scenes and presets.
- Local game identification uses Discord's game catalog, known game-store install paths, and the manual app list. The CLIPIT fork now auto-enrolls a recognized foreground game window and follows it across monitors. Unknown games/apps still need manual selection; this is not Medal's broad supported-title catalog.
- Event feeds exist for Counter-Strike 2, Dota 2, League of Legends and osu! naming. CLIPIT now has opt-in event auto-clips for CS2, Dota 2 and League of Legends, grouped until two seconds of event quiet. The osu! adapter names plays but does not auto-save events.
- Optional streaming and a share-link feature. For this personal build, cloud/community features are not a foundation requirement.

## The actual fundamentals gap

| Medal workflow | HasteClip/CLIPIT current state | Work required |
|---|---|---|
| Launch a recognized game and follow its window | The fork auto-detects a recognized foreground game using Discord/store metadata, adds it to Games and apps and follows its window across screens. Unlisted titles need manual enrollment. | Broaden and maintain the title catalog; show a clear detected-game status. Unknown apps remain a manual choice to avoid capturing unrelated windows. |
| Automatic desktop/game mode changes | The CLIPIT fork waits without starting capture, starts the replay buffer when a recognized game is found, follows its window, and stops an auto-started buffer when discovered game windows close. | **Verify in-game:** test launch, alt-tab, multiple games, minimize, close, and resource use on this PC. |
| Choose a display | Monitor picker is implemented. Whole-display capture remembers a display; a game-window source follows the selected game window when it moves to another display. | Show which display currently contains the followed game window and keep manual monitor capture easy to reach. |
| Hotkey clips at several lengths, screenshots, long sessions, bookmarks | Core hotkey, replay buffer, recording, screenshot and mark/save behaviors exist, but the UI/settings flow differs. | **P1:** make clip lengths and one-tap actions visible from the home surface. |
| Voice clipping | Offline phrase choices include the existing “HasteClip that” classifier and an openWakeWord “Hey Jarvis” model. Either phrase saves a clip when the replay buffer is running. A custom phrase such as “clip this” needs its own trained classifier; this is not a free-form speech recognizer. | Train and evaluate the exact requested “Jarvis, clip that” / “clip this” model with representative audio and false-trigger negatives. Keep the manual/hotkey path as fallback. |
| Automatic game-event clipping | Opt-in local event autosaves now work for CS2, Dota 2 and League kill/multikill feeds, after a 2-second quiet period. osu! events only label clips. Apex has no CLIPIT event adapter; Medal's May 2026 official event list does not list Apex either. | Add adapters only for games with reliable documented local event data or plugin support. Apex stays voice/hotkey-driven unless a safe local event API is identified. |
| Clips library and editing | Strong local library/editor foundation already exists; social discovery and cloud operations are intentionally outside the personal desktop MVP. | **P1:** refresh the main library/recorder UI and surface recent clips, capture status, game, monitor, audio and quick-save controls. |
| Keyboard/controller overlays and social features | HasteClip has source compositing and webcam; it does not currently match Medal's full keyboard/controller and social/community system. | **Later:** add only the local overlays the owner wants; do not build public feeds, accounts or cloud infrastructure for the personal goal. |

The earlier upstream screen showed a manual empty game list. The fork now auto-enrolls a recognized foreground game such as Apex and tracks its window. The machine has three displays (1920×1080, 1080×1920 portrait, 1920×1080); whole-display selection is present, and window capture follows a game across screens. The remaining display gap is visible status/mapping and end-to-end verification during an active game session.

## Reverse-engineering findings

I found **no public, complete reverse-engineering of Medal's desktop recorder or a compatible source drop-in**. The public material I could verify is narrower:

- Medal publishes an official local Auto Clipping API. A game can POST a structured event to `localhost:12665`, with an approved public key, to request a clip from the already-running Medal recorder. This is a documented integration API, not the recorder's source or an undocumented capture-engine reimplementation. [Official API](https://medal.tv/portal/docs/auto-clipping/api) · [Quickstart](https://medal.tv/portal/docs/auto-clipping)
- The old developer-docs repository is archived and points to the new official portal. [Archived docs repository](https://github.com/get-wrecked/medal-developers)
- Community repositories include generated clients for public Medal REST/API functionality, embedded players, clip listing/download, and bulk download. These concern public clip data or integrations; they do not expose Medal's private desktop recorder pipeline. [GMEXT-Medal](https://github.com/YoYoGames/GMEXT-Medal) · [Unofficial Rust API client](https://github.com/metruzanca/medaltv)

**Conclusion:** treat Medal as a product benchmark, not an engine we can reuse. HasteClip is the reusable Rust capture/editor base. We should reproduce the local game-detection and recording workflows in our own code, using documented OS/game APIs and avoiding dependencies on Medal's private endpoints.

## CLIPIT implementation order

1. **Verify game-only startup:** confirm game foreground detection, alt-tab, game close, and an unknown title; measure idle and in-game CPU/GPU use.
2. **Train the requested phrase:** create and evaluate a local “Jarvis, clip that” or “clip this” model; “Hey Jarvis” is a working preset, not arbitrary custom speech.
3. **Expand event autosaves safely:** support only documented game telemetry/plugins; Apex currently has no local event adapter.
4. **Polish capture status:** show current game, followed window/display, buffer state, voice state, and recent clips on the home screen.
5. **Verify supported event clips:** exercise CS2/Dota 2/League telemetry and check the resulting footage, event label, and save cue.

This is a private desktop app. A modified HasteClip derivative remains under its GPL-3.0-or-later license; the user's local-only use does not require building Medal's social platform or publishing CLIPIT.
