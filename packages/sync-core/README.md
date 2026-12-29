# RimeFlow Sync Core

`rimeflow-sync-core` 是 RimeFlow 的跨平台同步核心（Rust `rlib` / `staticlib` / `cdylib`）。

当前已实现：

- 版本化协议依赖（`rimeflow-protocol` v1）。
- 端到端加密与配对原语（`src/crypto.rs`：Ed25519、X25519、HKDF-SHA256、ChaCha20-Poly1305）。
- 共享传输层与状态机（`src/client.rs`：`SyncClient`、`HttpTransport`、`StdHttpTransport`、`SyncSession`、去重、回环抑制、断线退避与撤销停机）。
- C ABI（`include/rimeflow_core.h`、`src/ffi.rs`）与 Android JNI 桥接（`src/jni_bridge.rs`）。

三端共用同一个带状态的 `RimeFlowClient`：macOS / Windows 通过 C ABI 驱动，Android 通过
JNI（`RimeFlowNative.client*`，1:1 映射 `rimeflow_client_*`）驱动。状态机、游标、ACK、去重、
回环抑制、重连退避、配对签名与加解密都只在 Rust 中实现；宿主只负责执行核心返回的
`HttpRequest` / `WsAction`，持久化 `export_state` 快照，并处理各平台的剪贴板读写与安全存储。
`StdHttpTransport` 仅用于本地 `http://` 测试与 CLI 工具。
