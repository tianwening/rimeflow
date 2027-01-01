# 离线语音核心迁移与 WAV 探针验证

状态：2027-01-01 已完成核心迁移、共享 helper/protocol 抽取和开发探针验证；
**尚未实现输入法界面、录音、资源下载或快捷键**。本文只记录已实测范围。

## 已实现

- SayMint 的离线推理核心已迁移到公开仓库
  [voice-core](https://github.com/tianwening/voice-core) 的
  `crates/voice-offline`，帧协议和常驻 helper 状态机也迁入
  `crates/voice-protocol` / `crates/voice-runtime`，当前 `v0.2.0`。
- `voice-offline` 保持纯推理边界：只接收显式模型/资源路径和 PCM，不做网络、
  下载、验签、设置、UI、进程协议或麦克风采集。
- RimeFlow 开发探针 `packages/voice-poc` 通过固定 git tag 使用
  `voice-protocol v0.2.0`，显式拉起 `voice-helper` 进程，经帧协议完成预热、
  流式、final 和取消。它是独立工作区，不进入 `packages/` 主 Cargo 工作区，
  也不会被输入法客户端打包；探测进程本身不链接 `voice-offline` 或
  `sherpa-onnx`。
- 探针只读取 WAV 并向识别核心送入 16 kHz 单声道 PCM，不打开麦克风、音频输出
  或声学监听链路。

## 验证记录

验证环境：2027-01-01，Apple M1 Pro（arm64），macOS 27.3。使用本机 SayMint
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

## 未验证 / 不在本次范围

- 输入法界面、快捷键、真实麦克风、辅助功能/输入法权限和上屏。
- C ABI/JNI、模型下载、签名更新、安装回滚和运行时签名公证。
- Windows、Android、Intel Mac 和性能/内存/耗电基准。
