# API speech models implementation

- [x] Read feature maps, design system, settings and inference architecture.
- [x] Research official Gemini audio/generateContent and OpenAI audio/transcriptions protocols.
- [x] Add validated provider profiles, key rotation, bounded HTTP and protocol tests.
- [x] Integrate opt-in dictation routing, settings/CLI parity and native Rune controls.
- [x] Update feature documentation/catalog and inspect native light/dark editor snapshots.
- [x] Run final formatting and strict binary Clippy checks.
- [x] Complete isolated Nextest verification of the final settings/runtime changes.
- [ ] Regenerate Linux UI goldens in a Linux environment with native dependencies.

Design: Labs > API speech models, off by default. User-defined model IDs, Gemini
generateContent and OpenAI-compatible transcription endpoints. Up to 100 unique
keys per profile; persistent-in-process round robin, temporary cooldown on failed
keys, bounded attempts and total time. Network through src/net only, no redirects
with credentials, no logging secrets/audio/transcripts. Dictation only; meetings
and local transcription API retain their existing local contract.

Research sources:
- https://ai.google.dev/gemini-api/docs/audio (inline audio total request <20 MB)
- https://ai.google.dev/api/generate-content (inlineData; candidates; thought filtering)
- https://ai.google.dev/gemini-api/docs/rate-limits (quota per project, not key)
- https://ai.google.dev/gemini-api/docs/deprecations (avoid fixed legacy model choices)
- https://platform.openai.com/docs/guides/speech-to-text (multipart WAV; JSON text; 25 MB)

Verification checkpoint (2026-11-30):
- Native `cargo check --locked --bin hex`, test-code type checking,
  `cargo fmt --all --check`, and `cargo clippy --locked --bin hex -- -D warnings`
  passed. Native builds use `TRANSCRIBE_CMAKE_ARGS=-DTRANSCRIBE_VULKAN=OFF`
  because the Vulkan SDK is absent; this is a build-process override only.
- The isolated Nextest run covered 932 cases: 930 passed and two existing
  local-model test fixtures incorrectly assumed the host language was English.
  Both fixtures now explicitly start from `TranscriptionSelection::default()`;
  production locale/selection behavior is unchanged. The complete settings
  rerun then passed 155/155, including both repaired fixtures and two new
  persistence regressions. Across these runs, all 934 distinct selected cases
  passed (cloud protocol/100-key rotation, engine ordering, settings, CLI,
  Labs catalog/gates, Rune UI, i18n, accessibility and durable writes).
- New persistence checks cover a 100-key profile/selection round-trip and
  recovery from malformed credentials without losing unrelated settings;
  the exact original file is backed up before saving repaired settings.
- The check helper's 14 Nix-pin tests and Cargo.lock pin validation passed.
- Both light/dark full-height editor snapshots were rendered and inspected on
  Windows. `site/src/labs.json` is regenerated and passes its catalog check.
- Archive-aware code-shape measurement covered 1,272 sources with no hard
  failures. Existing soft size warnings and unrelated test-only Rust warnings
  remain; the CPU build also emits the expected unused Vulkan delay-load warning.

Environment/resume details:
- This is a source archive without `.git`. Original `scripts/check` stops at
  git-based source enumeration. Its filtered path runs through the existing
  `check-archive` helper in `%LOCALAPPDATA%/Temp/opencode/hex-check-tools`, using
  the official temporary Nextest binary and the repository's timeout/isolation
  configuration. Source sizing was measured with code-shape.py's own functions.
- The generated `target` is a junction to a separate drive after the first
  build filled C:. The native debug executable is `target/debug/hex.exe`.
- No build/test process is pending. Remaining verification needs a Linux
  environment with pkg-config, ALSA development libraries and the Vulkan shader
  compiler: regenerate and inspect the UI goldens before a PR is merge-ready.
- No live provider keys have been supplied. Real microphone/cloud dictation
  and provider-side acceptance have not been exercised; do not claim that proof.

Local installation completed (2026-11-30, explicitly requested): rebuilt with
`HEX_LOCAL_BUILD=1` and Vulkan off, verified the staged and installed SHA-256,
gracefully quit the previous managed app, and replaced its 3.5.2 executable in
the existing per-user installation. Settings, history, models, console launcher,
shortcuts and uninstall registration were retained. Enabled the cloud-stt Lab
through Hex's CLI and opened Settings. Explorer launched the resident app outside
the command runner's job; the control API confirms one running installed process,
an open settings window and an enabled listener. The temporary old executable
was deleted after verification. The local-build stamp disables self-updates so
an official build cannot silently replace this custom API implementation.

Fork handoff packaging:
- [x] Confirm MIT license and review the source archive and upstream contribution policy.
- [x] Identify pinned upstream base `b6cddafaca648a8bcba354b7e4fb4f50756336b7`; unchanged snapshot files match its Git blob hashes.
- [x] Add Persian handoff instructions and repeatable packaging/import tooling; seven offline regression tests pass on Python 3.10.
- [x] Verify ZIP CRC/checksums and replay the patch against a real clean clone of the pinned upstream commit; the initial package's 2,808 source files matched byte for byte after import, with HEAD unchanged.
- [x] Clarify Windows line-ending setup and exclude the public upstream Cloudflare account cache from source ZIPs; all seven offline tool regressions still pass.

The source-only handoff contains a Persian guide, a pinned-base patch, a dry-run
importer, provenance metadata, per-file SHA-256 checksums and optional fixture UI
previews. The packaging command validates patch replay and ZIP contents before
completing. Its allowlist excludes unlisted files and build output; unchanged
upstream workflow/signing/updater files are included as public source only.
Publishing GitHub code, enabling fork workflows, live-provider verification and
Linux golden regeneration are tasks for the receiving maintainer, not actions
performed by the handoff scripts.

Post-handoff cleanup (explicitly requested): removed the generated build tree
and its `target` junction, temporary Nextest/check tooling, downloaded Git tree
metadata, install probes and temporary UI snapshots. The installed application,
source, personal settings/models/history and the validated handoff ZIP remain.
The ZIP and standalone Persian guide were found on the Desktop after being moved
out of the workspace; its SHA-256 still matches the delivered sidecar. Future
source builds must regenerate `target`, and future isolated checks need Nextest
installed again. Previews remain inside the delivered ZIP.
