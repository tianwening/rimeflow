# 测试与验证说明

本文记录 RimeFlow Phase 0 实际执行过的本地测试、GitHub Actions 结果、未执行项和复现方式。
未执行的验证不会标记为通过。

## 1. 验证原则

- 只记录实际命令、实际退出状态和可复现的 CI 运行记录。
- 区分“源码静态确认”“构建通过”“安装通过”“运行态通过”，不互相替代。
- 不在日志、测试夹具或 CI 中使用真实剪贴板内容、用户词库、私钥或配对材料。
- Phase 0 只验证上游原版构建与项目骨架；设备同步和完整输入法运行验证属于后续阶段。

## 2. 本地环境

检查日期：2026-12-28。

| 项目 | 实际结果 |
| --- | --- |
| 主机 | macOS arm64、Darwin 27.3.0、16 GiB 内存 |
| Windows 主机 | 同一局域网 Windows 11 x64，经 SSH 别名 `windows-pc` 访问；官方 Weasel 0.18.0 以 `D:\Software\weasel-0.18.0` 安装并作为恢复基线备份 |
| Git | 2.54.0 (Apple Git-157) |
| GitHub CLI | `gh` 2.73.0，已登录 `tianwening`，具备 `repo` 等所需 scope |
| Node.js / pnpm | Node 24.14.1 / pnpm 11.3.0 |
| Rust | cargo/rustc 1.100.1（Homebrew）；x86_64 交叉编译临时使用 `/tmp` 下官方 rustup 1.101.0，不修改全局工具链 |
| CMake / Swift | CMake 4.5.1 / Swift 6.4.4 |
| Xcode | `/Applications/Xcode.app` 为 Xcode 27.3；当前 `xcode-select -p` 仍指向 Command Line Tools，设置 `DEVELOPER_DIR` 后 `xcodebuild` 可用 |
| Java / Android SDK | 无可用 Java Runtime；`ANDROID_HOME` 未设置，SDK Manager 无法确定 SDK root |
| Docker | 未安装 |
| Windows 工具链 | Windows 11、Visual Studio 2022 Community 17.14.38010.16、MSVC `14.44.35207`、ATL/MFC、Windows SDK `10.0.26100.0`、Boost 1.84.0、NSIS 3.13、WinSparkle 0.9.2、`signtool.exe` 10.0.26100.0；Windows 无 `pnpm` |
| 商业签名材料 | 无 Apple Developer ID、Windows 商业 CA 证书、Android Release Keystore；已生成项目自己的 macOS/Windows 固定自签名证书，材料保存在仓库外本地目录并配置 GitHub Secrets |

`sh scripts/check-environment.sh` 可复现上述环境检查，并校验当前子模块 pin。

## 3. 本地实际验证

| 验证项 | 命令 | 结果 | 说明 |
| --- | --- | --- | --- |
| 仓库与环境基线 | `sh scripts/check-environment.sh` | 通过 | 报告工具版本、GitHub 登录和子模块 pin；检测到 `/Applications/Xcode.app` 中的 Xcode 27.3，并保持全局 `xcode-select` 不变 |
| 子模块 pin 与 remote | `node scripts/verify-pins.mjs --remotes` | 通过 | 三个客户端 HEAD、gitlink、remote、base commit 祖先关系以及统一 librime gitlink 均一致 |
| 上游版本与 Fork 关系 | `node scripts/check-upstreams.mjs` | 通过 | 三个 pin 均等于对应上游最新 Release，Fork 关系正常 |
| 上游许可证文件 | `node scripts/check-licenses.mjs` | 通过 | Weasel、Squirrel、Trime、librime、server 和根 LICENSE 均存在 |
| Trime 键盘资源 | `sh scripts/check-trime-assets.sh` | 通过 | `qwerty` 存在；`t9`/`nine_key` 未包含；运行时未验证 |
| macOS 稳定自签名脚本 | `scripts/signing/generate-macos-cert.sh` + `import-mac-cert.sh` + `check-sign-identity.sh`（临时输出与独立测试钥匙串） | 通过 | OpenSSL 4.1.1 生成 CN=`RimeFlow Stable Signing`、RSA 2048、7300 天证书；独立钥匙串导入、幂等重入、`--check`、`--cleanup` 及搜索列表恢复均通过；探针 requirement 绑定 `certificate leaf`。另实测 Subject 加 `O` 会变成 `certificate root`，故生成器只保留 CN |
| 真实 Squirrel.app 固定重签与 DR 稳定性 | 对 CI 产物 `Squirrel-1.1.2.pkg` 内的 `Squirrel.app` 运行 `package/sign_app_self_signed`，修改资源后重签（临时证书与生产证书各验证一次） | 通过 | `codesign --verify --deep --strict` 通过；`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`；生产证书 requirement 恒为 `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；模拟重建后 CDHash 变化（`3f1d3603...` → `d68d4cba...`）而 requirement 不变；`spctl` 拒绝（未受系统信任，预期） |
| macOS Squirrel 默认兼容构建 | `RIMEFLOW_BUILD=0 DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer ARCHS='arm64 x86_64' SQUIRREL_BUNDLED_RECIPES='lotem/rime-octagram-data lotem/rime-octagram-data@hant' RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" ./action-build.sh archive` | 通过 | Xcode 27.3；保持上游 `im.rime.inputmethod.Squirrel`、`Squirrel_Connection`、`~/Library/Rime` 与上游 InfoPlist 本地化；生成 `Squirrel-1.1.2.pkg` 56,359,439 bytes，SHA-256 `b354bf985021e0f53ce18d84695e778072bf74cb6ff57f9973929539970d6c2f`；`Squirrel.app` CDHash `bb071f72ee19185a2f89151d68f9747f99cc7f72` |
| macOS RimeFlow 独立标识构建 | 同上并设置 `RIMEFLOW_BUILD=1` | 通过 | 生成 `RimeFlow.app`/`RimeFlow-1.1.2.pkg`；Bundle ID `io.github.tianwening.rimeflow.inputmethod`，输入源 `.Hans`/`.Hant`，连接名 `RimeFlow_Connection`，数据目录 `~/Library/RimeFlow`；InfoPlist 本地化为 `流韵输入法`/`流韻輸入法`；无上游 `SUFeedURL`/`SUPublicEDKey`，更新菜单隐藏；PKG 56,359,521 bytes，SHA-256 `9e7c49c898d536ed03271e287496d2f9781c528435abe2c34cd52730da8730d3` |
| macOS 品牌图标构建与产物 | 本地 Xcode 27.3 分别执行 `RIMEFLOW_BUILD=0/1`；CI run `52466292438`（`e96ef17`，Xcode 16.4，`rimeflow_build=true`、`require_signing=true`） | 通过 | 本地 RimeFlow 模式只含 `RimeFlow.icns`/`rimeflow.pdf`，上游模式只含 `Rime.icns`/`rime.pdf`；CI 产物 `RimeFlow-1.1.2.pkg` 54,735,757 bytes，SHA-256 `8c430adeac951dc724dbd596f1572fb9e5c69dbb97fb9b4fa7e2cbdde3f95e11`，解包后两个图标与仓库源文件 SHA-256 一致，`CFBundleIconFile=RimeFlow.icns`，`verify-macos-app.sh` 与 `codesign --verify --deep --strict` 通过 |
| macOS PKG 载荷与 arm64 冒烟 | `pkgutil --expand-full` + `codesign --verify --deep --strict` + `<app> --help` + `spctl --assess` | 通过 | 两个 PKG 外层无签名（预期）；内部应用为 81 MB、含 63 MB `SharedSupport`、OpenCC 1.4 和两个 `.gram`；`x86_64 arm64` 通用；`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、无 Team ID；arm64 上 `--help` 实际加载并链接 `librime 1.19.0`；`spctl` exit 3 拒绝（未受系统信任，预期）；Rosetta 不可用，未做 x86_64 运行态验证 |
| macOS RimeFlow PKG 安装脚本与签名 | 解包 `RimeFlow-1.1.2.pkg` 检查 `PackageInfo`、`postinstall`、`codesign` | 通过 | 安装位置 `/Library/Input Methods`，`app_name="RimeFlow"` 已烘焙进 `postinstall`，不会回退到 `Squirrel.app` 或 kill Squirrel；designated requirement 为 `identifier "io.github.tianwening.rimeflow.inputmethod" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；CDHash `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`；`codesign --verify --deep --strict` 通过 |
| macOS RimeFlow 系统安装 | 安装 `RimeFlow-1.1.2.pkg` 后检查 `/Library/Input Methods`、`pkgutil --pkg-info`、`codesign`、TIS 与官方 Squirrel | 部分通过 | `RimeFlow.app` 已安装在 `/Library/Input Methods/RimeFlow.app`，回执包 ID 为 `io.github.tianwening.rimeflow.inputmethod`；签名、固定 leaf、严格校验通过，CDHash `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`；官方 `Squirrel.app` 仍共存；TIS 列表尚未刷新出 RimeFlow，需用户注销/重新登录后再验证输入源启用与真实输入 |
| macOS 产物门禁脚本 | `scripts/verify-macos-app.sh <app> <bundle-id>` | 通过 | 对 Squirrel 和 RimeFlow 两个应用均通过：校验架构、librime `1.19.0`、OpenCC/词频资源、输入源 ID、连接名、标准安装目录、无旧注册路径；RimeFlow 额外确认没有上游 Sparkle key，图标元数据指向 RimeFlow 且含 `RimeFlow.icns`/`rimeflow.pdf`、不含上游图标 |
| macOS `add_data_files` 幂等性 | 在干净工程状态连续运行两次 `package/add_data_files`，比较 SHA-256 并检查 PBX 对象 ID 唯一性 | 通过 | 首次登记缺失资源，二次运行输出 “found” 且工程文件哈希不变；重复对象定义 0 个；修复了上游 1.1.2 的 `detenele`/`terra_pinyin_12345` 重复 ID 和旧脚本固定递增 ID 冲突 |
| macOS 隔离 Rime 部署 | `rime_deployer --build <临时 user_dir> <app>/Contents/SharedSupport <临时 staging>` | 通过 | 对 Squirrel 和 RimeFlow 包内 `SharedSupport` 均生成 `luna_pinyin.prism.bin`、`reverse.bin`、`table.bin`、`schema.yaml` 与 `stroke.*`；未读写 `~/Library/Rime` 或创建 `~/Library/RimeFlow`，说明包内 librime/OpenCC/插件共享数据可用 |
| macOS 通用 Sync Core 与 Swift FFI | `scripts/verify-macos-ffi.sh` | 通过 | 生成 `librimeflow_sync_core.a` 与 `.dylib`，均为 `x86_64 arm64`；arm64 静态/动态探针实际输出 `abi=1 version=0.1.0 echo=0.1.0 written=6`；x86_64 静态/动态链接均通过，dylib install name 为 `@rpath/librimeflow_sync_core.dylib`，无本机构建路径 |
| Windows 固定签名与 Weasel 打包 | 真实 Windows 11 主机运行 `generate-windows-cert.ps1`、`sign-windows-artifacts.ps1`、`package-windows-weasel.ps1` 及 `signtool verify`/篡改检查 | 通过 | 生成生产证书 SHA-1 `495491888456310D5F086EE86472320A28D8508E`（SHA-256 `44333AC37481FD263606B604E4B43403ACC2FC9630794F9D201F051CCD67FE92`，有效期至 2046-12-28）；7 个 Weasel 自有 EXE/DLL 与最终安装包均由该证书签名；重复签名/重新打包文件哈希变化而签名者不变；篡改后 `HashMismatch`；PFX 路径签名后 `Cert:\CurrentUser\My` 无残留；`signtool verify /pa` 仅因自签名根未受信任而失败（预期）；第三方 `rime.dll`/`WinSparkle.dll`/`7z`/`curl` 保持未签名 |
| Windows 安装、TSF 与卸载恢复 | 在 Windows 11 上线执行签名安装包 `/S /NORESTART`、签名校验、`ime-runtime-test.ps1`、卸载并恢复官方 0.18.0 备份 | 通过（含上游残留说明） | 安装退出码 0；安装目录（`D:\Software\weasel-0.18.0`）及 `System32`/`SysWOW64` 的 Weasel DLL 哈希与构建输出一致、签名者匹配；签名版真实输入 `nihao` 上屏 `你好`（`ime-runtime-test-signed-result-2-20261228.json`）；卸载退出码 0，注册表/进程/系统 DLL 清理，但上游卸载仍留下 `data` 目录且 TIP 键因 `Microsft` 拼写缺陷残留；随后官方 0.18.0 备份恢复，所有哈希和语言配置核对通过。先前官方恢复状态的 `ime-runtime-test-result-4.json` 也通过；后续两次自动化复测仅因 `foreground_ok=false` 未发送按键，不是输入法报错 |
| Windows signed CI 产物实机复验 | 下载 run `52324039182` 的 `rimeflow-weasel-signed` 与 `rimeflow-weasel-signing-report`，在 Windows 11 执行安装、签名/哈希核对、TSF 输入、卸载和官方 0.18.0 恢复 | 通过（含上游残留说明） | 安装包 `weasel-0.18.0.1.f5941e0-installer.exe` 13,159,440 bytes，SHA-256 `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd` 与 CI 报告一致；Authenticode 签名者 `CN=RimeFlow Stable Signing, O=RimeFlow`（`495491888456310D5F086EE86472320A28D8508E`；自签根未信任故状态 `UnknownError`，预期）；静默安装退出码 0，5 个安装 EXE/DLL 与 `System32`/`SysWOW64` 的 `weasel.dll` 均为固定证书签名；TSF 真实输入 `nihao`→`你好`；卸载退出码 0（复现上游 `data`/TIP 键残留）；官方恢复 12/12 项检查通过；原版恢复后选中 Weasel TIP 的 TSF 冒烟 `nihao`→`你好` 通过，语言列表恢复为原始两项（微软拼音 + Weasel） |
| Windows 品牌图标构建与安装器图标 | CI run `52464474667`（`cd285db`，`rimeflow_build=true`、`require_signing=true`）；在 Windows 11 对安装包提取图标（未安装运行） | 通过（编译与静态图标）；运行时待实测 | `rc.exe` 对 WeaselServer、WeaselTSF、WeaselDeployer、WeaselSetup 均传入 `/D RIMEFLOW_BUILD=1` 并成功编译；NSIS 生成签名安装包 `weasel-0.18.0.4.a0e70af-installer.exe` 13,183,248 bytes，SHA-256 `2ea47099a44f5789e57ba16d98aea9ef0478cdf20d2b39e14077318d1df1bf6c`；通过 `ExtractAssociatedIcon` 从安装包提取到新「文」图标；未安装该包，未实测托盘、任务栏、候选窗图标和用户词库保留 |
| Android 自签名脚本 | `bash -n scripts/signing/generate-android-keystore.sh` | 部分验证 | Shell 语法通过；本机无可用 Java Runtime，未运行 `keytool`；Android Release Keystore 与 Gradle 签名配置尚未接入 |
| Rust 测试 | `cargo test --manifest-path packages/Cargo.toml --workspace` | 通过 | protocol 1 个、sync-core 4 个，共 5 个测试；doc test 0 个 |
| Rust Clippy | `cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings` | 通过 | 无警告 |
| Rust 格式 | `/opt/homebrew/bin/rustfmt --edition 2021 --check <workspace 源文件>` | 通过 | 本机直接运行 `sh scripts/test-public.sh` 时，`cargo fmt` 因 `stable-aarch64-apple-darwin` 未安装 `rustfmt` 而失败；已直接调用本机 rustfmt，其余 Clippy/test 单独通过；CI 的 `cargo fmt --check` 通过 |
| 服务端依赖 | `pnpm --dir server install --frozen-lockfile` | 通过 | Node 24 / pnpm 11.3.0 |
| 服务端类型检查 | `pnpm --dir server typecheck` | 通过 | `tsc --noEmit` |
| 服务端单元测试 | `pnpm --dir server test` | 通过 | 4 个测试全部通过：health、ready、meta、端口配置 |
| 服务端构建 | `pnpm --dir server build` | 通过 | 生成 `server/dist`，该目录不提交 |
| 服务端进程冒烟 | 启动 `node server/dist/index.js`，检查 HTTP 与 WebSocket | 通过 | `/healthz`、`/readyz`、`/api/v1/meta` 返回 200；`/ws` 返回 `sync_not_implemented` 并以 1008 关闭 |

本地未执行的命令：

- 未在本机运行 Docker Compose 或容器构建（本机无 Docker）。
- macOS Squirrel/RimeFlow 固定签名构建、PKG 核验与隔离部署已在 macOS 主机完成；Windows/MSVC、TSF、NSIS 构建与签名已在 Windows 11 主机完成；Java/Android SDK 构建仍未在本地执行。
- macOS 的 `RimeFlow.app` 已安装到 `/Library/Input Methods`，Windows 的签名 Weasel 已执行安装、真实 TSF 输入、卸载与官方恢复；但 macOS 输入源启用/真实输入需注销并重新登录后验证，Windows SmartScreen 交互提示、重启后 TSF 启用、独立 RimeFlow CLSID/TSF 标识及原版共存安装尚未验证。
- 未在 x86_64 Mac 或 Rosetta 上运行应用；已交叉构建 x86_64 Rust 核心并完成 x86_64 Swift 链接，但未做 x86_64 运行态验证。
- macOS 与 Windows 生产自签名证书均已生成并写入 GitHub Secrets；macOS 带签名 CI `52251136673` 与 Windows signed CI `52324039182` 均已通过；Windows signed CI 产物已在 Windows 11 实机完成安装、TSF 输入、卸载和官方恢复复验。
- 未在带 JDK 的环境执行 Android Release Keystore 生成、Gradle Release 签名或真机验证。

## 4. GitHub Actions 结果

以下记录来自 `tianwening/rimeflow` 的实际运行：

| 工作流 | Run ID | 提交 | 结果 | 实际覆盖 |
| --- | --- | --- | --- | --- |
| Repository integrity | `52239283238` | `632962c` | 通过 | 递归检出、remote 配置、新 Squirrel pin 与 librime 统一校验、许可证、Trime 资源检查 |
| Repository integrity | `52246566642` | `8c59fa8` | 通过 | 递归检出、remote 配置、pin/librime 校验、许可证、Trime 资源检查（含证书指纹 pin 的 CI 配置） |
| Rust public packages | `52224681361` | `8bca620` | 通过 | `cargo fmt --check`、Clippy、5 个测试 |
| Server | `52224849571` | `d87f7d5` | 通过 | 安装、typecheck、4 个测试、构建、`docker compose config -q`、Docker 镜像构建 |
| Dependency and security checks | `52224719363` | `8bca620` | 通过 | `cargo audit` 与 Node production audit；PR 专用的 dependency review 在手动触发时跳过 |
| Upstream release check | `52224715386` | `8bca620` | 通过 | 对比上游最新 Release 与 Fork 关系 |
| Weasel upstream build | `52229807324` | `cf9f6cb` | 通过 | Boost、WinSparkle、按 pin 下载 librime `1.19.0` 预编译库、Rime data、ARM64/X64/Win32 构建、NSIS、语言配置测试 |
| Squirrel upstream build | `52231722879` | `a390d08` | 通过 | 下载 librime `1.19.0` 与 OpenCC 1.4 数据、Xcode 通用构建、未公证 PKG、artifact 上传 |
| Squirrel signed build | `52251136673` | `b350531` | 通过 | `runner=macos-15-intel`、`require_signing=true`；Secrets 注入、独立钥匙串导入、通用构建、固定证书签名、`Authority`/非 ad-hoc/leaf 指纹校验、`rimeflow-squirrel-signed` 上传与清理全部成功 |
| Squirrel RimeFlow signed build | `52329148171` | `97e6f79` | 通过 | `require_signing=true`、`rimeflow_build=true`、`runner=macos-15-intel`；`RIMEFLOW_BUILD=1` 生成 `RimeFlow.app`/`RimeFlow-1.1.2.pkg`，`verify-macos-app.sh` 校验独立 Bundle/输入源/连接名/架构/librime 1.19.0/无 Sparkle key，固定签名 `Authority=RimeFlow Stable Signing` 与 leaf `f22e2c9b...` 校验，`rimeflow-macos-signed` 上传及清理全部成功 |
| Rust public packages（含 macOS FFI） | `52329585724` | `97e6f79` | 通过 | `test` 17s：fmt、Clippy、5 个测试；`macos-ffi`（`macos-15-intel`，2m1s）：`scripts/verify-macos-ffi.sh` 构建 `arm64+x86_64` 通用 `.a`/`.dylib`，在 x86_64 运行态执行静态/动态 Swift 探针并交叉链接 arm64，上传 `rimeflow-sync-core-macos-universal` |
| Weasel signed build（首轮失败） | `52322579586` | `67c08bb` | 失败 | 构建、打包、签名均成功；`Verify Windows signatures` 步骤内联 PowerShell 字符串以反引号紧贴引号结尾导致语法错误，`2a8206f` 修复 |
| Weasel signed build | `52324039182` | `2a8206f` | 通过 | `require_signing=true`；Secrets 注入、临时 PFX 导入、7 个自有 EXE/DLL + NSIS 安装包签名、`Get-AuthenticodeSignature` 指纹校验、signed artifact 与签名报告上传、临时签名材料清理；产物已在 Windows 11 实机复验 |
| Repository integrity | `52324013210` | `2a8206f` | 通过 | 递归检出、remote、pin/librime 校验、许可证、Trime 资源 |
| Repository integrity | `52326024350` | `97e6f79` | 通过 | 同上（含 Rust macOS runner 标签调整） |
| Trime upstream build | `52230578638` | `2ecc41e` | 通过 | Temurin 25、Android SDK/NDK、librime `1.19.0` + 调试链接兼容、四个 ABI 的 `make debug`、4 个 debug APK |

说明：

- 2026-12-28 已提交并推送 macOS 独立标识（Fork `d2de3af`，主仓库 `388c076`）、Windows
  固定自签名管线（`67c08bb`）、PowerShell 引号修复（`2a8206f`）和 Rust macOS runner 标签
  （`97e6f79`）。Run `52322579586` 的失败是内联脚本语法错误，不是签名或构建失败；
  `52324039182` 复验通过。`52322595032`（Squirrel）和 `52322564408`（Rust `macos-ffi`）
  在 macOS arm64 runner 排队约 10 分钟后于 15 分钟处报
  `The job was not acquired by Runner of type hosted`；改为 `macos-15-intel` 后
  `52326030839`（Squirrel）与 `52326024437`（Rust）也因同一容量问题 15 分钟超时。
  之后重试 `52329148171`（Squirrel）与 `52329585724`（Rust）均一次通过，确认与代码无关。
- 三端统一到官方 librime `1.19.0`（commit `49c36d6d1b637962900ac0be4e9fc78b5c09ef33`）：
  Weasel Fork `f5941e0` 运行于 `cf9f6cb`，Squirrel Fork `4ff2838` 运行于 `a390d08`，
  Trime Fork `1232fe1` 运行于 `2ecc41e`。后续主仓库提交只改文档/脚本时，客户端 gitlink 不变。
  Squirrel 随后在 `f8ec05c` 增加固定自签名构建接入，并由 signed run `52251136673` 复验通过。
- Trime 首次 1.19.0 构建 `52229815961` 在链接阶段失败：`Code::kIndexCodeMaxLength` 在
  librime 1.19.0 头文件中为 `static const` 且缺少类外定义，Debug 构建 ODR-use 时未解析。
  为保持三端精确锁定 1.19.0，未修改 librime 源码，而是在 Trime Fork 的
  `app/src/main/jni/librime_compat.cc` 提供缺失定义并由 `Rime.cmake` 编入 `rime-static`；
  复验 run `52230578638` 通过。上游在 1.19.0 之后已用 `b15f0138` 改为 `constexpr`。
- Squirrel 首次 1.19.0 构建 `52229811596` 因 OpenCC 1.4 删除 `JPVariants*.ocd2` 而失败；
  Fork 移植了上游 `822ed90`（同步 OpenCC 1.4 字典列表）后重新触发 `52231722879`。该 run
  第一次被 macOS runner 容量不足取消（非代码错误），重排队后构建通过。
- 历史基线 run `52226919958`（Weasel + librime 1.13.1）、`52224706090`（Squirrel +
  1.16.0）、`52224710544`（Trime + 1.17.0）已被上述统一 1.19.0 的运行取代。
- `52231722854` 在 `a390d08` 上通过仓库完整性；当前 `main`（含校验脚本浅克隆修复）由
  `52236235626` 复验通过。此前 `52235541528` / `52235873582` 的失败仅因 CI 浅克隆缺少
  `base_commit` 历史，已通过按需浅取 tag/提交历史修复，不是 pin 或构建错误。
- 早先的 Server run `52224681286` 因容器内 pnpm 版本漂移失败；`d87f7d5` 已固定
  `packageManager`/Corepack 版本并复制 `pnpm-workspace.yaml`，新的 run `52224849571` 已通过。
- `632962c` 的 Squirrel unsigned 复验 `52239290341` 在排队 15 分钟后被 GitHub 取消：
  `The job was not acquired by Runner of type hosted even after multiple attempts`，
  属于 macOS runner 容量不足，不是构建或脚本错误。
- 带签名的 Squirrel 验证 `52246575184`（`8c59fa8`，`require_signing=true`，默认
  `macos-latest`）首轮和重跑均因 macOS arm64 runner 容量不足在 15 分钟后被取消；
  增加手动 `runner` 输入后，`52251136673` 使用 `macos-15-intel` 一次通过，反证失败与代码无关。

## 5. CI 产物静态核验

从对应 Actions run 下载 artifact 到本地临时目录后进行了静态检查，未执行安装：

| 产物 | 核验结果 |
| --- | --- |
| `rimeflow-weasel-unsigned` | `weasel-0.18.0.1.f5941e0-installer.exe`，NSIS PE32 安装包；大小 13,151,961 bytes；SHA-256 `877410913fb37b50d5f6d4cbdce0d4744528734e54b5a1578d56ca7627ca2daf`；日志确认下载并链接 `rime-1.19.0-Windows-msvc-x64/x86` 与 deps，MSVC `0 Error(s)`，语言配置测试通过；PE Authenticode certificate table 为空，未签名 |
| `rimeflow-weasel-signed` | `weasel-0.18.0.1.f5941e0-installer.exe`，NSIS PE32，大小 13,159,440 bytes，SHA-256 `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`；Authenticode 签名者 `CN=RimeFlow Stable Signing, O=RimeFlow`、SHA-1 `495491888456310D5F086EE86472320A28D8508E`；自签根未受信任故 `Get-AuthenticodeSignature` 状态为 `UnknownError`（预期）；`rimeflow-weasel-signing-report` 记录 7 个自有 EXE/DLL + 安装包共 8 个签名产物；已在 Windows 11 实机安装/输入/卸载/恢复复验 |
| `rimeflow-squirrel-unsigned` | `Squirrel-1.1.2.pkg`，大小 56,225,406 bytes；SHA-256 `b93cbf103fb7f41452f5ea82661e82641e1693f2dd05747c833ae5c6c5a79177`；外层 PKG `no signature`；内含 x86_64/arm64 通用 `Squirrel.app`，仍为 ad-hoc 签名，`codesign --verify --deep --strict` 在磁盘上通过；Bundle ID 仍为 `im.rime.inputmethod.Squirrel`；已包含 OpenCC 1.4 所需 6 个新字典并移除旧 `JPVariants*.ocd2` |
| `rimeflow-squirrel-signed` | `Squirrel-1.1.2.pkg`，大小 54,787,060 bytes；SHA-256 `f6ed509c990766248e1452f86a2bb59cc3e764bbb1a509adda2718102ba22641`；外层 PKG 仍 `no signature`；内含 x86_64/arm64 通用 `Squirrel.app`，`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、`TeamIdentifier=not set`，designated requirement 为 `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；`codesign --verify --deep --strict` 通过；`spctl` 拒绝（未受系统信任，预期） |
| `rimeflow-macos-signed` | `RimeFlow-1.1.2.pkg`，大小 54,795,514 bytes；SHA-256 `0d8fb1afc505f07b8e23cee1ec82f9942bdb059a99460445d0649e8e5c20ac3b`；解包确认内含 x86_64/arm64 通用 `RimeFlow.app`，`CFBundleIdentifier=io.github.tianwening.rimeflow.inputmethod`、`InputMethodConnectionName=RimeFlow_Connection`、`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、DR 为 `identifier "io.github.tianwening.rimeflow.inputmethod" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；外层 PKG 仍无签名 |
| `rimeflow-trime-debug` | 4 个按 ABI 拆分的 debug APK：arm64-v8a 20,341,552 bytes（SHA-256 `ea230866d8d8e3ea31a9a528bd210cddce82808f0a67f5cc3568ab6b2e4e1511`）、armeabi-v7a 19,197,512 bytes（`f1d97dfa3bdd57aa7e59b8fcf7e267d5eefb6700a279238b2da8d944fbf48af5`）、x86 20,925,111 bytes（`29ad3d246826b507acb42c1e0a3a5fb12ddb3508be950f5ff16db3fca0d5e4f9`）、x86_64 20,368,425 bytes（`88a5c1e5204f7e86ecb12827761cb33344e2bf5518d3a414469fc06d5d46105c`）；每个 APK 均含对应 `lib/<abi>/librime_jni.so`、`META-INF/CERT.RSA`、`APK Sig Block 42` 以及 `assets/shared/trime.yaml` 的 `qwerty` preset；均不含 `t9`/`nine_key` preset |

2026-12-28 在 Windows 11 主机本地生成并验证的签名开发包（不在上述 CI artifact 中）为
`weasel-0.18.0.0-installer.exe`，大小 12,495,784 bytes，SHA-256
`c4c7ab8617e9fbcaa1cb69da283a084b6369eb6a50d7fedef570a8bcd1ba8af9`；项目自有 7 个
EXE/DLL 与安装包均有 `RimeFlow Stable Signing` Authenticode 签名，签名者 SHA-1
`495491888456310D5F086EE86472320A28D8508E`。该产物仍使用上游 Weasel 名称与 CLSID，
是 Phase 0 开发验证包，不是正式发布版。

另有两项本地 macOS 工作树固定签名构建（未由 CI 运行）：上游兼容包
`Squirrel-1.1.2.pkg` 为 56,359,439 bytes，SHA-256
`b354bf985021e0f53ce18d84695e778072bf74cb6ff57f9973929539970d6c2f`，CDHash
`bb071f72ee19185a2f89151d68f9747f99cc7f72`；独立标识包 `RimeFlow-1.1.2.pkg` 为
56,359,521 bytes，SHA-256
`9e7c49c898d536ed03271e287496d2f9781c528435abe2c34cd52730da8730d3`，CDHash
`c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`。两者外层 PKG 均无签名，内部应用均为固定
leaf、非 ad-hoc 签名并通过 DR/严格校验；与 CI 产物的字节差异来自 Xcode 27.3/SDK 等构建
环境，不是签名身份变化。

## 6. 未执行或受环境阻塞的验证

| 验证项 | 状态 | 原因 / 后续方式 |
| --- | --- | --- |
| Windows 安装、TSF、卸载与恢复 | 通过（含上游残留） | Windows 11 实机已完成签名构建、安装、签名校验、TSF 真实输入（`nihao`→`你好`）、卸载与官方 0.18.0 恢复；上游卸载仍残留 `data` 目录及因拼写缺陷未删除的 TSF TIP 键，已记录但未改源码 |
| Windows SmartScreen、重启持久化、独立 RimeFlow 标识共存 | 未验证 | 本地文件无 Mark-of-the-Web，未触发 SmartScreen UI；未重启/注销后复验；当前 Weasel 仍使用上游 CLSID/注册表，独立标识和原版共存安装待 Phase 1；Windows 主机已于 2026-12-28 夜间关机，待下次开机补验 |
| macOS 安装到 `/Library/Input Methods`、输入源启用、Gatekeeper 提示、更新后的权限继承 | 部分通过 | `RimeFlow.app` 已安装、回执/签名/DR 正确并与官方 Squirrel 共存；TIS 注册缓存需注销/重新登录后刷新，输入源启用与真实输入待用户重新登录后验收；Gatekeeper 提示与升级后 TCC/Keychain 行为未验证 |
| Android 真机/模拟器、默认输入法、剪贴板访问、进程回收 | 未执行 | 本机无 Java/Android SDK/设备；需要 Android 设备矩阵 |
| Trime 九宫格运行时与雾凇拼音 `t9` | 未通过 / 未验证 | 上游标签无九宫格 preset，且缺少兼容 `t9_processor`；列入 Phase 2/4 |
| Rust FFI/JNI 在客户端中的实际链接 | 部分完成 | macOS arm64/x86_64 通用 `.a`/`.dylib` 已构建；Swift arm64 运行态（静态/动态）和 x86_64 链接均已通过；Squirrel 工程集成与 Android JNI 仍未执行 |
| 跨 Windows/macOS/Android 的 Rime 词库交叉合并 | 未执行 | 需要三个环境分别生成 `.userdb.txt` 并验证合并，列入 Phase 3 |
| 设备配对、E2EE、WebSocket、剪贴板同步 | 未实现 | Phase 0 服务端明确返回未实现错误；Phase 1 实现后测试 |
| 稳定自签名接入客户端构建 | 部分完成 | macOS 生产证书、Secrets、独立钥匙串、Squirrel 与 RimeFlow 两种本地完整签名构建及 signed CI `52251136673` 通过；Windows 生产证书、Secrets、本地 Weasel 固定签名/安装/卸载/恢复通过，CI 签名路径已修改但尚无运行记录；Android Release 签名未接入；系统升级后的真实权限继承未测 |
| 商业签名及正式渠道安装 | 未执行 | 无商业证书/Release Keystore；Phase 1 前保持开发验证包 |
| Docker/Compose 实际运行与 1C1G 压测 | 本地未执行，CI 构建通过 | 本机无 Docker；部署环境和压测需单独验证 |

## 7. 复现命令

```sh
sh scripts/bootstrap.sh
sh scripts/check-environment.sh
node scripts/verify-pins.mjs --remotes
node scripts/check-upstreams.mjs
node scripts/check-licenses.mjs
sh scripts/check-trime-assets.sh

cargo test --manifest-path packages/Cargo.toml --workspace
cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings
/opt/homebrew/bin/rustfmt --edition 2021 --check \
  packages/protocol/src/lib.rs packages/protocol/tests/roundtrip.rs \
  packages/sync-core/src/lib.rs packages/sync-core/src/crypto.rs \
  packages/sync-core/src/state.rs packages/sync-core/src/ffi.rs packages/sync-core/build.rs

scripts/verify-macos-ffi.sh

pnpm --dir server install --frozen-lockfile
pnpm --dir server typecheck
pnpm --dir server test
pnpm --dir server build

cd clients/macos
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  ARCHS='arm64 x86_64' \
  SQUIRREL_BUNDLED_RECIPES='lotem/rime-octagram-data lotem/rime-octagram-data@hant' \
  RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' \
  RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" \
  ./action-build.sh archive

RIMEFLOW_BUILD=1 \
  RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' \
  RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" \
  ./action-build.sh archive
```

Windows 签名打包（在 `clients\windows` 完成 `build.bat data`、`build.bat arm64` 后）：

```powershell
$repo = 'D:\Project\rimeflow'
$signing = Join-Path $HOME '.config\rimeflow\signing\windows'
powershell -NoProfile -ExecutionPolicy Bypass `
  -File "$repo\scripts\package-windows-weasel.ps1" `
  -WeaselRoot "$repo\clients\windows" `
  -ExpectedThumbprint '495491888456310D5F086EE86472320A28D8508E' `
  -PfxPath "$signing\rimeflow-windows-signing.pfx" `
  -PassphraseFile "$signing\rimeflow-windows-signing.pfx.passphrase"
```

手动触发客户端/安全检查：

```sh
gh workflow run client-weasel.yml --repo tianwening/rimeflow --ref main \
  -f require_signing=true
gh workflow run client-squirrel.yml --repo tianwening/rimeflow --ref main \
  -f rimeflow_build=false
gh workflow run client-squirrel.yml --repo tianwening/rimeflow --ref main \
  -f rimeflow_build=true -f require_signing=true -f runner=macos-15-intel
gh workflow run client-trime.yml --repo tianwening/rimeflow --ref main
gh workflow run security.yml --repo tianwening/rimeflow --ref main
```

## 8. Phase 0 验证结论

统一使用官方 librime `1.19.0` 的三端原版构建已经在 CI 上实际完成；macOS 又完成了本地
Xcode 27.3 固定签名 universal 构建、PKG 校验、arm64 启动和隔离目录 Rime 部署，并验证了
默认 Squirrel 兼容构建与独立 `RimeFlow.app` 构建、安装脚本、本地化和标识隔离，且已完成
`RimeFlow.app` 系统目录安装并保留官方 Squirrel 共存；输入源启用需注销/重新登录后验收。
Windows 11 实机完成了固定自签名、Weasel 本地构建、签名安装、TSF 真实输入
（`nihao`→`你好`）、卸载、上游残留记录与官方 0.18.0 完整恢复。公共
Rust 模块、服务端骨架、仓库完整性和依赖安全检查通过，macOS arm64/x86_64 通用 Sync Core
及其 Swift FFI 静态/动态与跨架构链接也已验证。该结论不代表 Windows SmartScreen/独立标识
共存、macOS 重新登录后的输入源启用与升级权限继承、Android JNI、跨端同步、词库合并或
商业/Release 签名已经验证；这些项目必须进入 Phase 1 及后续阶段的验收门禁。

## Phase 1/2 验证记录（2026-12-29）

- 服务端：`typecheck`、`test`（13 项）、`build` 全部通过。
- Rust：`fmt --check`、`clippy -D warnings`、`test`（15 项）通过；macOS 通用库 Swift FFI 探针
  完成 Ed25519/X25519/XChaCha20-Poly1305 加解密往返；Android arm64 交叉编译通过。
- Android：arm64 Debug APK 构建成功；Android 15 模拟器完成安装、默认输入法设置、
  设备注册、与 Rust CLI 对端配对、双向加密剪贴板同步、自动写入系统剪贴板。
- 未验证：全 ABI 构建（armeabi-v7a 上游 Lua 编译错误）、Trime 九宫格/全键盘实际输入、
  断网重连/撤销端到端复测、macOS/Windows 客户端 UI 集成。详见
  [phase-1-2-report.md](phase-1-2-report.md)。
