# Upstream credits and license notes

## HasteClip

CLIPIT is a modified derivative of [HasteClip](https://github.com/HasteClip/hasteclip), copyright Kaillr. The local source snapshot began at upstream commit `9574a2b` and is licensed under the GNU General Public License, version 3 or later. The original [LICENSE](LICENSE), source notices, and upstream [trademark terms](TRADEMARKS.md) remain with this project.

The CLIPIT changes include game-aware replay startup, optional local telemetry clips, configurable offline voice commands, updated UI and application branding, original CLIPIT artwork, and removal of the upstream feedback UI. The project continues under GPL-3.0-or-later; the CLIPIT changes do not relicense HasteClip.

Private local use is allowed. If this modified program is conveyed to someone else or integrated into a distributed Veiled application, follow GPL-3.0-or-later for the combined derivative and provide the corresponding source and notices required by the license. The GNU project explains the GPL conditions in its [license text](https://www.gnu.org/licenses/gpl-3.0.html) and [FAQ](https://www.gnu.org/licenses/gpl-faq.html).

HasteClip's name and icon are not covered by its software license. CLIPIT uses a different name and original artwork; see [TRADEMARKS.md](TRADEMARKS.md).

## Voice recognition

Voice commands use the `utter` Rust decoder and the Vosk small English model. The model is downloaded on demand, verified against the published SHA-256, and stored locally. See [`VOSK_MODEL_NOTICE.txt`](VOSK_MODEL_NOTICE.txt) and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

## Repository lineage

The CLIPIT source is maintained in the CLIPIT repository. The HasteClip remote is retained as `upstream` for source provenance; release builds and updates use CLIPIT's own repository.
