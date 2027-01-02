# 离线语音核心迁移、共享产物与 macOS 接入验证

状态：2027-01-02 `voice-core v0.5.0` 已新增纯 C ABI 契约层 `voice-ffi`；
`voice-artifacts` 的 `runtime-manifest.json` 已更新到签名运行时 `2.0.4-4`
（含 `asr.offline.qwen3` 能力标记，同时保留 `2.0.4-3` 归档用于回退）。
RimeFlow 三端已补齐统一的在线语音契约与会话守卫：macOS 新增可选动态加载
C ABI 适配层（`RimeFlowVoiceFFIProvider.swift`），Windows 新增纯 C++17 契约
头文件，Android 新增纯 Kotlin 契约模块（不打包离线运行时或私有实现）。
真实麦克风、线上渠道联调、输入法真机上屏和正式签名打包仍未验证。

## 已实现

- SayMint 的离线推理核心已迁移到公开仓库
  [voice-core](https://github.com/tianwening/voice-core) 的
  `crates/voice-offline`，帧协议和常驻 helper 状态机也迁入
  `crates/voice-protocol` / `crates/voice-runtime`；`v0.3.0` 新增共享清单与校验
  契约 `crates/voice-distribution` 及纯文本清理 `crates/voice-text`；`v0.4.0`
  新增在线 provider 契约与会话事件守卫 `crates/voice-api`、`voice-text` 有序
  后处理链、helper 会话活跃/空闲回收接口、Qwen3 能力标记、发布资产预检脚本与 CI。
- `voice-offline` 保持纯推理边界：只接收显式模型/资源路径和 PCM，不做网络、
  下载、验签、设置、UI、进程协议或麦克风采集。
- 新版 SayMint 已删除本地 `crates/sherpa-core`，`sherpa-proto` 与 `sherpa-helper`
  变为共享 `voice-protocol` / `voice-runtime` 的兼容薄壳，并继续上报
  `asr.offline.qwen3`、跟踪 helper 活跃会话供空闲回收使用。
- RimeFlow 开发探针 `packages/voice-poc` 通过固定 git tag 使用
  `voice-protocol v0.4.0`，显式拉起 `voice-helper` 进程，经帧协议完成预热、
  流式、final 和取消。它是独立工作区，不进入 `packages/` 主 Cargo 工作区，
  也不会被输入法客户端打包；探测进程本身不链接 `voice-offline` 或
  `sherpa-onnx`。
- 探针只读取 WAV 并向识别核心送入 16 kHz 单声道 PCM，不打开麦克风、音频输出
  或声学监听链路。
- `voice-core` 的 `voice-artifacts` Release 存放共享运行时和 X-ASR 分片，模型
  清单与运行时归档沿用既有 minisign 签名；RimeFlow 默认从该 Release 下载，
  SHA-256 与签名都由客户端再次校验。
- RimeFlow macOS 客户端新增默认关闭的语音设置页、按住说话快捷键、非激活 HUD、
  麦克风权限请求、16 kHz 单声道音频适配、常驻 helper 帧协议连接、流式 partial
  和松手后的离线整句精修。标点由当前 X-ASR 自带；独立标点模型与 AI 润色仍是
  后续阶段，未塞进 ASR 核心。客户端不播放任何提示音。
- macOS 包管理器使用有界并发分片下载（最多 6 路）、瞬时 HTTP 失败重试、跨失败/
  取消保留已完成分片以支持续传、安装前磁盘空间预检、运行时 `--self-check`、
  更新失败保留旧版本、成功后清理旧运行时与模型分片缓存。模型清单校验同时检查
  分片数量与大小一致性。
- RimeFlow macOS 的后处理接口按“清理 → 可选标点 → 可选 AI 润色”串联；任一可选
  阶段失败或返回空文本时保留上一阶段结果并记录失败，空输入不会转发给后续阶段。
  当前默认只执行清理，尚未接入独立标点模型与 AI 润色 provider。
- RimeFlow macOS 侧同时提供 `RimeFlowVoiceProvider` /
  `RimeFlowVoiceProviderSession` 协议与 `RimeFlowVoiceSessionGuard`，与共享
  `voice-api` 保持相同的 stale session、重复 final 与取消后迟到结果丢弃语义；
  具体网络 provider 尚未实现。

## 验证记录

验证环境：2027-01-02，Apple M1 Pro（arm64），macOS 27.3。使用本机 SayMint
数据目录中已有的 X-ASR 模型文件；模型和测试 WAV 均未提交到仓库。测试 WAV
由系统 TTS 静默写入文件（`say -o`），时长 6.228 秒，未经过麦克风。

运行命令（在 `packages/voice-poc` 下）：

```sh
CARGO_TARGET_DIR=../target cargo run --locked -- \
  <voice-helper> <input.wav> <x-asr-model-dir>

CARGO_TARGET_DIR=../target cargo run --locked -- \
  <voice-helper> <input.wav> <x-asr-model-dir> --cancel
```

`voice-helper` 可由 `voice-core` 的 `cargo build --release -p voice-runtime`
生成。

### 完整识别

- 预热成功，流式会话输出 11 次 partial 更新。
- 最终离线精修结果为
  `今天我们来测试一下离线语音输入， 看看识别结果是否准确。`
- 只调用流式 `finish` 且不补尾静音时，结果停在
  `今天我们来测试一下离线语音输入， 看看识别结果是否`；探针随后使用
  0.2 秒首静音 + 0.8 秒尾静音调用离线 X-ASR 精修，得到完整句子。这与 SayMint
  已验证的“流式预览 + 松手离线精修”行为一致。

### 取消

- 送入约 3.25 秒后调用 `asr_online_close`。
- 关闭后的会话拒绝继续 `asr_online_feed`，探针输出
  `cancelled after_ms=3250 session=1 closed_input_rejected=true`。
- 探针退出后 helper 关闭；完整验证没有打开麦克风、音频输出或监听设备。

### macOS 客户端与共享产物

- `make debug RIMEFLOW_BUILD=1 RIMEFLOW_ALLOW_UNSIGNED=1 ...` 构建成功（仅生成
  Debug 应用，未打包或安装到系统输入法目录）。
- `scripts/verify-voice-core.sh` 验证 BLAKE2b-512 标准向量、prehashed/legacy
  minisign、篡改拒绝、快捷键冲突、文本清理与中英技术术语规范化的跨语言一致性、
  后处理阶段顺序与失败回退、20 秒离线分段、模型分片数量校验和真实
  `model-manifest.json` 验签，全部通过。
- `scripts/verify-voice-packages.sh` 生成临时签名与多分片压缩包，验证有界并发
  下载、HTTP 503 重试、失败后分片续传、取消、磁盘不足拒绝、分片顺序拼接、
  原子安装、运行时自检拒绝与回滚、运行时/模型更新失败保留旧版本、恶意归档路径
  拒绝、过期运行时清理、清单篡改拒绝、卸载和清理，全部通过。
- `scripts/verify-voice-pipeline.sh` 只读 TTS WAV，不打开麦克风或音频输出，经
  Swift pipeline → `voice-helper` → X-ASR 流式 partial → 离线精修，最终得到
  `今天我们来测试一下离线语音输入，看看识别结果是否准确。`
- `scripts/verify-voice-live.sh` 从公开 `voice-artifacts` Release 真实 HTTPS
  下载并验签运行时与 X-ASR 分片，安装后运行发布版 helper 的 `--self-check`
  和同一静默 WAV，再执行卸载，全部通过。
- `packages/voice-poc` 使用 `voice-protocol v0.4.0` 与本机 `v0.4.0` debug
  helper 重跑静默 WAV，得到 11 次 partial 与完整离线 final；未打开麦克风或音频输出。
- SayMint 新版重写仓固定 `voice-core v0.4.0`（`0bf56bd`）：移除本地
  `sherpa-core` 后，`sherpa-proto` / `sherpa-helper` 编译通过，
  `crate::localasr` 28 项普通测试通过（5 项依赖真实模型的用例保持 ignored），
  `cargo check` 主程序通过，helper `--self-check` 上报
  `asr.offline.qwen3` 且版本为 `0.4.0`。
- `voice-core` 的 `scripts/verify_voice_artifacts.py` 已对真实 staging
  目录（runtime `2.0.4-3` 三平台归档与 X-ASR 分片）完成预检通过。

## 未验证 / 不在本次范围

- 真实麦克风采集、权限弹窗、设备切换、音频格式转换硬件路径和 VAD。
- 将 Debug 应用安装为系统输入法后的快捷键、焦点/密码框、HUD 视觉与上屏实测。
- C ABI/JNI、Windows/Android 接入、Intel Mac、正式签名打包/公证和发布。
- 在线 provider 的具体网络传输与真实渠道联调；`voice-api` 目前只包含共享契约、
  会话守卫与模拟实现测试。
- 独立标点模型与 AI 润色的真实 provider；RimeFlow 目前只有后处理接口和失败回退。
- 真实在线 provider 动态库的接入与端到端联调（公开仓库仅保留契约与可选动态加载入口）。
- Windows `WeaselServer` 与 Android `InputMethodService` 的实际录音、候选联动与上屏接线。
- 性能、内存、耗电，以及真实慢网络/跨进程重启下的下载恢复基准。
