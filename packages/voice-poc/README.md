# RimeFlow voice WAV probe

Development-only smoke test for the shared `voice-protocol` client and
`voice-helper` runtime. It reads a 16 kHz mono WAV file, feeds it to X-ASR over
the framed helper protocol, prints streaming partial results, and finishes
with the refined offline result. It never opens a microphone or an audio
output device.

```sh
CARGO_TARGET_DIR=../target cargo run --locked -- \
  <voice-helper> <input.wav> <x-asr-model-dir>
CARGO_TARGET_DIR=../target cargo run --locked -- \
  <voice-helper> <input.wav> <x-asr-model-dir> --cancel
```

Build the matching helper from `voice-core` (`cargo build --release -p
voice-runtime`) or point at a released runtime binary.

Use `--chunk-ms 250` to change the PCM feed cadence and `--hotwords <text>` to
pass a pre-encoded hotword string. Cancel mode closes the session after roughly
half the audio and verifies that the closed session rejects further input.

This binary is a core-consumer probe, not the shipped input-method integration.
The production desktop path will keep inference out of process behind the
shared voice runtime boundary.
