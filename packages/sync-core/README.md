# RimeFlow Sync Core

`rimeflow-sync-core` 是 RimeFlow 的跨平台同步核心（Rust `rlib` / `staticlib` / `cdylib`）。

当前已实现：

- 版本化协议依赖（`rimeflow-protocol` v1）。
- 端到端加密与配对原语（`src/crypto.rs`：Ed25519、X25519、HKDF-SHA256、ChaCha20-Poly1305）。
- 共享传输层与状态机（`src/client.rs`：`SyncClient`、`HttpTransport`、`StdHttpTransport`、`SyncSession`、去重、回环抑制、断线退避与撤销停机）。
- C ABI（`include/rimeflow_core.h`、`src/ffi.rs`）与 Android JNI 桥接（`src/jni_bridge.rs`）。

原生桌面端通过 `RimeFlowClient` C ABI 驱动状态机，并由平台自身网络栈（macOS `URLSession`、Windows `WinHTTP`）执行 HTTPS / WSS 请求；`StdHttpTransport` 仅用于本地 `http://` 测试与 CLI 工具。安全存储（Keychain / DPAPI）与剪贴板读写仍由各端宿主实现。
